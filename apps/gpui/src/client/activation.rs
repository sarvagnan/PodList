//! One running PodList per profile on Windows and Linux (macOS uses
//! LaunchServices). The first process for a data directory holds an exclusive
//! lock and listens on a user-private endpoint. A later launch for the same
//! profile forwards one request and exits: show the window, open a PodList
//! link or import an absolute OPML path. Nothing else crosses the endpoint, so
//! it is no way around disabled MCP automation. Profiles with their own
//! `PODLIST_UI_DATA_DIRECTORY` lock and listen separately.

use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Longest request line accepted, enough for a maximal Linux path as JSON.
const MAX_MESSAGE: u64 = 16 * 1024;
/// How long a second launch waits for a starting first process to listen.
const CONNECT_WAIT: Duration = Duration::from_secs(10);
const IO_TIMEOUT: Duration = Duration::from_secs(5);
const LOCK_FILE: &str = "podlist-gpui.lock";

/// What a launch asks the running PodList to do. The window is shown for all.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "request", content = "value", rename_all = "lowercase")]
pub enum Request {
    Activate,
    /// A `podlist://` link.
    Open(String),
    /// An absolute local `.opml` path.
    File(String),
    /// A fixed launcher action, see [`Action`].
    Action(Action),
}

/// Launcher (desktop file, jump list) actions. A closed set of playback and
/// navigation commands, the same ones media keys and MPRIS already offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    PlayPause,
    SkipBack,
    SkipForward,
    ActivePlaylist,
}

impl Action {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "play-pause" => Self::PlayPause,
            "skip-back" => Self::SkipBack,
            "skip-forward" => Self::SkipForward,
            "active-playlist" => Self::ActivePlaylist,
            _ => return None,
        })
    }

    /// Playback actions leave the window where it is.
    pub fn shows_window(self) -> bool {
        matches!(self, Self::ActivePlaylist)
    }
}

#[derive(Serialize, Deserialize)]
struct Message {
    version: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    auth: String,
    #[serde(flatten)]
    request: Request,
}

impl Request {
    /// Interpret a launch's arguments (without the program name). Only a
    /// single link, absolute OPML path or `--action=<name>` is acted on.
    pub fn from_args(args: impl Iterator<Item = String>) -> Self {
        let args: Vec<String> = args.collect();
        if let [arg] = args.as_slice()
            && let Some(name) = arg.strip_prefix("--action=")
        {
            return Action::parse(name).map_or(Self::Activate, Self::Action);
        }
        match super::session::launch_target(args.into_iter()) {
            Some(("open", link)) => Self::Open(link),
            Some((_, path)) => Self::File(path),
            None => Self::Activate,
        }
    }

    /// Re-check a request read from the endpoint with the launch rules.
    fn validated(self) -> Option<Self> {
        match self {
            Self::Open(link) => match super::session::launch_target(std::iter::once(link)) {
                Some(("open", link)) if !link.chars().any(char::is_control) => {
                    Some(Self::Open(link))
                }
                _ => None,
            },
            Self::File(path) => match super::session::launch_target(std::iter::once(path)) {
                Some(("file", path)) if !path.chars().any(char::is_control) => {
                    Some(Self::File(path))
                }
                _ => None,
            },
            other => Some(other),
        }
    }
}

/// The result of claiming the profile.
pub enum Claim {
    /// This process owns the profile. Keep it alive: dropping releases the lock.
    Primary(Instance),
    /// The running PodList accepted the request.
    Forwarded,
    /// Another process holds the profile but did not take the request.
    Unreachable(io::Error),
}

pub struct Instance {
    _lock: File,
    pub requests: async_channel::Receiver<Request>,
    endpoint: Endpoint,
}

impl Instance {
    /// Stop accepting requests and remove the endpoint. GPUI exits the process
    /// on quit without dropping app state, so call this from its quit handler.
    pub fn release(&self) {
        self.requests.close();
        self.endpoint.remove();
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        self.release();
    }
}

/// Claim `data_dir` for this process, or hand `request` to the process that has it.
pub fn claim(data_dir: &Path, request: &Request) -> io::Result<Claim> {
    fs::create_dir_all(data_dir)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data_dir.join(LOCK_FILE))?;
    match lock.try_lock() {
        Ok(()) => {
            let (sender, requests) = async_channel::bounded(16);
            let endpoint = Endpoint::listen(data_dir, &lock, sender)?;
            Ok(Claim::Primary(Instance {
                _lock: lock,
                requests,
                endpoint,
            }))
        }
        Err(fs::TryLockError::WouldBlock) => Ok(match forward(data_dir, &lock, request) {
            Ok(()) => Claim::Forwarded,
            Err(error) => Claim::Unreachable(error),
        }),
        Err(fs::TryLockError::Error(error)) => Err(error),
    }
}

