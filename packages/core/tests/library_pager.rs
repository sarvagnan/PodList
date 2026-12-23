//! The path a phone takes through a first import with only `storage` and `sync`: page the
//! server's list, edit it, and hand over to this Device's own order.
#![cfg(feature = "sync")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::reducer::apply_operations;
use podlist_core::domain::types::{
    Change, DeviceKind, Entry, Episode, EpisodeState, Operation, Placement, Played, PlayedFilter,
    PlayedSource, Playlist, State, Subscription, View, ViewFilter, ViewSort,
};
use podlist_core::storage::{
    BLOCK_SIZE, EpisodeListQuery, EpisodeSummary, LocalDatabase, OrderStamp, PAGE_SIZE,
};
use podlist_core::sync::{
    LibraryPager, ListReader, ListRequest, ListUpdate, RangeUpdate, SyncClient, SyncError,
    SyncTransport, Want, read_podcasts, read_titles, show_local_state,
};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const EPISODES: usize = 1_000;

#[derive(Default)]
struct Library {
    state: State,
    operations: Vec<Operation>,
    reads: usize,
}

/// A protocol 12 server without the network.
#[derive(Clone, Default)]
struct Server(Arc<Mutex<Library>>);

fn id(i: usize) -> String {
    format!("ep-{i:04}")
}

fn episode(i: usize) -> Episode {
    Episode {
        id: id(i),
        subscription_id: "pod".into(),
        guid: id(i),
        title: format!("Episode {i}"),
        description: String::new(),
        published: 1_000_000 - i as i64,
        duration: None,
        audio_url: "https://example.test/a.mp3".into(),
        website_url: None,
        artwork: None,
        chapters: Vec::new(),
        audio_updated_at: None,
    }
}

fn row(state: &State, i: usize) -> Value {
    let facts = state.episode_states.get(&id(i));
    json!({ "id": id(i), "subscriptionId": "pod", "title": format!("Episode {i}"),
        "podcast": "Podcast", "published": 1_000_000 - i, "duration": null,
        "artworkUrl": null, "played": facts.is_some_and(|f| f.played.is_some()),
        "starred": facts.is_some_and(|f| f.starred) })
}

impl SyncTransport for Server {
    fn request(&self, _: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
        let mut server = self.0.lock().unwrap();
        let (route, query) = path.split_once('?').unwrap_or((path, ""));
        let body: Value = body.map_or(Value::Null, |b| serde_json::from_str(b).unwrap());
        let answer = match route {
            "/api/health" => json!({ "status": "ok", "protocolVersion": 12 }),
            "/api/devices" => body,
            "/api/sync/push" => {
                let sent: Vec<Operation> =
                    serde_json::from_value(body["operations"].clone()).unwrap();
                server.state = apply_operations(&server.state, &sent, None).state;
                server.operations.extend(sent);
                json!({ "cursor": server.operations.len() + 1, "accepted": 1 })
            }
            "/api/sync/pull" => json!({ "cursor": server.operations.len() + 1,
                "snapshot": server.state, "operations": [] }),
            "/api/library/changes" => {
                let start: usize = query.strip_prefix("since=").unwrap().parse().unwrap();
                let end = EPISODES.min(start + 300);
                let podcast = Subscription {
                    id: "pod".into(),
                    feed_url: "https://example.test/feed".into(),
                    website_url: None,
                    title: "Podcast".into(),
                    author: None,
                    description: None,
                    artwork: None,
                    subscribed_at: 1,
                    unsubscribed_at: None,
                    played_threshold: None,
                    playback_settings: Default::default(),
                };
                json!({ "cursor": end, "more": end < EPISODES, "subscriptions": [podcast],
                    "episodes": (start..end).map(episode).collect::<Vec<_>>() })
            }
            "/api/reads/filter" => {
                server.reads += 1;
                let offset = body["offset"].as_u64().unwrap() as usize;
                let end = EPISODES.min(offset + body["pageSize"].as_u64().unwrap() as usize);
                json!({ "items": (offset..end).map(|i| row(&server.state, i)).collect::<Vec<_>>(),
                    "total": EPISODES, "offset": offset, "continuation": null,
                    "cursors": { "state": server.operations.len() + 1, "library": EPISODES } })
            }
            "/api/reads/episodes" => json!([row(&server.state, 7)]),
            "/api/reads/subscriptions" => json!({ "items": [{ "id": "pod", "title": "Podcast" }],
                "total": 1, "continuation": null, "cursors": { "state": 1, "library": 1 } }),
            _ => return Err(SyncError::HttpStatus(404)),
        };
        Ok(answer.to_string())
    }
}

