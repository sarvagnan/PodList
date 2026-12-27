//! Connections for ureq on Windows, whose own ones there keep a stopped request waiting:
//! shutting a socket down doesn't end a read that already waits for the host.
//! [`podlist_socket::end`] does.

use std::fmt;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Weak};
use std::time::Instant;
use ureq::config::Config;
use ureq::unversioned::resolver::DefaultResolver;
use ureq::unversioned::transport::{
    Buffers, ConnectProxyConnector, ConnectionDetails, Connector, Either, LazyBuffers, NextTimeout,
    RustlsConnector, ShutdownHandle, Transport,
};
use ureq::{Agent, Error, Timeout};

/// An agent whose `shutdown` ends requests at once on Windows too.
pub(super) fn agent(config: Config) -> Agent {
    // As ureq's own, but for the socket.
    let connector =
        ().chain(ConnectProxyConnector::default())
            .chain(SocketConnector)
            .chain(RustlsConnector::default());
    Agent::with_parts(config, connector, DefaultResolver::default())
}

#[derive(Debug)]
struct SocketConnector;

impl<In: Transport> Connector<In> for SocketConnector {
    type Out = Either<In, SocketTransport>;

    fn connect(
        &self,
        details: &ConnectionDetails,
        chained: Option<In>,
    ) -> Result<Option<Self::Out>, Error> {
        if let Some(proxied) = chained {
            return Ok(Some(Either::A(proxied)));
        }
        let config = details.config;
        let socket = Arc::new(Socket(dial(details)?));
        socket.0.set_nodelay(config.no_delay())?;
        let handle: Weak<dyn ShutdownHandle> = Arc::<Socket>::downgrade(&socket);
        (details.register_shutdown)(handle)?;
        Ok(Some(Either::B(SocketTransport {
            socket,
            buffers: LazyBuffers::new(config.input_buffer_size(), config.output_buffer_size()),
        })))
    }
}

/// The first address that answers. Each but the last gets half of the time that is left.
fn dial(details: &ConnectionDetails) -> Result<TcpStream, Error> {
    let out_of_time = || Error::Timeout(details.timeout.reason);
    let deadline = limit(details.timeout).map(|limit| Instant::now() + limit);
    let mut failure = Error::from(io::Error::from(io::ErrorKind::AddrNotAvailable));
    for (index, address) in details.addrs.iter().enumerate() {
        let socket = match deadline {
            None => TcpStream::connect(address),
            Some(deadline) => {
                let left = deadline.saturating_duration_since(Instant::now());
                let last = index + 1 == details.addrs.len();
                let share = if last { left } else { left / 2 };
                if share.is_zero() {
                    return Err(out_of_time());
                }
                TcpStream::connect_timeout(address, share)
            }
        };
        match socket {
            Ok(socket) => return Ok(socket),
            Err(error) if timed_out(&error) => failure = Error::Timeout(Timeout::Connect),
            Err(error) => failure = error.into(),
        }
    }
    Err(failure)
}

/// None is for as long as it takes.
fn limit(timeout: NextTimeout) -> Option<std::time::Duration> {
    (!timeout.after.is_not_happening()).then_some(*timeout.after)
}

/// Windows says the first, and others the second.
fn timed_out(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    )
}

#[derive(Debug)]
struct Socket(TcpStream);

impl ShutdownHandle for Socket {
    fn shutdown(&self) {
        podlist_socket::end(&self.0);
    }
}

struct SocketTransport {
    /// Nothing else holds on to it, so it closes with this.
    socket: Arc<Socket>,
    buffers: LazyBuffers,
}

/// Without the buffers, which hold credentials.
impl fmt::Debug for SocketTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SocketTransport").finish_non_exhaustive()
    }
}

/// Run `io` within `timeout`, which `set` gives to the socket.
fn within<T>(
    timeout: NextTimeout,
    set: impl FnOnce(Option<std::time::Duration>) -> io::Result<()>,
    io: impl FnOnce() -> io::Result<T>,
) -> Result<T, Error> {
    let limit = limit(timeout);
    if limit.is_some_and(|limit| limit.is_zero()) {
        return Err(Error::Timeout(timeout.reason));
    }
    set(limit)?;
    io().map_err(|error| {
        if timed_out(&error) {
            Error::Timeout(timeout.reason)
        } else {
            error.into()
        }
    })
}

impl Transport for SocketTransport {
    fn buffers(&mut self) -> &mut dyn Buffers {
        &mut self.buffers
    }

    fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), Error> {
        let mut socket = &self.socket.0;
        let output = &self.buffers.output()[..amount];
        within(
            timeout.for_write(),
            |limit| socket.set_write_timeout(limit),
            || socket.write_all(output),
        )
    }

    fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, Error> {
        let mut socket = &self.socket.0;
        let input = self.buffers.input_append_buf();
        let read = within(
            timeout.for_read(),
            |limit| socket.set_read_timeout(limit),
            || {
                loop {
                    match socket.read(input) {
                        Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                        read => return read,
                    }
                }
            },
        )?;
        self.buffers.input_appended(read);
        Ok(read > 0)
    }

    /// Between requests a host has nothing to say, so anything but silence ends it.
    fn is_open(&mut self) -> bool {
        let socket = &self.socket.0;
        let silent = |mut socket: &TcpStream| {
            socket.set_nonblocking(true)?;
            let read = socket.read(&mut [0]);
            socket.set_nonblocking(false)?;
            Ok::<_, io::Error>(read.is_err_and(|error| error.kind() == io::ErrorKind::WouldBlock))
        };
        silent(socket).unwrap_or(false)
    }
}

