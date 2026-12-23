//! Bounded reads from the connected server's `/api/reads/*`, for lists this Device's
//! replica can't answer yet. Every call blocks: run them off the thread that owns the
//! [`LibraryPager`](super::LibraryPager), and hand it the answers.

use super::{SyncError, SyncTransport};
use crate::domain::view_query::ViewQueryInput;
use crate::storage::{EpisodeSummary, LocalDatabase, PAGE_SIZE};
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::thread;
use std::time::Duration;

/// Pages to follow on a server that only pages forward before giving up on a far jump.
const MAX_WALK: usize = 25;

/// The version of the server's Library a page was read from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub struct ReadCursors {
    pub state: i64,
    pub library: i64,
}

impl ReadCursors {
    /// The replica holds exactly this version, with no edits the server hasn't seen.
    pub fn matches_replica(self, db: &LocalDatabase) -> bool {
        let cursor = |key| {
            db.get_meta(key)
                .ok()
                .flatten()
                .and_then(|v| v.parse::<i64>().ok())
        };
        cursor("libraryCursor") == Some(self.library)
            && cursor("userCursor") == Some(self.state)
            && !db.has_outbox().unwrap_or(true)
    }
}

/// Up to [`PAGE_SIZE`] rows of a list, in order from `offset`.
#[derive(Debug, Clone)]
pub struct ListPage {
    pub offset: usize,
    pub total: usize,
    pub cursors: ReadCursors,
    pub rows: Vec<EpisodeSummary>,
}

/// A Podcast as the server lists it, for the sidebar until its own rows arrive.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ServerPodcast {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub unplayed: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    #[serde(default)]
    subscription_id: String,
    title: String,
    podcast: String,
    #[serde(default)]
    published: i64,
    duration: Option<f64>,
    artwork_url: Option<String>,
    #[serde(default)]
    website_url: Option<String>,
    #[serde(default)]
    played: bool,
    #[serde(default)]
    starred: bool,
}

impl From<Row> for EpisodeSummary {
    fn from(r: Row) -> Self {
        Self {
            id: r.id,
            subscription_id: r.subscription_id,
            title: r.title,
            podcast: r.podcast,
            published: r.published,
            duration: r.duration,
            entry_position: None,
            is_cursor: false,
            played: r.played,
            starred: r.starred,
            artwork_url: r.artwork_url,
            website_url: r.website_url,
            audio_url: String::new(),
        }
    }
}

#[derive(Deserialize)]
struct Page<T> {
    items: Vec<T>,
    total: usize,
    continuation: Option<String>,
    cursors: ReadCursors,
    offset: Option<usize>,
}

/// Reads the pages of one list at a time over any [`SyncTransport`]. Servers that predate
/// `offset` are walked with their continuations. Keep one per thread that reads.
#[derive(Default)]
pub struct ListReader {
    list: String,
    tokens: BTreeMap<usize, String>,
}

impl ListReader {
    /// One page of a list, starting at `offset`, which is a multiple of [`PAGE_SIZE`].
    pub fn read(
        &mut self,
        transport: &impl SyncTransport,
        input: &ViewQueryInput,
        offset: usize,
    ) -> Result<ListPage, SyncError> {
        retry(|| self.read_once(transport, input, offset))
    }

    fn read_once(
        &mut self,
        transport: &impl SyncTransport,
        input: &ViewQueryInput,
        offset: usize,
    ) -> Result<ListPage, SyncError> {
        let base = json!({
            "filter": input.filter,
            "sort": input.sort,
            "limit": input.limit,
            "pageSize": PAGE_SIZE,
        });
        let list = base.to_string();
        if self.list != list {
            *self = Self {
                list,
                tokens: BTreeMap::new(),
            };
        }
        let ask = |extra: (&str, serde_json::Value)| -> Result<Page<Row>, SyncError> {
            let mut body = base.clone();
            body[extra.0] = extra.1;
            let text = transport.request("POST", "/api/reads/filter", Some(&body.to_string()))?;
            Ok(serde_json::from_str(&text)?)
        };
        let done = |page: Page<Row>| ListPage {
            offset,
            total: page.total,
            cursors: page.cursors,
            rows: page.items.into_iter().map(Into::into).collect(),
        };
        if self.tokens.is_empty() {
            let page = ask(("offset", offset.into()))?;
            if page.offset == Some(offset) {
                return Ok(done(page));
            }
            // This is the first page, whatever was asked for.
            if let Some(token) = &page.continuation {
                self.tokens.insert(PAGE_SIZE, token.clone());
            }
            if offset == 0 {
                return Ok(done(page));
            }
            if offset >= page.total {
                // The list ends before this. These rows belong at the top, not here.
                return Ok(ListPage {
                    offset,
                    total: page.total,
                    cursors: page.cursors,
                    rows: Vec::new(),
                });
            }
        } else if offset == 0 {
            let page = ask(("offset", 0.into()))?;
            self.tokens.clear();
            if let Some(token) = &page.continuation {
                self.tokens.insert(PAGE_SIZE, token.clone());
            }
            return Ok(done(page));
        }
        for _ in 0..MAX_WALK {
            let Some((&at, token)) = self.tokens.range(..=offset).next_back() else {
                break;
            };
            let page = match ask(("continuation", token.clone().into())) {
                Ok(page) => page,
                Err(error) => {
                    // Changed or expired. The next read starts again from the top.
                    self.tokens.clear();
                    return Err(error);
                }
            };
            if let Some(token) = &page.continuation {
                self.tokens.insert(at + PAGE_SIZE, token.clone());
            }
            if at == offset {
                return Ok(done(page));
            }
            if page.continuation.is_none() {
                break;
            }
        }
        Err(SyncError::InvalidResponse(
            "This part of the list opens when syncing finishes".into(),
        ))
    }
}

