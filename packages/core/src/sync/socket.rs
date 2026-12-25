//! A WebSocket to the server of the Library, with the same check of its certificate as HTTP.

use super::address::{ServerAccess, ServerAddress};
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;
use tungstenite::client::IntoClientRequest;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{HandshakeError, WebSocket};
use ureq::tls::RootCerts;
use url::Host;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// The server says something every 15 seconds. After two of those the connection is gone.
const SILENCE: Duration = Duration::from_secs(35);
/// Much more than any message has.
const MESSAGE_BYTES: usize = 64 * 1024;

pub(super) enum Stream {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Stream {
    fn tcp(&self) -> &TcpStream {
        match self {
            Self::Plain(tcp) => tcp,
            Self::Tls(tls) => &tls.sock,
        }
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(tcp) => tcp.read(buf),
            Self::Tls(tls) => tls.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(tcp) => tcp.write(buf),
            Self::Tls(tls) => tls.write(buf),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(tcp) => tcp.flush(),
            Self::Tls(tls) => tls.flush(),
        }
    }
}

/// `opened` gets the connection as soon as there is one, to shut it down from another thread.
///
/// The token goes only to this very server: a redirect is an error.
pub(super) fn connect(
    address: &ServerAddress,
    access: &ServerAccess,
    path: &str,
    opened: impl FnOnce(TcpStream),
) -> Result<WebSocket<Stream>, tungstenite::Error> {
    connect_trusting(address, access, path, opened, trust)
}

fn connect_trusting(
    address: &ServerAddress,
    access: &ServerAccess,
    path: &str,
    opened: impl FnOnce(TcpStream),
    trust: impl FnOnce() -> Result<ClientConfig, rustls::Error>,
) -> Result<WebSocket<Stream>, tungstenite::Error> {
    let url = address.websocket_url(path).map_err(io::Error::other)?;
    let mut request = url.as_str().into_client_request()?;
    let headers = request.headers_mut();
    // Servers from before version 13 want an origin from everyone.
    headers.insert(
        "Origin",
        address.origin().parse().map_err(io::Error::other)?,
    );
    if let Some(bearer) = access.bearer_header(address.origin()) {
        headers.insert("Authorization", bearer.parse().map_err(io::Error::other)?);
    }

    let tcp = dial(address)?;
    tcp.set_nodelay(true)?;
    tcp.set_read_timeout(Some(CONNECT_TIMEOUT))?;
    tcp.set_write_timeout(Some(CONNECT_TIMEOUT))?;
    opened(tcp.try_clone()?);
    let stream = match address.url().scheme() {
        "https" => {
            let name = match address.url().host() {
                Some(Host::Domain(name)) => {
                    ServerName::try_from(name.to_owned()).map_err(io::Error::other)?
                }
                Some(Host::Ipv4(ip)) => ServerName::from(std::net::IpAddr::from(ip)),
                Some(Host::Ipv6(ip)) => ServerName::from(std::net::IpAddr::from(ip)),
                None => return Err(io::Error::other("No host").into()),
            };
            let config = trust().map_err(io::Error::other)?;
            let session =
                ClientConnection::new(Arc::new(config), name).map_err(io::Error::other)?;
            let mut tls = StreamOwned::new(session, tcp);
            // Nothing is sent before the certificate was accepted.
            while tls.conn.is_handshaking() {
                tls.conn.complete_io(&mut tls.sock)?;
            }
            Stream::Tls(Box::new(tls))
        }
        _ => Stream::Plain(tcp),
    };

    let limits = WebSocketConfig::default()
        .max_message_size(Some(MESSAGE_BYTES))
        .max_frame_size(Some(MESSAGE_BYTES));
    let (socket, _) = tungstenite::client::client_with_config(request, stream, Some(limits))
        .map_err(|error| match error {
            HandshakeError::Failure(error) => error,
            HandshakeError::Interrupted(_) => io::Error::from(io::ErrorKind::TimedOut).into(),
        })?;
    socket.get_ref().tcp().set_read_timeout(Some(SILENCE))?;
    Ok(socket)
}

fn dial(address: &ServerAddress) -> io::Result<TcpStream> {
    let mut failure = io::Error::from(io::ErrorKind::AddrNotAvailable);
    for ip in address.url().socket_addrs(|| None)? {
        match TcpStream::connect_timeout(&ip, CONNECT_TIMEOUT) {
            Ok(tcp) => return Ok(tcp),
            Err(error) => failure = error,
        }
    }
    Err(failure)
}

/// As ureq does it for [`crate::http::tls_config`]: the platform decides, with one crypto library.
fn trust() -> Result<ClientConfig, rustls::Error> {
    let provider = Arc::new(aws_lc_rs::default_provider());
    let builder = ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()?;
    let builder = match crate::http::root_certs() {
        RootCerts::WebPki => builder.with_root_certificates(RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        }),
        _ => builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(rustls_platform_verifier::Verifier::new(
                provider,
            )?)),
    };
    Ok(builder.with_no_client_auth())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::platform::{MemorySecretsStore, SecretsStore};
    use crate::sync::{HttpTransport, SyncTransport};
    use rustls::ServerConfig;
    use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
    use std::net::TcpListener;
    use std::thread;

    /// Answers one connection after another with a certificate nobody vouches for. Returns its
    /// address and the certificate. A handshake that succeeds gets a WebSocket.
    fn untrusted_server() -> (ServerAddress, CertificateDer<'static>) {
        let made = rcgen::generate_simple_self_signed(["localhost".to_owned()]).unwrap();
        let certificate = made.cert.der().clone();
        let key = PrivatePkcs8KeyDer::from(made.signing_key.serialize_der());
        let config = ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![certificate.clone()], key.into())
            .unwrap();
        let config = Arc::new(config);
        let listener = TcpListener::bind("localhost:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            for tcp in listener.incoming() {
                let session = rustls::ServerConnection::new(Arc::clone(&config)).unwrap();
                let _ = tungstenite::accept(StreamOwned::new(session, tcp.unwrap()));
            }
        });
        let address = ServerAddress::parse(&format!("https://localhost:{port}"), true).unwrap();
        (address, certificate)
    }

    fn access() -> ServerAccess {
        let store: Arc<dyn SecretsStore> = Arc::new(MemorySecretsStore::default());
        ServerAccess::new(store)
    }

    #[test]
    fn a_certificate_the_system_does_not_trust_is_refused() {
        let (address, certificate) = untrusted_server();
        let Err(refused) = connect(&address, &access(), "/api/live", |_| {}) else {
            panic!("connected to a server that nobody vouches for");
        };
        let refused = refused.to_string();
        assert!(refused.contains("certificate"), "{refused}");
        // As HTTP does.
        let transport = HttpTransport::new(address.clone(), access());
        assert!(transport.request("GET", "/api/health", None).is_err());

        // The certificate is all that was wrong: with it trusted, the same server is fine.
        let vouched = || {
            let mut roots = RootCertStore::empty();
            roots.add(certificate).unwrap();
            let provider = Arc::new(aws_lc_rs::default_provider());
            Ok(ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()?
                .with_root_certificates(roots)
                .with_no_client_auth())
        };
        connect_trusting(&address, &access(), "/api/live", |_| {}, vouched).unwrap();
    }
}