struct Phone {
    db: LocalDatabase,
    server: Server,
    reader: ListReader,
    pager: LibraryPager,
}

impl Phone {
    fn new() -> Self {
        Self {
            db: LocalDatabase::open_in_memory().unwrap(),
            server: Server::default(),
            reader: ListReader::default(),
            pager: LibraryPager::default(),
        }
    }

    fn open(&mut self, query: &EpisodeListQuery) {
        let (input, _) = query.view_input().unwrap();
        let ask = self.pager.open(Box::new(input), 0, false);
        let page = self.read(&ask);
        assert!(matches!(
            self.pager.list_loaded(ask.request, page, 0),
            ListUpdate::Replaced
        ));
    }

    fn read(&mut self, ask: &ListRequest) -> Result<podlist_core::sync::ListPage, SyncError> {
        self.reader.read(&self.server, &ask.input, ask.offset)
    }

    /// One block as a client would show it.
    fn block(&mut self, offset: usize) -> Vec<EpisodeSummary> {
        match self.pager.want(offset) {
            Want::Ready => {}
            Want::Server(ask) => {
                let page = self.read(&ask);
                assert!(matches!(
                    self.pager.range_loaded(ask.request, ask.offset, page, 0),
                    RangeUpdate::Ready
                ));
            }
            other => panic!("{other:?}"),
        }
        let (at, mut rows) = self.pager.take_wanted(offset, BLOCK_SIZE).remove(0);
        assert_eq!(at, offset);
        self.show(&mut rows, None);
        rows
    }

    fn show(&self, rows: &mut [EpisodeSummary], playlist: Option<&Playlist>) {
        let state = self.db.load_state().unwrap();
        self.pager
            .show_local_edits(rows, &self.db, &state, playlist)
            .unwrap();
    }

    /// Played and Starred of an Episode in the first block.
    fn facts(&mut self, i: usize) -> (bool, bool) {
        let row = &self.block(0)[i];
        (row.played, row.starred)
    }

    fn star(&mut self, i: usize, starred: bool) {
        self.edit(Change::SetStar {
            episode_id: id(i),
            starred,
        });
    }

    fn play(&mut self, i: usize, played: bool) {
        let episode_id = id(i);
        self.edit(if played {
            Change::MarkPlayed {
                episode_id,
                source: PlayedSource::User {},
            }
        } else {
            Change::MarkUnplayed { episode_id }
        });
    }

    /// The server knows this Episode as played and starred like this.
    fn on_server(&self, i: usize, played: bool, starred: bool) {
        let played = played.then_some(Played {
            at: 1,
            source: PlayedSource::User {},
        });
        self.server.0.lock().unwrap().state.episode_states.insert(
            id(i),
            EpisodeState {
                episode_id: id(i),
                played,
                starred,
            },
        );
    }

    fn edit(&mut self, change: Change) {
        SyncClient::<Server>::record_edit(&mut self.db, "phone", change, 5, false).unwrap();
    }

    fn sync(&mut self) {
        SyncClient::new(self.server.clone())
            .with_device_kind(DeviceKind::Android)
            .sync(&mut self.db, "Phone")
            .unwrap();
    }
}

fn all() -> EpisodeListQuery {
    EpisodeListQuery::Search {
        query: String::new(),
    }
}

fn unplayed() -> EpisodeListQuery {
    EpisodeListQuery::View {
        view: View {
            id: "unplayed".into(),
            name: "Unplayed".into(),
            filter: ViewFilter {
                played: Some(PlayedFilter::Unplayed),
                ..Default::default()
            },
            sort: ViewSort::PublishedDesc,
            limit: None,
        },
        now: 0,
        search: None,
    }
}