/// One retry covers a kept connection the server had already closed.
fn retry<T>(mut read: impl FnMut() -> Result<T, SyncError>) -> Result<T, SyncError> {
    match read() {
        Err(SyncError::Network(_)) => {
            thread::sleep(Duration::from_millis(100));
            read()
        }
        other => other,
    }
}

/// Rows for known Episodes. Those the server no longer has are left out.
pub fn read_titles(
    transport: &impl SyncTransport,
    ids: &[String],
) -> Result<Vec<EpisodeSummary>, SyncError> {
    let mut rows = Vec::with_capacity(ids.len());
    for ids in ids.chunks(200) {
        let body = json!({ "ids": ids }).to_string();
        let text = retry(|| transport.request("POST", "/api/reads/episodes", Some(&body)))?;
        let page: Vec<Row> = serde_json::from_str(&text)?;
        rows.extend(page.into_iter().map(EpisodeSummary::from));
    }
    Ok(rows)
}

/// One page of the server's Podcasts, and where the next one starts.
pub fn read_podcasts(
    transport: &impl SyncTransport,
    continuation: Option<&str>,
) -> Result<(Vec<ServerPodcast>, Option<String>), SyncError> {
    let path = match continuation {
        Some(token) => {
            let token: String = url::form_urlencoded::byte_serialize(token.as_bytes()).collect();
            format!("/api/reads/subscriptions?pageSize=200&continuation={token}")
        }
        None => "/api/reads/subscriptions?pageSize=200".into(),
    };
    let text = retry(|| transport.request("GET", &path, None))?;
    let page: Page<ServerPodcast> = serde_json::from_str(&text)?;
    Ok((page.items, page.continuation))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;
    use crate::domain::types::{ViewFilter, ViewSort};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Server {
        rows: usize,
        random: bool,
        requests: AtomicUsize,
    }
    impl SyncTransport for Server {
        fn request(&self, _: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
            assert_eq!(path, "/api/reads/filter");
            self.requests.fetch_add(1, Ordering::Relaxed);
            let body: serde_json::Value = serde_json::from_str(body.unwrap()).unwrap();
            let size = body["pageSize"].as_u64().unwrap() as usize;
            let token = body["continuation"].as_str().map(|t| t.parse().unwrap());
            let asked = body["offset"].as_u64().map(|n| n as usize);
            let start = token.or(asked.filter(|_| self.random)).unwrap_or(0);
            let end = self.rows.min(start + size);
            let items: Vec<_> = (start..end)
                .map(|n| {
                    json!({"id": n.to_string(), "title": "T", "podcast": "P", "published": 1,
                    "duration": null, "artworkUrl": null, "played": false, "starred": false})
                })
                .collect();
            let mut page = json!({"items": items, "total": self.rows,
                "cursors": {"state": 1, "library": 1},
                "continuation": (!self.random && end < self.rows).then(|| end.to_string())});
            if self.random && asked.is_some() {
                page["offset"] = json!(start);
            }
            Ok(page.to_string())
        }
    }

    fn all() -> ViewQueryInput {
        ViewQueryInput {
            filter: ViewFilter::default(),
            sort: ViewSort::PublishedDesc,
            limit: None,
        }
    }

    #[test]
    fn any_page_reads_directly_or_by_walking_an_older_server() {
        for (random, expected) in [(true, 3), (false, 7)] {
            let server = Server {
                rows: 1000,
                random,
                requests: AtomicUsize::new(0),
            };
            let mut walk = ListReader::default();
            for offset in [PAGE_SIZE * 4, PAGE_SIZE * 2, 0] {
                let page = walk.read(&server, &all(), offset).unwrap();
                assert_eq!((page.offset, page.total), (offset, 1000));
                assert_eq!(page.rows[0].id, offset.to_string());
                assert_eq!(page.rows.len(), PAGE_SIZE.min(1000 - offset));
            }
            // The older server answers the first page, then one page per step (5). The
            // tokens in hand make each later jump a single request.
            assert_eq!(server.requests.load(Ordering::Relaxed), expected);
        }
    }

    #[test]
    fn a_far_jump_on_an_older_server_is_refused_not_misplaced() {
        let server = Server {
            rows: 1_000_000,
            random: false,
            requests: AtomicUsize::new(0),
        };
        assert!(
            ListReader::default()
                .read(&server, &all(), PAGE_SIZE * 2000)
                .is_err()
        );
        assert!(server.requests.load(Ordering::Relaxed) <= MAX_WALK + 1);
    }

    #[test]
    fn past_the_end_of_an_older_server_is_empty_rather_than_the_first_page() {
        let server = Server {
            rows: 100,
            random: false,
            requests: AtomicUsize::new(0),
        };
        let page = ListReader::default()
            .read(&server, &all(), PAGE_SIZE * 2)
            .unwrap();
        assert_eq!((page.offset, page.total), (PAGE_SIZE * 2, 100));
        assert!(page.rows.is_empty());
    }
}
