#![allow(clippy::unwrap_used, clippy::panic)]
use crate::{CoreFfiError, CoreLibrary, CoreSecretsStore};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

pub(crate) struct NoSecrets;
impl CoreSecretsStore for NoSecrets {
    fn read(&self, _: String) -> Result<Option<String>, CoreFfiError> {
        Ok(None)
    }
    fn write(&self, _: String, _: String) -> Result<(), CoreFfiError> {
        panic!("a credential was written")
    }
    fn delete(&self, _: String) -> Result<(), CoreFfiError> {
        panic!("a credential was deleted")
    }
}

/// A Library in a directory of its own, removed at the end.
pub(crate) struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Home {
    pub(crate) fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!("podlist-ffi-{}-{n}", std::process::id())))
    }
    pub(crate) fn open(&self) -> Arc<CoreLibrary> {
        let path = self.0.join("podlist.sqlite");
        CoreLibrary::open(path.to_str().unwrap().into(), Box::new(NoSecrets)).unwrap()
    }
}

/// Respond with a status, body and optional ETag for each requested path.
pub(crate) fn serve_with_etag(
    answer: impl Fn(&str) -> (u16, String, Option<String>) + Send + Sync + 'static,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let answer = Arc::new(answer);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let (mut stream, answer) = (stream.unwrap(), Arc::clone(&answer));
            thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let path = line.split(' ').nth(1).unwrap().to_owned();
                let mut length = 0;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    let Some((name, value)) = header.trim().split_once(": ") else {
                        break;
                    };
                    if name.eq_ignore_ascii_case("content-length") {
                        length = value.parse().unwrap();
                    }
                }
                reader.read_exact(&mut vec![0; length]).unwrap();
                let (status, body, etag) = answer(&path);
                let header = etag.map_or_else(String::new, |tag| format!("ETag: {tag}\r\n"));
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\n{header}Connection: close\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    origin
}