#[test]
fn a_first_import_pages_the_server_and_hands_over_in_place() {
    let mut phone = Phone::new();
    phone.open(&all());
    assert_eq!(phone.pager.window().unwrap().total(), EPISODES);
    assert_eq!(phone.block(BLOCK_SIZE * 10)[5].id, id(645));
    assert_eq!(phone.block(0)[0].id, id(0));
    assert_eq!(phone.server.0.lock().unwrap().reads, 2, "one page per jump");

    // Starred here, unknown to the server, and shown at once.
    phone.edit(Change::SetStar {
        episode_id: id(645),
        starred: true,
    });
    assert!(phone.block(BLOCK_SIZE * 10)[5].starred);
    let handed = phone.pager.hand_over_replica(&phone.db, all(), 4).unwrap();
    assert!(handed.is_none(), "an unfinished replica took over");
    assert!(phone.pager.window().is_some());

    phone.pager.want(BLOCK_SIZE * 12);
    phone.sync();
    let (order, handoff) = phone
        .pager
        .hand_over_replica(&phone.db, all(), 4)
        .unwrap()
        .unwrap();
    assert!(handoff.in_place);
    assert_eq!(handoff.wanted, [BLOCK_SIZE * 12]);
    assert_eq!(order.generation, 4);
    assert_eq!(order.ids, (0..EPISODES).map(id).collect::<Vec<_>>());
    let rows = order.rows(&phone.db, BLOCK_SIZE * 10).unwrap().unwrap();
    assert!(rows[5].starred);
    assert!(phone.server.0.lock().unwrap().state.episode_states[&id(645)].starred);
    assert!(phone.pager.window().is_none());
}

#[test]
fn an_edit_still_waiting_to_be_sent_decides_the_order_that_takes_over() {
    let mut phone = Phone::new();
    phone.sync();
    phone.open(&unplayed());
    let before = OrderStamp::read(&phone.db, &unplayed(), true, 0).unwrap();
    phone.edit(Change::MarkPlayed {
        episode_id: id(3),
        source: PlayedSource::User {},
    });
    assert_eq!(phone.db.load_outbox().unwrap().len(), 1);
    // The server still lists it. An order read before the edit would too.
    assert!(phone.block(0)[3].played);
    let after = OrderStamp::read(&phone.db, &unplayed(), true, 0).unwrap();
    assert!(!after.same(&before));
    let other = OrderStamp::read(&phone.db, &all(), true, 0).unwrap();
    assert!(!other.same(&after));

    let (order, handoff) = phone
        .pager
        .hand_over_replica(&phone.db, unplayed(), 4)
        .unwrap()
        .unwrap();
    assert!(!handoff.in_place);
    assert_eq!(order.generation, 5);
    assert_eq!(order.count(), EPISODES - 1);
    assert_eq!(order.ids[3], id(4));
    assert_eq!(
        phone.db.load_outbox().unwrap().len(),
        1,
        "the edit survives"
    );
}

#[test]
fn titles_and_podcasts_read_without_a_desktop_session() {
    let server = Server::default();
    assert_eq!(
        read_titles(&server, &[id(7)]).unwrap()[0].title,
        "Episode 7"
    );
    let (podcasts, next) = read_podcasts(&server, None).unwrap();
    assert_eq!((podcasts[0].title.as_str(), next), ("Podcast", None));
    assert_eq!(PAGE_SIZE % BLOCK_SIZE, 0);
}

#[test]
fn before_the_first_merge_an_edit_changes_only_its_own_fact() {
    let mut phone = Phone::new();
    for i in 0..8 {
        phone.on_server(i, true, true);
    }
    phone.on_server(1, true, false);
    phone.on_server(2, false, true);
    phone.open(&all());
    phone.star(1, true);
    phone.play(2, true);
    // Cleared here, so the local State has nothing to say about these.
    phone.star(3, false);
    phone.play(4, false);
    phone.star(5, false);
    phone.play(5, false);
    // The last of several wins, on each fact by itself.
    phone.star(6, false);
    phone.play(6, false);
    phone.star(6, true);
    phone.star(7, true);
    phone.play(7, true);
    phone.star(7, false);
    let expected = [
        (true, true),
        (true, true),
        (true, true),
        (true, false),
        (false, true),
        (false, false),
        (false, true),
        (true, false),
        (false, false),
    ];
    let shown = |phone: &mut Phone| -> Vec<_> {
        let rows = phone.block(0);
        rows[..9].iter().map(|r| (r.played, r.starred)).collect()
    };
    assert_eq!(shown(&mut phone), expected);

    // The merge comes to the same answer, over rows read before it.
    phone.sync();
    assert_eq!(phone.db.load_outbox().unwrap(), []);
    assert_eq!(shown(&mut phone), expected);
}

