//! Reads catalogue pages ahead of the one being saved.
//!
//! Each page names the place where the next one starts, so asking for one at a time leaves the
//! server idle while a page is unpacked and saved, and the writer idle while the server answers.
//! While a full page holds one entry for every number of the server's change log, the next pages
//! can be asked for without waiting: each starts a page length further on. A guess that turns out
//! wrong is thrown away and that page is asked for from where the last one ended, so what is
//! saved, and in which order, never depends on it.
//!
//! A sync that needs only a page or two sends the same requests as without this.

use super::client::{LibraryPage, SyncError};
use super::transport::SyncTransport;
use crate::domain::types::Subscription;
use crate::storage::import::CatalogueRow;
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread::Scope;
use std::time::Duration;

/// Entries in a full page, unless a request asks for another number.
const PAGE: i64 = 500;

/// One page, with its Episodes ready to be saved.
pub(super) struct Page {
    pub cursor: i64,
    pub more: bool,
    pub subscriptions: Vec<Subscription>,
    pub rows: Vec<CatalogueRow>,
    entries: i64,
}

impl Page {
    /// Whether this was read before the log got as far as where it starts. The page before it said
    /// that there is more, so it doesn't end the catalogue and has to be asked for again.
    fn too_early(&self) -> bool {
        self.entries == 0 && !self.more
    }
}

pub(super) fn read(transport: &impl SyncTransport, since: i64) -> Result<Page, SyncError> {
    let path = format!("/api/library/changes?since={since}");
    let text = transport.request("GET", &path, None)?;
    let page: LibraryPage = serde_json::from_str(&text)?;
    drop(text);
    if page.cursor < since || (page.more && page.cursor == since) {
        return Err(SyncError::InvalidResponse(
            "Library cursor did not advance".into(),
        ));
    }
    let entries = (page.subscriptions.len() + page.episodes.len()) as i64;
    let mut subscriptions = page.subscriptions;
    subscriptions.extend(page.referenced_subscriptions.unwrap_or_default());
    let rows = page.episodes.into_iter().map(CatalogueRow::new);
    Ok(Page {
        cursor: page.cursor,
        more: page.more,
        subscriptions,
        rows: rows.collect::<Result<_, _>>()?,
        entries,
    })
}

type Answer = Result<Page, SyncError>;

pub(super) enum Ready {
    Page(Page),
    NotYet,
    /// Ask with [`ReadAhead::next`].
    Nothing,
}

fn lost() -> SyncError {
    SyncError::InvalidResponse("A catalogue request stopped".into())
}

pub(super) struct ReadAhead<'scope, 'env, T> {
    scope: &'scope Scope<'scope, 'env>,
    transport: &'env T,
    /// Where the next page to save starts.
    cursor: i64,
    /// Pages asked for, in order, and where each starts.
    asked: VecDeque<(i64, Receiver<Answer>)>,
    window: usize,
    /// The most pages to ask for before they can be saved. Each takes one or two megabytes.
    most: usize,
    failed: Option<SyncError>,
}

impl<'scope, 'env, T: SyncTransport> ReadAhead<'scope, 'env, T> {
    pub fn new(
        scope: &'scope Scope<'scope, 'env>,
        transport: &'env T,
        cursor: i64,
        most: usize,
    ) -> Self {
        Self {
            scope,
            transport,
            cursor,
            asked: VecDeque::new(),
            window: 0,
            most,
            failed: None,
        }
    }

    /// Forget what was asked for, and go on from `cursor`.
    pub fn restart(&mut self, cursor: i64) {
        self.cursor = cursor;
        self.asked.clear();
        self.window = 0;
        self.failed = None;
    }

    /// The next page, however long it takes.
    pub fn next(&mut self) -> Answer {
        if let Some(error) = self.failed.take() {
            return Err(error);
        }
        let answer = match self.asked.pop_front() {
            Some((since, page)) if since == self.cursor => Some(page.recv().map_err(|_| lost())?),
            _ => None,
        };
        let answer = match answer {
            Some(answer) if !answer.as_ref().is_ok_and(Page::too_early) => answer,
            _ => {
                self.restart(self.cursor);
                read(self.transport, self.cursor)
            }
        };
        if self.transport.stopped() {
            return Err(SyncError::InvalidResponse("Stopped".into()));
        }
        answer.map(|page| self.follow(page))
    }

    /// The next page if it has been asked for and arrives within `wait`.
    pub fn ready(&mut self, wait: Duration) -> Ready {
        let answer = match self.asked.front() {
            Some((since, page)) if *since == self.cursor && self.failed.is_none() => {
                page.recv_timeout(wait)
            }
            _ => return Ready::Nothing,
        };
        let answer = match answer {
            Err(RecvTimeoutError::Timeout) => return Ready::NotYet,
            Err(RecvTimeoutError::Disconnected) => Err(lost()),
            Ok(answer) => answer,
        };
        self.asked.pop_front();
        match answer {
            Ok(page) if page.too_early() => {
                self.restart(self.cursor);
                Ready::Nothing
            }
            Ok(page) => Ready::Page(self.follow(page)),
            Err(error) => {
                // Save what came before it first.
                self.failed = Some(error);
                Ready::Nothing
            }
        }
    }

    /// Ask for the pages after this one.
    fn follow(&mut self, page: Page) -> Page {
        let span = page.cursor - self.cursor;
        self.cursor = page.cursor;
        if self
            .asked
            .front()
            .is_some_and(|(since, _)| *since != self.cursor)
        {
            self.asked.clear();
        }
        if !page.more || page.entries < PAGE {
            // The last page, or a server with pages of its own size.
            self.window = 0;
            return page;
        }
        // Where the log has gaps, only the next page's start is known.
        self.window = match span == PAGE && page.entries == PAGE {
            true => (self.window * 2).max(1),
            false => 1,
        }
        .min(self.most);
        let mut since = self
            .asked
            .back()
            .map_or(self.cursor, |(last, _)| last + PAGE);
        while self.asked.len() < self.window {
            let (transport, (answer, page)) = (self.transport, channel());
            // Nobody is listening any more if the guess was wrong.
            self.scope
                .spawn(move || _ = answer.send(read(transport, since)));
            self.asked.push_back((since, page));
            since += PAGE;
        }
        page
    }
}