fn forward(data_dir: &Path, lock: &File, request: &Request) -> io::Result<()> {
    let start = Instant::now();
    loop {
        match Endpoint::connect(data_dir, lock) {
            Ok((mut stream, auth)) => return exchange(&mut stream, auth, request),
            // The first process takes the lock just before it listens.
            Err(_) if start.elapsed() < CONNECT_WAIT => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(error) => return Err(error),
        }
    }
}

fn exchange<S: Read + Write>(stream: &mut S, auth: String, request: &Request) -> io::Result<()> {
    let message = Message {
        version: 1,
        auth,
        request: request.clone(),
    };
    let mut line = serde_json::to_vec(&message).map_err(io::Error::other)?;
    if line.len() as u64 >= MAX_MESSAGE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "request too long",
        ));
    }
    line.push(b'\n');
    stream.write_all(&line)?;
    stream.flush()?;
    let mut reply = String::new();
    BufReader::new(stream.take(64)).read_line(&mut reply)?;
    match reply.trim_end() {
        "OK" => Ok(()),
        "" => Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "PodList closed the connection",
        )),
        other => Err(io::Error::other(format!(
            "PodList refused the request: {other}"
        ))),
    }
}

/// Read one bounded request line, check it and pass it on. Replies OK or ERR.
fn serve<S: Read + Write>(
    stream: &mut S,
    auth: &str,
    requests: &async_channel::Sender<Request>,
) -> io::Result<()> {
    let mut line = Vec::new();
    BufReader::new(&mut *stream)
        .take(MAX_MESSAGE)
        .read_until(b'\n', &mut line)?;
    let reply = match parse(&line, auth) {
        Some(request) => match requests.try_send(request) {
            Ok(()) => "OK\n",
            Err(_) => "ERR busy\n",
        },
        None => "ERR invalid\n",
    };
    stream.write_all(reply.as_bytes())?;
    stream.flush()
}

fn parse(line: &[u8], auth: &str) -> Option<Request> {
    let line = line.strip_suffix(b"\n")?;
    let message: Message = serde_json::from_slice(line).ok()?;
    if message.version != 1 || !same(message.auth.as_bytes(), auth.as_bytes()) {
        return None;
    }
    message.request.validated()
}

/// Compare secrets without stopping at the first difference.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn spawn_server<L, S>(
    listener: L,
    accept: fn(&L) -> io::Result<S>,
    auth: String,
    requests: async_channel::Sender<Request>,
) -> io::Result<()>
where
    L: Send + 'static,
    S: Read + Write + Timeouts + Send + 'static,
{
    std::thread::Builder::new()
        .name("podlist-activation".into())
        .spawn(move || {
            while !requests.is_closed() {
                let Ok(mut stream) = accept(&listener) else {
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                };
                // One short exchange at a time: launches are rare and a stalled
                // client times out instead of holding the endpoint.
                if stream.timeouts(IO_TIMEOUT).is_ok() {
                    let _ = serve(&mut stream, &auth, &requests);
                }
            }
        })?;
    Ok(())
}

trait Timeouts {
    fn timeouts(&self, timeout: Duration) -> io::Result<()>;
}

#[cfg(unix)]
use unix::Endpoint;
#[cfg(windows)]
use windows::Endpoint;

