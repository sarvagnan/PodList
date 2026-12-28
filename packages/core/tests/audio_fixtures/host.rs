//! A host on this machine that sends one file, with or without byte ranges, and only as
//! far as the test lets it.

use podlist_core::playback::AudioInput;
use podlist_core::playback::stream::{StreamCache, StreamControl, StreamRequest};
use std::io::{self, BufRead, BufReader, ErrorKind, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Answer {
    /// The bytes that were asked for.
    Ranges,
    /// The whole file from its start: with its length, chunked, or until it hangs up.
    Length,
    Chunked,
    Unframed,
}

pub struct Host {
    pub url: String,
    pub size: usize,
    allowed: Arc<AtomicU64>,
    sent: Arc<AtomicU64>,
    count: Arc<AtomicUsize>,
}

impl Host {
    /// Sends `audio` up to `cut`, and then ends the connection.
    pub fn new(audio: &[u8], answer: Answer, cut: Option<usize>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = Self {
            url: format!("http://{}/episode", listener.local_addr().unwrap()),
            size: audio.len(),
            allowed: Arc::new(AtomicU64::new(u64::MAX)),
            sent: Arc::default(),
            count: Arc::default(),
        };
        let audio = Arc::new(audio.to_vec());
        let (allowed, sent, count) = (host.allowed.clone(), host.sent.clone(), host.count.clone());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let audio = audio.clone();
                let (allowed, sent, count) = (allowed.clone(), sent.clone(), count.clone());
                // The client may leave at any time.
                thread::spawn(move || {
                    count.fetch_add(1, SeqCst);
                    let _ = respond(stream.unwrap(), &audio, answer, cut, &allowed, &sent);
                });
            }
        });
        host
    }

    /// Stop at this byte until more is allowed.
    pub fn allow(&self, bytes: usize) {
        self.allowed.store(bytes as u64, SeqCst);
    }

    pub fn allow_all(&self) {
        self.allowed.store(u64::MAX, SeqCst);
    }

    pub fn sent(&self) -> u64 {
        self.sent.load(SeqCst)
    }

    pub fn count(&self) -> usize {
        self.count.load(SeqCst)
    }

    /// With nothing loaded ahead, so that every byte sent was needed.
    pub fn uncached(&self) -> AudioInput {
        AudioInput::RemoteUrl {
            url: self.url.clone(),
            bearer: None,
            hint: None,
        }
    }

    pub fn cached(&self, dir: &Dir) -> (AudioInput, StreamControl) {
        let cache = StreamCache::with_free_space(dir.0.join("streams"), |_| Some(10 << 30));
        let request = StreamRequest::new(self.url.clone(), None, None, cache);
        let control = request.control();
        let hint = None;
        (AudioInput::Stream { request, hint }, control)
    }
}

fn respond(
    mut stream: TcpStream,
    audio: &[u8],
    answer: Answer,
    cut: Option<usize>,
    allowed: &AtomicU64,
    sent: &AtomicU64,
) -> io::Result<()> {
    let mut range = None;
    let mut lines = BufReader::new(stream.try_clone()?).lines();
    loop {
        let line = lines.next().ok_or(ErrorKind::UnexpectedEof)??;
        if line.is_empty() {
            break;
        }
        if let Some(bytes) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
            let (from, to) = bytes.split_once('-').unwrap();
            let last = to
                .parse::<usize>()
                .unwrap_or(usize::MAX)
                .min(audio.len() - 1);
            range = Some((from.parse::<usize>().unwrap(), last));
        }
    }
    let total = audio.len();
    let (from, to, head) = match (answer, range) {
        (Answer::Ranges, Some((from, last))) => {
            let length = last + 1 - from;
            let head = format!(
                "206 Partial Content\r\nContent-Range: bytes {from}-{last}/{total}\r\n\
                 ETag: \"a\"\r\nContent-Length: {length}\r\n"
            );
            (from, last + 1, head)
        }
        (Answer::Chunked, _) => (0, total, "200 OK\r\nTransfer-Encoding: chunked\r\n".into()),
        (Answer::Unframed, _) => (0, total, "200 OK\r\n".into()),
        _ => (0, total, format!("200 OK\r\nContent-Length: {total}\r\n")),
    };
    write!(stream, "HTTP/1.1 {head}Connection: close\r\n\r\n")?;
    let end = to.min(cut.unwrap_or(to));
    let mut at = from;
    while at < end {
        let next = (at + 2048).min(end);
        while next as u64 > allowed.load(SeqCst) {
            thread::sleep(Duration::from_millis(1));
        }
        if answer == Answer::Chunked {
            write!(stream, "{:x}\r\n", next - at)?;
        }
        stream.write_all(&audio[at..next])?;
        if answer == Answer::Chunked {
            stream.write_all(b"\r\n")?;
        }
        sent.fetch_add((next - at) as u64, SeqCst);
        at = next;
    }
    if answer == Answer::Chunked && cut.is_none() {
        stream.write_all(b"0\r\n\r\n")?;
    }
    Ok(())
}

pub struct Dir(PathBuf);

impl Dir {
    pub fn path(&self) -> &std::path::Path {
        &self.0
    }

    pub fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("podlist-audio-{}", unique()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

fn unique() -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    format!("{}-{}", std::process::id(), NEXT.fetch_add(1, SeqCst))
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !done() {
        assert!(Instant::now() < deadline, "waiting for {what}");
        thread::sleep(Duration::from_millis(2));
    }
}