#[test]
fn rows_that_arrive_late_show_the_edits_made_meanwhile() {
    let mut phone = Phone::new();
    let far = BLOCK_SIZE * 10;
    phone.on_server(far, true, false);
    phone.on_server(far + 1, true, true);
    phone.open(&all());
    let Want::Server(ask) = phone.pager.want(far) else {
        panic!("the page was already here");
    };
    // Read by the server before the edits, answered after them.
    let late = phone.read(&ask).unwrap();
    phone.star(far, true);
    phone.star(far + 1, false);
    assert!(matches!(
        phone
            .pager
            .range_loaded(ask.request, ask.offset, Ok(late.clone()), 0),
        RangeUpdate::Ready
    ));
    let rows = phone.block(far);
    assert_eq!((rows[0].played, rows[0].starred), (true, true));
    assert_eq!((rows[1].played, rows[1].starred), (true, false));

    // Answered after the merge, when another Device had also changed something.
    phone.on_server(far + 2, true, true);
    phone.sync();
    phone.star(far + 2, false);
    let mut rows = late.rows;
    phone.show(&mut rows, None);
    let at = far - ask.offset;
    let facts = |i: usize| (rows[at + i].played, rows[at + i].starred);
    assert_eq!(facts(0), (true, true));
    assert_eq!(facts(1), (true, false));
    assert_eq!(facts(2), (true, false));
}

#[test]
fn after_the_first_merge_this_device_decides_both_facts() {
    let mut phone = Phone::new();
    phone.on_server(1, true, true);
    phone.sync();
    // Changed elsewhere since. The next pull brings it, not the list.
    phone.on_server(1, false, false);
    phone.on_server(2, true, true);
    phone.open(&all());
    assert_eq!(phone.facts(1), (true, true));
    assert_eq!(phone.facts(2), (false, false));
    phone.star(1, false);
    assert_eq!(phone.facts(1), (true, false));
}

#[test]
fn a_rewind_before_the_first_merge_unmarks_what_was_played_here() {
    let mut phone = Phone::new();
    phone.on_server(1, false, true);
    phone.on_server(2, true, false);
    phone.open(&all());
    for i in [1, 2] {
        phone.edit(Change::AddEntry {
            playlist_id: "default".into(),
            episode_id: id(i),
            placement: Placement::Last,
        });
    }
    let edit_at = |phone: &mut Phone, change, at| {
        SyncClient::<Server>::record_edit(&mut phone.db, "phone", change, at, false).unwrap();
    };
    let report = Change::ReportPosition {
        playlist_id: "default".into(),
        episode_id: id(1),
        position: 10.0,
        listened_at: 100,
        listening: None,
    };
    edit_at(&mut phone, report, 100);
    let finish = Change::MarkPlayed {
        episode_id: id(1),
        source: PlayedSource::Playback {
            playlist_id: "default".into(),
        },
    };
    edit_at(&mut phone, finish, 200);
    assert_eq!(phone.facts(1), (true, true));
    let rewind = Change::Rewind {
        playlist_id: "default".into(),
        to: 150,
    };
    edit_at(&mut phone, rewind, 300);
    assert_eq!(phone.facts(1), (false, true));
    assert_eq!(phone.facts(2), (true, false));
}

#[test]
fn a_playlist_shows_its_own_positions_whoever_decides_the_facts() {
    let mut phone = Phone::new();
    phone.on_server(1, true, false);
    phone.open(&all());
    phone.star(1, true);
    let mut playlist = phone.db.load_state().unwrap().playlists[0].clone();
    playlist.entries = vec![Entry {
        episode_id: id(1),
        position: 42.0,
        position_at: 1,
    }];
    playlist.cursor = Some(id(1));
    let check = |rows: &[EpisodeSummary]| {
        assert_eq!(
            (rows[1].entry_position, rows[1].is_cursor),
            (Some(42.0), true)
        );
        assert_eq!((rows[2].entry_position, rows[2].is_cursor), (None, false));
    };
    let mut rows = phone.block(0);
    phone.show(&mut rows, Some(&playlist));
    check(&rows);
    assert!(rows[1].played && rows[1].starred);

    // Without a server, the State is all there is, cleared facts included.
    let mut rows = phone.block(0);
    show_local_state(&mut rows, &State::default(), Some(&playlist));
    check(&rows);
    assert!(!rows[1].played && !rows[1].starred);
}