/// These run everywhere, though only Windows connects this way.
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use rustls::crypto::aws_lc_rs;
    use rustls::pki_types::PrivatePkcs8KeyDer;
    use std::net::TcpListener;
    use std::sync::mpsc::channel;
    use std::thread;
    use std::time::Duration;
    use ureq::tls::{Certificate, RootCerts, TlsConfig};

    const SOON: Duration = Duration::from_secs(5);

    fn host() -> (TcpListener, String) {
        let host = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a", host.local_addr().unwrap());
        (host, url)
    }

    fn heard(mut from: impl Read) {
        let mut request = Vec::new();
        let mut byte = [0];
        while !request.ends_with(b"\r\n\r\n") {
            assert_eq!(from.read(&mut byte).unwrap(), 1);
            request.push(byte[0]);
        }
    }

    fn within(limit: Duration) -> Config {
        Agent::config_builder().timeout_global(Some(limit)).build()
    }

    /// Stop a request whose host sends `answer` and no more.
    fn stops_after(answer: &'static [u8]) -> bool {
        let (host, url) = host();
        let stopped = agent(within(Duration::from_secs(60)));
        let asking = stopped.clone();
        let (done, ended) = channel();
        thread::spawn(move || {
            let body = asking.get(&url).call().map(|r| r.into_body());
            let read = body.and_then(|mut body| body.read_to_vec());
            let _ = done.send(read.is_err());
        });
        let (mut silent, _) = host.accept().unwrap();
        heard(&silent);
        silent.write_all(answer).unwrap();
        // By now it waits.
        assert!(ended.recv_timeout(Duration::from_millis(500)).is_err());
        stopped.shutdown();
        ended.recv_timeout(SOON).unwrap_or(false)
    }

    #[test]
    fn a_stop_ends_a_request_that_waits_for_its_host() {
        assert!(stops_after(b""));
        assert!(stops_after(
            b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc"
        ));
    }

    #[test]
    fn a_connection_is_used_again_until_its_host_ends_it() {
        let (host, url) = host();
        let serving = thread::spawn(move || {
            for requests in [2, 1] {
                let (mut one, _) = host.accept().unwrap();
                for _ in 0..requests {
                    heard(&one);
                    one.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                        .unwrap();
                }
            }
        });
        let agent = agent(within(SOON));
        let get = || {
            let mut answer = agent.get(&url).call().unwrap();
            answer.body_mut().read_to_string().unwrap()
        };
        assert_eq!(get(), "ok");
        assert_eq!(get(), "ok");
        // Until the end of the first connection has arrived.
        thread::sleep(Duration::from_millis(200));
        assert_eq!(get(), "ok");
        serving.join().unwrap();
    }

    #[test]
    fn a_silent_host_runs_into_the_time_limit() {
        let (_host, url) = host();
        let asked = agent(within(Duration::from_millis(300))).get(&url).call();
        assert!(matches!(asked, Err(Error::Timeout(Timeout::Global))));
    }

    #[test]
    fn a_host_that_refuses_is_no_timeout() {
        let (host, url) = host();
        drop(host);
        let asked = agent(within(Duration::from_secs(60))).get(&url).call();
        assert!(matches!(asked, Err(Error::Io(_))), "{asked:?}");
    }

    #[test]
    fn https_goes_over_it_and_checks_the_certificate() {
        let made = rcgen::generate_simple_self_signed(["localhost".to_owned()]).unwrap();
        let certificate = made.cert.der().clone();
        let key = PrivatePkcs8KeyDer::from(made.signing_key.serialize_der());
        let provider = Arc::new(aws_lc_rs::default_provider());
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![certificate.clone()], key.into())
            .unwrap();
        let config = Arc::new(config);
        let host = TcpListener::bind("localhost:0").unwrap();
        let url = format!("https://localhost:{}/a", host.local_addr().unwrap().port());
        thread::spawn(move || {
            for tcp in host.incoming() {
                let session = rustls::ServerConnection::new(Arc::clone(&config)).unwrap();
                let mut tls = rustls::StreamOwned::new(session, tcp.unwrap());
                // Whoever refuses the certificate asks nothing.
                if tls.conn.complete_io(&mut tls.sock).is_ok() {
                    heard(&mut tls);
                    let _ = tls.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
                }
            }
        });
        let asked = |roots: RootCerts| {
            let tls = TlsConfig::builder().root_certs(roots).build();
            let config = Agent::config_builder().tls_config(tls).build();
            agent(config).get(&url).call()
        };
        assert!(asked(RootCerts::WebPki).is_err());
        let trusted = Certificate::from_der(&certificate).to_owned();
        let mut answer = asked(RootCerts::new_with_certs(&[trusted])).unwrap();
        assert_eq!(answer.body_mut().read_to_string().unwrap(), "ok");
    }
}