#[cfg(unix)]
mod unix {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};

    impl Timeouts for UnixStream {
        fn timeouts(&self, timeout: Duration) -> io::Result<()> {
            self.set_read_timeout(Some(timeout))?;
            self.set_write_timeout(Some(timeout))
        }
    }

    pub struct Endpoint(PathBuf);

    impl Endpoint {
        pub fn listen(
            data_dir: &Path,
            lock: &File,
            requests: async_channel::Sender<Request>,
        ) -> io::Result<Self> {
            let path = socket_path(data_dir, lock)?;
            // Holding the lock means any socket left here is from a process that ended.
            match fs::remove_file(&path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
            let listener = UnixListener::bind(&path)?;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
            spawn_server(
                listener,
                |l| l.accept().map(|(s, _)| s),
                String::new(),
                requests,
            )?;
            Ok(Self(path))
        }

        pub fn connect(data_dir: &Path, lock: &File) -> io::Result<(UnixStream, String)> {
            let stream = UnixStream::connect(socket_path(data_dir, lock)?)?;
            stream.timeouts(IO_TIMEOUT)?;
            Ok((stream, String::new()))
        }

        pub fn remove(&self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    /// A socket in a directory only this user can enter: the session's
    /// runtime directory, or a private folder inside the profile.
    fn socket_path(data_dir: &Path, lock: &File) -> io::Result<PathBuf> {
        let uid = lock.metadata()?.uid();
        let name = format!("gpui-{}.sock", profile_hash(data_dir));
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join("podlist"));
        // sockaddr_un holds 104 bytes on macOS and 108 on Linux. A deep
        // profile without a runtime directory falls back to a private /tmp folder.
        let (dir, path) = runtime
            .into_iter()
            .chain([
                data_dir.join("run"),
                PathBuf::from(format!("/tmp/podlist-{uid}")),
            ])
            .map(|dir| {
                let path = dir.join(&name);
                (dir, path)
            })
            .find(|(_, path)| path.as_os_str().len() <= 100)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "activation socket path is too long",
                )
            })?;
        private_dir(&dir, uid)?;
        Ok(path)
    }

    fn private_dir(dir: &Path, uid: u32) -> io::Result<()> {
        match fs::DirBuilder::new().mode(0o700).create(dir) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
            _ => {}
        }
        let meta = fs::symlink_metadata(dir)?;
        if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o077 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("{} is not private to this user", dir.display()),
            ));
        }
        Ok(())
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::net::{Ipv4Addr, TcpListener, TcpStream};

    impl Timeouts for TcpStream {
        fn timeouts(&self, timeout: Duration) -> io::Result<()> {
            self.set_read_timeout(Some(timeout))?;
            self.set_write_timeout(Some(timeout))
        }
    }

    /// Loopback TCP with a per-run secret kept in the profile folder, which
    /// %LOCALAPPDATA% restricts to this user (the same scheme as the MCP bridge).
    pub struct Endpoint(PathBuf);

    const ENDPOINT_FILE: &str = "podlist-gpui.endpoint";

    impl Endpoint {
        pub fn listen(
            data_dir: &Path,
            _lock: &File,
            requests: async_channel::Sender<Request>,
        ) -> io::Result<Self> {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            let port = listener.local_addr()?.port();
            let auth = uuid::Uuid::new_v4().simple().to_string();
            let path = data_dir.join(ENDPOINT_FILE);
            fs::write(&path, format!("{port} {auth}"))?;
            spawn_server(listener, |l| l.accept().map(|(s, _)| s), auth, requests)?;
            Ok(Self(path))
        }

        pub fn connect(data_dir: &Path, _lock: &File) -> io::Result<(TcpStream, String)> {
            let text = fs::read_to_string(data_dir.join(ENDPOINT_FILE))?;
            let invalid = || io::Error::new(io::ErrorKind::InvalidData, "invalid endpoint file");
            let (port, auth) = text.trim().split_once(' ').ok_or_else(invalid)?;
            let port: u16 = port.parse().map_err(|_| invalid())?;
            let stream =
                TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), IO_TIMEOUT)?;
            stream.timeouts(IO_TIMEOUT)?;
            Ok((stream, auth.to_owned()))
        }

        pub fn remove(&self) {
            let _ = fs::remove_file(&self.0);
        }
    }
}

/// Carry out a launch request in the running app and show the window.
pub fn perform(request: Request, window: gpui::WindowHandle<super::Client>, cx: &mut gpui::App) {
    use super::session::send;
    let show = match &request {
        Request::Activate => true,
        Request::Open(link) => {
            send("open", "", link, 0.);
            true
        }
        Request::File(path) => {
            send("file", "", path, 0.);
            true
        }
        Request::Action(action) => {
            match action {
                // The window may be hidden, so nothing is asked in it.
                Action::PlayPause => send("toggle", "", "quietly", 0.),
                Action::SkipBack => send("skip", "", "", -15.),
                Action::SkipForward => send("skip", "", "", 30.),
                Action::ActivePlaylist => {
                    let _ = window.update(cx, |client, _, _| client.go_active());
                }
            }
            action.shows_window()
        }
    };
    if show {
        cx.activate(true);
        // X11 raises and restores a minimized window. Wayland compositors
        // without a recent input serial mark it as wanting attention instead.
        let _ = window.update(cx, |_, window, _| window.activate_window());
    }
}

