use super::audio::{self, Frame, Movie};
use podlist_core::domain::id3_chapters::id3_tag_byte_length;
use reqwest::{
    Client, StatusCode, Url,
    dns::{Addrs, Name, Resolve, Resolving},
};
use std::{
    net::IpAddr,
    sync::{Arc, LazyLock},
    time::Duration,
};

const SIZE: u64 = 16 * 1024;

// Enclosures come from publishers and can redirect. Apply the restriction on
// every connection, in the resolver used by the socket, without a second lookup.
struct PublicDns;
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !v.is_private()
                && !v.is_loopback()
                && !v.is_link_local()
                && !v.is_documentation()
                && a != 0
                && a < 224
                && !(a == 100 && (64..128).contains(&b))
                && !(a == 198 && (18..=19).contains(&b))
                && !(a == 192 && ((b == 0 && c == 0) || (b == 88 && c == 99)))
        }
        IpAddr::V6(v) => {
            let [a, b, ..] = v.segments();
            (0x2000..0x4000).contains(&a)
                && a != 0x2002
                && !(a == 0x2001 && (b < 0x200 || b == 0xdb8))
        }
    }
}
impl Resolve for PublicDns {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let addresses = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|addr| public(addr.ip()))
                .collect::<Vec<_>>();
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}
fn permitted(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.domain().is_some()
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}
pub(super) static CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .no_proxy()
        .no_gzip()
        .no_brotli()
        .referer(false)
        .user_agent("PodList/0.1 (episode duration)")
        .dns_resolver(Arc::new(PublicDns))
        .redirect(reqwest::redirect::Policy::custom(|a| {
            if a.previous().len() > 5
                || !permitted(a.url())
                || (a.url().scheme() == "http"
                    && a.previous().iter().any(|u| u.scheme() == "https"))
            {
                a.stop()
            } else {
                a.follow()
            }
        }))
        .build()
        .unwrap()
});

pub(super) struct Window {
    pub start: u64,
    pub total: u64,
    pub bytes: Vec<u8>,
}

struct Source<'a> {
    client: &'a Client,
    url: Url,
    total: Option<u64>,
    etag: Option<String>,
}

impl Source<'_> {
    async fn read(&mut self, start: u64) -> Option<Window> {
        let end = start.checked_add(SIZE - 1)?;
        let mut request = self
            .client
            .get(self.url.clone())
            .header("accept-encoding", "identity")
            .header("range", format!("bytes={start}-{end}"));
        if let Some(tag) = &self.etag {
            request = request.header("if-range", tag);
        }
        let response = request.send().await.ok()?;
        // Drop hosts that ignore Range without consuming their response body.
        if response.status() != StatusCode::PARTIAL_CONTENT {
            return None;
        }
        let headers = response.headers();
        let range = headers
            .get("content-range")?
            .to_str()
            .ok()?
            .strip_prefix("bytes ")?;
        let (span, total) = range.split_once('/')?;
        let total = total.parse::<u64>().ok()?;
        let last = end.min(total.checked_sub(1)?);
        if self.total.is_some_and(|n| n != total) || span != format!("{start}-{last}") {
            return None;
        }
        let tag = headers
            .get("etag")
            .and_then(|h| h.to_str().ok())
            .filter(|s| s.starts_with('"'));
        if self.etag.as_deref().zip(tag).is_some_and(|(a, b)| a != b) {
            return None;
        }
        if self.total.is_none() {
            self.etag = tag.map(str::to_owned);
            self.url = response.url().clone();
            self.total = Some(total);
        }
        let len = (last.checked_sub(start)? + 1) as usize;
        let bytes = crate::library::bytes(response, len).await?;
        (bytes.len() == len).then_some(Window {
            start,
            total,
            bytes,
        })
    }

    async fn measure(&mut self) -> Option<f64> {
        let head = self.read(0).await?;
        if head.bytes.get(4..8) == Some(b"ftyp") {
            let mut movie = audio::movie(&head)?;
            if let Movie::Next(offset) = movie {
                movie = audio::movie(&self.read(offset).await?)?;
            }
            return match movie {
                Movie::Seconds(s) => Some(s),
                _ => None,
            };
        }
        let start = if head.bytes.starts_with(b"ID3") {
            id3_tag_byte_length(&head.bytes)? as u64
        } else {
            0
        };
        if start >= head.total {
            return None;
        }
        let extra;
        let bytes = if start != 0 && start + SIZE / 2 > head.bytes.len() as u64 {
            extra = self.read(start).await?;
            &extra.bytes[..]
        } else {
            &head.bytes[start as usize..]
        };
        let frame = Frame::parse(bytes)?;
        if let Some(seconds) = frame.frame_seconds(bytes) {
            return Some(seconds);
        }
        if !frame.constant(bytes) {
            return None;
        }
        if head.total <= SIZE {
            return frame.estimate(start, &head);
        }
        frame.estimate(start, &self.read(head.total - SIZE).await?)
    }
}

pub(super) async fn measure(client: &Client, url: &str) -> Option<f64> {
    let url = Url::parse(url).ok()?;
    if !permitted(&url) {
        return None;
    }

    let mut source = Source {
        client,
        url,
        total: None,
        etag: None,
    };
    tokio::time::timeout(Duration::from_secs(12), source.measure())
        .await
        .ok()?
        .filter(|s| *s > 0. && *s <= 86400.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automated_requests_only_contact_public_hosts() {
        for url in [
            "file:///podcast",
            "http://127.0.0.1/test",
            "http://[::1]/",
            "http://host.example:8765/",
            "https://me:pwd@host.example/",
        ] {
            assert!(!permitted(&Url::parse(url).unwrap()));
        }
        assert!(permitted(
            &Url::parse("https://cdn.example/audio?a=1").unwrap()
        ));
        for ip in [
            "127.0.0.1",
            "169.254.169.254",
            "10.20.2.3",
            "100.64.1.1",
            "192.168.1.1",
            "::1",
            "::ffff:127.0.0.1",
            "fd00::2",
            "fe80::1",
            "2002:7f00:1::1",
        ] {
            assert!(!public(ip.parse().unwrap()));
        }
        assert!(public("1.1.1.1".parse().unwrap()));
        assert!(public("2606:4700:4700::1111".parse().unwrap()));
    }

    #[tokio::test]
    async fn ignores_full_inconsistent_and_truncated_responses() {
        use axum::{Router, routing::get};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = Client::builder()
            .no_proxy()
            .resolve("podcast.example", listener.local_addr().unwrap())
            .build()
            .unwrap();
        let routes = Router::new()
            .route("/no-range", get(|| async { "complete" }))
            .route(
                "/wrong",
                get(|| async {
                    (
                        StatusCode::PARTIAL_CONTENT,
                        [("content-range", "bytes 1-3/4")],
                        "abc",
                    )
                }),
            )
            .route(
                "/short",
                get(|| async {
                    (
                        StatusCode::PARTIAL_CONTENT,
                        [("content-range", "bytes 0-4/5")],
                        "abc",
                    )
                }),
            )
            .route(
                "/changed",
                get(|| async {
                    (
                        StatusCode::PARTIAL_CONTENT,
                        [("content-range", "bytes 0-2/3")],
                        "abc",
                    )
                }),
            );
        let server = tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
        for path in ["no-range", "wrong", "short", "changed"] {
            let mut src = Source {
                client: &client,
                url: Url::parse(&format!("http://podcast.example/{path}")).unwrap(),
                total: (path == "changed").then_some(4),
                etag: None,
            };
            assert!(src.read(0).await.is_none());
        }
        server.abort();
    }
}