/// A short stable name for a profile directory.
#[cfg(unix)]
fn profile_hash(data_dir: &Path) -> String {
    // FNV-1a: stable across Rust releases, unlike DefaultHasher.
    let canonical = fs::canonicalize(data_dir).unwrap_or_else(|_| data_dir.to_path_buf());
    let hash = canonical
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;
    use core::prelude::v1::test;

    fn args(list: &[&str]) -> Request {
        Request::from_args(list.iter().map(|s| (*s).to_owned()))
    }

    #[test]
    fn launch_arguments_map_to_one_request() {
        assert_eq!(args(&[]), Request::Activate);
        assert_eq!(
            args(&["podlist://playlist/a"]),
            Request::Open("podlist://playlist/a".into())
        );
        let opml = std::env::temp_dir().join("feeds.opml");
        let opml = opml.to_str().unwrap();
        assert_eq!(args(&[opml]), Request::File(opml.into()));
        assert_eq!(
            args(&["--action=play-pause"]),
            Request::Action(Action::PlayPause)
        );
        for other in [
            &["--action=rm"][..],
            &["relative.opml"],
            &["https://example.org/a.opml"],
            &["podlist://a", "podlist://b"],
            &["--action=play-pause", "podlist://a"],
        ] {
            assert_eq!(args(other), Request::Activate, "{other:?}");
        }
    }

    #[test]
    fn requests_are_bounded_authenticated_and_revalidated() {
        let line = |json: &str| format!("{json}\n").into_bytes();
        assert_eq!(
            parse(
                &line(r#"{"version":1,"request":"open","value":"podlist://view/x"}"#),
                ""
            ),
            Some(Request::Open("podlist://view/x".into()))
        );
        assert_eq!(
            parse(&line(r#"{"version":1,"request":"activate"}"#), ""),
            Some(Request::Activate)
        );
        for bad in [
            // Not a link or absolute OPML file once checked again.
            r#"{"version":1,"request":"open","value":"https://example.org"}"#,
            r#"{"version":1,"request":"file","value":"feeds.opml"}"#,
            r#"{"version":1,"request":"file","value":"/tmp/a.sh"}"#,
            r#"{"version":1,"request":"action","value":"delete-library"}"#,
            r#"{"version":1,"request":"command","value":"quit"}"#,
            r#"{"version":2,"request":"activate"}"#,
            "not json",
        ] {
            assert_eq!(parse(&line(bad), ""), None, "{bad}");
        }
        // An unterminated (truncated at the bound) line is refused.
        assert_eq!(parse(br#"{"version":1,"request":"activate"}"#, ""), None);
        let authed = line(r#"{"version":1,"auth":"s3cret","request":"activate"}"#);
        assert_eq!(parse(&authed, "s3cret"), Some(Request::Activate));
        assert_eq!(parse(&authed, "other!"), None);
        assert_eq!(
            parse(&line(r#"{"version":1,"request":"activate"}"#), "s3cret"),
            None
        );
    }

    #[test]
    fn one_process_per_profile_and_profiles_are_separate() {
        let base = std::env::temp_dir().join(format!("podlist-activation-{}", std::process::id()));
        let (a, b) = (base.join("a"), base.join("b"));
        let Claim::Primary(first) = claim(&a, &Request::Activate).unwrap() else {
            panic!("first claim should own the profile");
        };
        // Another profile is independent.
        let Claim::Primary(other) = claim(&b, &Request::Activate).unwrap() else {
            panic!("separate profile should get its own instance");
        };
        let link = Request::Open("podlist://podcast/p1".into());
        assert!(matches!(claim(&a, &link).unwrap(), Claim::Forwarded));
        assert_eq!(first.requests.recv_blocking().unwrap(), link);
        assert!(other.requests.try_recv().is_err());
        // Garbage, oversized and slow clients get no request through.
        let (mut raw, _) = Endpoint::connect(&a, &File::open(a.join(LOCK_FILE)).unwrap()).unwrap();
        // The server stops reading at the bound, so the end of the write may fail.
        let _ = raw.write_all(&vec![b'x'; MAX_MESSAGE as usize + 10]);
        let mut reply = String::new();
        let _ = raw.read_to_string(&mut reply);
        assert!(!reply.starts_with("OK"), "{reply}");
        assert!(first.requests.try_recv().is_err());
        drop(first);
        // Once the first process ends the next launch owns the profile.
        let Claim::Primary(next) = claim(&a, &Request::Activate).unwrap() else {
            panic!("lock should be free after the first instance ends");
        };
        drop((next, other));
        let _ = fs::remove_dir_all(&base);
    }
}
