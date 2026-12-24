//! A first sync of a server that changes meanwhile ends with the same Library as one that starts
//! afterwards. Every kind of change comes at every point of the sync, and the sync goes on, is
//! stopped, killed or loses the server right after.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod scripted;

use podlist_core::domain::types::{
    PlayedFilter, PodcastFilter, PodcastFilterMode, ViewFilter, ViewSort,
};
use podlist_core::domain::view_query::ViewQueryInput;
use podlist_core::storage::{EpisodeListQuery, LocalDatabase};
use podlist_core::sync::{ImportStep, SyncClient, SyncError, SyncTransport};
use scripted::{BOTH, Catalogue, End, Home, PAGE, Scripted, Server, Through, When, import};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

const PODCASTS: usize = 9;
const EACH: usize = 230;
/// Pages of the catalogue as it is before the script begins.
const PAGES: usize = (PODCASTS * (EACH + 1)).div_ceil(PAGE);

fn pod(n: usize) -> String {
    format!("pod-{n:02}")
}

/// The Episodes of one Podcast follow each other in the log. Ids and dates are in no order.
fn ep(podcast: usize, n: usize) -> String {
    let i = podcast * 1_000 + n;
    format!("{:05}-{i}", i * 7_919 % 99_991)
}

fn podcast(n: usize) -> Value {
    json!({ "id": pod(n), "feedUrl": format!("https://example.test/{n}"), "websiteUrl": null,
        "title": format!("{} {n}", if n.is_multiple_of(5) { "Railways" } else { "Garden" }),
        "author": null, "description": "About", "artwork": null, "subscribedAt": 1,
        "unsubscribedAt": null, "playedThreshold": null, "playbackSettings": {} })
}

fn episode(podcast: usize, n: usize) -> Value {
    let i = podcast * 1_000 + n;
    json!({ "id": ep(podcast, n), "subscriptionId": pod(podcast), "guid": format!("g-{n}"),
        "title": format!("{} {i}", if n.is_multiple_of(20) { "Tramlines" } else { "Harbours" }),
        "description": if n.is_multiple_of(30) { "Notes on Lighthouses" } else { "A walk" },
        // Some share a date or a length.
        "published": if n.is_multiple_of(6) { i / 40 } else { i * 7_368_787 % 100_003 },
        "duration": (!n.is_multiple_of(9)).then_some(n % 50 * 60),
        "audioUrl": format!("https://example.test/{i}.mp3"), "websiteUrl": null, "artwork": null,
        "chapters": [], "audioUpdatedAt": null })
}

/// Podcasts one after another, as they were added.
fn server() -> Server {
    let mut catalogue = Catalogue::default();
    for p in 0..PODCASTS {
        subscribe(&mut catalogue, p, EACH);
    }
    for p in 0..PODCASTS {
        let e = |n| ep(p, n);
        catalogue.edit(json!({ "_tag": "SetStar", "episodeId": e(3), "starred": true }));
        catalogue.edit(played(&e(4)));
        catalogue.edit(add("default", &e(5)));
    }
    Server(Mutex::new(catalogue))
}

fn played(episode: &str) -> Value {
    json!({ "_tag": "MarkPlayed", "episodeId": episode, "source": { "_tag": "User" } })
}

fn add(playlist: &str, episode: &str) -> Value {
    json!({ "_tag": "AddEntry", "playlistId": playlist, "episodeId": episode, "placement": "last" })
}

fn subscribe(catalogue: &mut Catalogue, p: usize, episodes: usize) {
    catalogue.put_podcast(podcast(p));
    for n in 0..episodes {
        catalogue.put_episode(episode(p, n));
    }
}

/// Podcasts that are sent on the first page, on two in the middle, and at the end.
const SENT_AT: [usize; 3] = [0, PODCASTS / 2, PODCASTS - 1];

fn new_episodes(c: &mut Catalogue) {
    for p in SENT_AT {
        for n in EACH..EACH + 3 {
            c.put_episode(episode(p, n));
        }
    }
}

fn changed_episodes(c: &mut Catalogue) {
    for p in SENT_AT {
        // To the top of every list, to the bottom, and somewhere else.
        c.change(&ep(p, 1), json!({ "published": 200_000 + p }));
        c.change(&ep(p, 7), json!({ "published": -5 }));
        c.change(&ep(p, 8), json!({ "published": 50_000, "duration": 1 }));
        // Now found by other words than before.
        c.change(
            &ep(p, 2),
            json!({ "title": "Weather Balloons", "description": "Rain" }),
        );
        c.change(&ep(p, 20), json!({ "title": "Harbours again" }));
        c.change(
            &ep(p, 30),
            json!({ "description": "Notes on Bridges, Größe" }),
        );
        c.change(
            &ep(p, 10),
            json!({ "audioUrl": "https://example.test/new.mp3", "audioUpdatedAt": 9 }),
        );
    }
    // The same one twice.
    c.change(&ep(0, 1), json!({ "published": 3 }));
}

fn subscribing(c: &mut Catalogue) {
    subscribe(c, 20, 4);
    subscribe(c, 21, PAGE * 2 + 40);
    c.edit(add("default", &ep(21, 700)));
}

fn set_subscribed(c: &mut Catalogue, p: usize, subscribed: bool) {
    let at = (!subscribed).then_some(77);
    c.change(&pod(p), json!({ "unsubscribedAt": at }));
}

fn unsubscribing(c: &mut Catalogue) {
    for p in SENT_AT {
        set_subscribed(c, p, false);
    }
}

fn there_and_back(c: &mut Catalogue) {
    set_subscribed(c, SENT_AT[0], false);
    set_subscribed(c, SENT_AT[0], true);
    set_subscribed(c, SENT_AT[2], false);
    set_subscribed(c, SENT_AT[2], true);
    // Added, removed, and one that is removed and never comes back.
    subscribe(c, 22, 30);
    set_subscribed(c, 22, false);
    set_subscribed(c, SENT_AT[1], false);
    set_subscribed(c, SENT_AT[1], true);
    set_subscribed(c, SENT_AT[1], false);
}

fn state_edits(c: &mut Catalogue) {
    for p in SENT_AT {
        c.edit(json!({ "_tag": "SetStar", "episodeId": ep(p, 40), "starred": true }));
        c.edit(json!({ "_tag": "SetStar", "episodeId": ep(p, 3), "starred": false }));
        c.edit(played(&ep(p, 41)));
        c.edit(json!({ "_tag": "MarkUnplayed", "episodeId": ep(p, 4) }));
        c.edit(add("default", &ep(p, 42)));
        c.edit(json!({ "_tag": "ReportPosition", "playlistId": "default",
            "episodeId": ep(p, 42), "position": 12, "listenedAt": 5 }));
    }
    c.edit(
        json!({ "_tag": "CreatePlaylist", "playlistId": "other", "name": "Other",
        "clearOnPlayed": false }),
    );
    c.edit(add("other", &ep(0, 50)));
    c.edit(
        json!({ "_tag": "SaveView", "view": { "id": "v", "name": "Short", "limit": null,
        "filter": { "maxDuration": 600 }, "sort": "durationAsc" } }),
    );
    // And a Podcast whose Episodes have all kinds of State goes.
    set_subscribed(c, SENT_AT[1], false);
}

/// A publisher changes the GUIDs of its feed. The server never has one twice in a Podcast.
fn guids(c: &mut Catalogue) {
    for p in SENT_AT {
        // The new Episode has the GUID that an older one had, which moves in the log after that.
        c.change(&ep(p, 60), json!({ "guid": "g-60-new" }));
        let mut heir = episode(p, 300);
        heir["guid"] = json!("g-60");
        c.put_episode(heir);
        c.change(&ep(p, 60), json!({ "title": "Harbours at last" }));
        // And two that change places.
        c.change(&ep(p, 61), json!({ "guid": "aside" }));
        c.change(&ep(p, 62), json!({ "guid": "g-61" }));
        c.change(&ep(p, 61), json!({ "guid": "g-62" }));
    }
}

fn everything(c: &mut Catalogue) {
    new_episodes(c);
    changed_episodes(c);
    subscribing(c);
    guids(c);
    state_edits(c);
    there_and_back(c);
}

/// Everything about a Library that someone could see, and that nothing else is in the file.
fn contents(mut db: LocalDatabase) -> Vec<(String, Vec<String>)> {
    db.index_search(&mut |_| true).unwrap();
    let mut all = Vec::new();
    let mut put = |name: String, rows: Vec<String>| all.push((name, rows));
    for sql in [
        "SELECT json_array(id, subscription_id, guid, title, title_folded, description,
            description_folded, published, duration, audio_url, website_url, artwork_url, chapters,
            audio_updated_at) FROM episode ORDER BY id",
        "SELECT json_array(id, feed_url, title, title_folded, author, description, subscribed_at,
            unsubscribed_at, played_threshold, playback_settings) FROM subscription ORDER BY id",
        "SELECT json_array(subscription_id, episodes) FROM episode_totals ORDER BY 1",
        "SELECT json_array(e.id, episode_rowid) FROM episode_search_pending p
            LEFT JOIN episode e ON e.rowid = p.episode_rowid",
        "SELECT json_array(value) FROM sync_meta WHERE key = 'libraryCursor'",
        "SELECT name FROM sqlite_schema WHERE name GLOB 'importing_*'",
        "SELECT name FROM pragma_index_list('episode') WHERE origin = 'c' AND NOT \"unique\"
            ORDER BY name",
        "SELECT count(*) FROM pragma_index_list('episode') WHERE \"unique\"",
        "PRAGMA integrity_check",
    ] {
        let mut rows = db.connection().prepare(sql).unwrap();
        let rows = rows.query_map([], |r| {
            Ok(match r.get_ref(0)? {
                rusqlite::types::ValueRef::Integer(n) => n.to_string(),
                text => text.as_str().unwrap().to_owned(),
            })
        });
        put(sql.into(), rows.unwrap().map(Result::unwrap).collect());
    }
    assert!(db.catalogue_complete().unwrap());
    let podcasts = |mode, ids: &[usize]| ViewFilter {
        podcasts: Some(PodcastFilter {
            mode,
            subscription_ids: ids.iter().map(|n| pod(*n)).collect(),
        }),
        ..ViewFilter::default()
    };
    let text = |text: &str| ViewFilter {
        text: Some(text.into()),
        ..ViewFilter::default()
    };
    let played = |played| ViewFilter {
        played: Some(played),
        ..ViewFilter::default()
    };
    let filters = [
        ViewFilter::default(),
        podcasts(PodcastFilterMode::Include, &[0, 21, 6]),
        podcasts(PodcastFilterMode::Exclude, &[0, 6]),
        played(PlayedFilter::Unplayed),
        played(PlayedFilter::Played),
        played(PlayedFilter::InProgress),
        ViewFilter {
            starred: Some(true),
            ..ViewFilter::default()
        },
        text("tramlines"),
        text("lighthouses"),
        text("weather"),
        text("größe"),
        text("railways harbours"),
    ];
    let sorts = [
        ViewSort::PublishedDesc,
        ViewSort::PublishedAsc,
        ViewSort::DurationAsc,
        ViewSort::DurationDesc,
    ];
    for (at, filter) in filters.into_iter().enumerate() {
        for sort in if at < 2 { &sorts[..] } else { &sorts[..1] } {
            let input = ViewQueryInput {
                filter: filter.clone(),
                sort: *sort,
                limit: None,
            };
            let ids = db.query_view_ids(&input, 0, true).unwrap();
            let count = db.query_view_count(&input, 0, true).unwrap();
            let twice = ids.iter().collect::<BTreeSet<_>>().len();
            assert_eq!((count as usize, twice), (ids.len(), ids.len()));
            put(format!("list {at} {sort:?}"), ids);
        }
    }
    let lists = db.load_state().unwrap().playlists;
    let mut lists: Vec<_> = lists
        .into_iter()
        .map(|playlist| EpisodeListQuery::Playlist {
            playlist_id: playlist.id,
            search: None,
        })
        .collect();
    lists.extend([0, 6, 12, 22].map(|p| EpisodeListQuery::RetainedPodcast {
        subscription_id: pod(p),
    }));
    for list in lists {
        put(format!("{list:?}"), db.list_episode_ids(&list).unwrap());
    }
    let mut counts: Vec<_> = db.count_podcasts().unwrap().into_iter().collect();
    counts.sort_by(|a, b| a.0.cmp(&b.0));
    put(
        "counts".into(),
        counts.iter().map(|c| format!("{c:?}")).collect(),
    );
    let state = serde_json::to_string(&db.load_state().unwrap()).unwrap();
    put("State".into(), vec![state]);
    put(
        "outbox".into(),
        vec![format!("{:?}", db.load_outbox().unwrap())],
    );
    all
}

/// What a Device has that syncs for the first time now, one page after another.
fn afterwards(server: &Server) -> Vec<(String, Vec<String>)> {
    let mut db = LocalDatabase::open_in_memory().unwrap();
    SyncClient::new(server).sync(&mut db, "New").unwrap();
    assert!(catalogue(&db) == truth(server));
    contents(db)
}

/// The Podcasts and Episodes in a Library, in the server's words.
fn catalogue(db: &LocalDatabase) -> [BTreeSet<String>; 2] {
    [
        "SELECT json_array(id, subscription_id, guid, title, description, published, duration,
            audio_url, audio_updated_at) FROM episode",
        "SELECT json_array(id, title, unsubscribed_at) FROM subscription",
    ]
    .map(|sql| {
        let mut rows = db.connection().prepare(sql).unwrap();
        let rows = rows.query_map([], |r| r.get::<_, String>(0)).unwrap();
        let tidy = |row: String| serde_json::from_str::<Value>(&row).unwrap().to_string();
        rows.map(|row| tidy(row.unwrap()).replace(".0,", ","))
            .collect()
    })
}

fn truth(server: &Server) -> [BTreeSet<String>; 2] {
    let server = server.lock();
    let pick = |row: &Value, fields: &[&str]| {
        Value::from_iter(fields.iter().map(|field| row[field].clone())).to_string()
    };
    let episode = [
        "id",
        "subscriptionId",
        "guid",
        "title",
        "description",
        "published",
        "duration",
        "audioUrl",
        "audioUpdatedAt",
    ];
    let podcast = ["id", "title", "unsubscribedAt"];
    [
        server
            .episodes
            .values()
            .map(|row| pick(row, &episode))
            .collect(),
        server
            .podcasts
            .values()
            .map(|row| pick(row, &podcast))
            .collect(),
    ]
}

fn open(path: &Path) -> LocalDatabase {
    LocalDatabase::open(path).unwrap()
}

#[track_caller]
fn same(path: &Path, expected: &[(String, Vec<String>)], when: &str) {
    for ((name, now), (_, then)) in contents(open(path)).iter().zip(expected) {
        if now != then {
            let new = now.iter().filter(|row| !then.contains(row)).take(3);
            let gone = then.iter().filter(|row| !now.contains(row)).take(3);
            let (new, gone): (Vec<_>, Vec<_>) = (new.collect(), gone.collect());
            panic!("{when}: {name}\nonly here: {new:#?}\nmissing: {gone:#?}");
        }
    }
}

const POINTS: [When; 6] = [
    When::Before(0),
    When::After(0),
    When::After(PAGES / 2 * PAGE),
    When::Before((PAGES - 1) * PAGE),
    When::After((PAGES - 1) * PAGE),
    When::Building,
];
const ENDS: [End; 4] = [End::GoesOn, End::Stopped, End::Killed, End::Lost];

/// A change on the server, or on the Device whose Library is at this path.
type Event = fn(&Server, &Path);

/// One change, at one point of a sync that then ends like this. It is synced again after that, as a
/// Device does that hears of a change.
fn survives(change: Event, when: When, end: End, through: Through) {
    let what = format!("{when:?}, {end:?}, {through:?}");
    let (home, server) = (Home::new(), server());
    let db = Mutex::new(open(&home.library()));
    let script = Scripted::new(&server, &home.library());
    let script = script.at(when, end, change);
    let first = import(&db, &script, through);
    // Making the indexes needs no server.
    let goes_on = end == End::GoesOn || (end == End::Lost && when == When::Building);
    match (goes_on, first) {
        (true, first) => _ = first.unwrap_or_else(|e| panic!("{what}: {e}")),
        // The indexes were done by then.
        (false, Ok(_)) if when == When::Building => {}
        (false, Err(SyncError::InvalidResponse(_) | SyncError::Network(_))) => {}
        (false, first) => panic!("{what}: {first:?}"),
    }
    drop(db);
    let path = script.finish();
    // A change that comes before the last page is made belongs to this sync.
    let last = (PAGES - 1) * PAGE;
    let arrived = matches!(when, When::Before(at) | When::After(at) if at < last)
        || when == When::Before(last);
    if goes_on && arrived {
        assert!(
            catalogue(&open(&path)) == truth(&server),
            "{what}: not in this sync"
        );
    }
    let db = Mutex::new(open(&path));
    import(&db, &server, through).unwrap_or_else(|e| panic!("{what}, again: {e}"));
    drop(db);
    same(&path, &afterwards(&server), &what);
}

/// Every change comes at every point on both paths, with one of the three interruptions as well as
/// without. Together the cases below have each interruption at each point.
fn survives_everywhere(case: usize) {
    let change = CASES[case];
    for (path, through) in BOTH.into_iter().enumerate() {
        for (at, when) in POINTS.into_iter().enumerate() {
            survives(change, when, End::GoesOn, through);
            survives(change, when, ENDS[1 + (case + path + at) % 3], through);
        }
    }
}

/// Takes minutes, so it isn't run by default.
#[test]
#[ignore = "slow"]
fn every_change_with_every_interruption() {
    let all = |change| {
        for through in BOTH {
            for when in POINTS {
                for end in ENDS {
                    survives(change, when, end, through);
                }
            }
        }
    };
    std::thread::scope(|scope| {
        for some in CASES.chunks(3) {
            scope.spawn(move || some.iter().copied().for_each(all));
        }
    });
}

const CASES: [Event; 9] = [
    |server, _| new_episodes(&mut server.lock()),
    |server, _| changed_episodes(&mut server.lock()),
    |server, _| subscribing(&mut server.lock()),
    |server, _| unsubscribing(&mut server.lock()),
    |server, _| there_and_back(&mut server.lock()),
    |server, _| state_edits(&mut server.lock()),
    |server, _| guids(&mut server.lock()),
    |server, _| everything(&mut server.lock()),
    edits_here,
];

#[test]
fn new_episodes_arrive() {
    survives_everywhere(0);
}

#[test]
fn changed_episodes_replace_what_was_sent() {
    survives_everywhere(1);
}

#[test]
fn new_podcasts_arrive() {
    survives_everywhere(2);
}

#[test]
fn an_unsubscribed_podcast_leaves_and_keeps_what_it_retains() {
    survives_everywhere(3);
}

#[test]
fn the_last_of_several_subscribes_and_unsubscribes_counts() {
    survives_everywhere(4);
}

#[test]
fn edits_from_another_device_arrive() {
    survives_everywhere(5);
}

#[test]
fn episodes_can_take_over_each_others_guids() {
    survives_everywhere(6);
}

#[test]
fn all_of_it_at_once() {
    survives_everywhere(7);
}

/// An edit on the Device that is syncing, through another connection as the desktop makes it.
fn edit_here(path: &Path, change: Value) {
    let mut db = open(path);
    let change = serde_json::from_value(change).unwrap();
    SyncClient::<&Server>::record_edit(&mut db, "this", change, 1_900_000_000_000, false).unwrap();
}

fn edits_here(server: &Server, path: &Path) {
    let star = |p, n| json!({ "_tag": "SetStar", "episodeId": ep(p, n), "starred": true });
    unsubscribing(&mut server.lock());
    for p in SENT_AT {
        edit_here(path, star(p, 44));
        edit_here(path, played(&ep(p, 45)));
        edit_here(path, add("default", &ep(p, 46)));
    }
    subscribing(&mut server.lock());
    edit_here(path, star(21, 900));
}

#[test]
fn edits_made_here_go_out_while_podcasts_come_and_go() {
    survives_everywhere(8);
}

/// Subscribing on this Device asks the server, and then syncs. Nothing here stops that from
/// running beside the import, whatever the clients do.
#[test]
fn a_second_sync_can_run_beside_the_import() {
    for beside in BOTH {
        let event = move |server: &Server, path: &Path| {
            subscribing(&mut server.lock());
            set_subscribed(&mut server.lock(), SENT_AT[1], false);
            guids(&mut server.lock());
            let db = open(path);
            match beside {
                Through::Own => _ = import(&Mutex::new(db), server, beside).unwrap(),
                // Without anything for a first import, as after it.
                Through::Shared => SyncClient::new(server)
                    .sync_with_db_mutex(&Mutex::new(db), "Phone")
                    .unwrap(),
            }
            new_episodes(&mut server.lock());
        };
        for through in BOTH {
            for when in POINTS {
                let what = format!("{beside:?} beside {through:?}, {when:?}");
                let (home, server) = (Home::new(), server());
                let db = Mutex::new(open(&home.library()));
                let script = Scripted::new(&server, &home.library());
                let script = script.at(when, End::GoesOn, event);
                import(&db, &script, through).unwrap_or_else(|e| panic!("{what}: {e}"));
                import(&db, &server, through).unwrap_or_else(|e| panic!("{what}, again: {e}"));
                drop(db);
                same(&script.finish(), &afterwards(&server), &what);
            }
        }
    }
}

/// The page that starts at `since` is asked for in time, but only made after the next one was, and
/// after `meanwhile`.
struct Overtaken<'a, F> {
    server: &'a Server,
    since: usize,
    next_is_made: (Mutex<bool>, Condvar),
    meanwhile: F,
}

impl<F: Fn(&mut Catalogue) + Send + Sync> SyncTransport for &Overtaken<'_, F> {
    fn request(&self, method: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
        let (made, changed) = &self.next_is_made;
        let page = |since| path == format!("/api/library/changes?since={since}");
        if page(self.since) {
            let made = made.lock().unwrap();
            let long = Duration::from_secs(10);
            let (made, _) = changed
                .wait_timeout_while(made, long, |made| !*made)
                .unwrap();
            assert!(*made, "the next page was never read ahead");
            (self.meanwhile)(&mut self.server.lock());
        }
        let answer = self.server.request(method, path, body);
        if page(self.since + PAGE) {
            *made.lock().unwrap() = true;
            changed.notify_all();
        }
        answer
    }
}

#[track_caller]
fn one_sync_is_enough(server: &Server, meanwhile: impl Fn(&mut Catalogue) + Send + Sync) {
    for through in BOTH {
        let (home, server) = (Home::new(), Server(Mutex::new(server.lock().clone())));
        let db = Mutex::new(open(&home.library()));
        // The first two that are asked for at once.
        let overtaken = Overtaken {
            server: &server,
            since: 2 * PAGE,
            next_is_made: Default::default(),
            meanwhile: &meanwhile,
        };
        import(&db, &overtaken, through).unwrap_or_else(|e| panic!("{through:?}: {e}"));
        drop(db);
        let (now, truth) = (catalogue(&open(&home.library())), truth(&server));
        for (now, truth) in now.iter().zip(&truth) {
            let missing: Vec<_> = truth.difference(now).collect();
            assert!(now == truth, "{through:?} misses {missing:?}");
        }
    }
}

#[test]
fn an_episode_that_leaves_a_page_after_the_next_was_made_is_not_missed() {
    // Four pages. An Episode leaves the third one for the end of the log, after the fourth was made.
    let mut small = Catalogue::default();
    subscribe(&mut small, 0, 3 * PAGE + 50);
    let moves = |c: &mut Catalogue| c.change(&ep(0, 2 * PAGE + 9), json!({ "title": "Moved" }));
    one_sync_is_enough(&Server(Mutex::new(small)), moves);
}

#[test]
fn a_page_that_fills_up_after_the_next_one_was_made_empty_leaves_no_guid_twice() {
    // The third page isn't full, so the one after it is empty. Then an Episode passes on its GUID,
    // so many are added that the third page gets full, and the Episode changes again.
    let mut small = Catalogue::default();
    subscribe(&mut small, 0, 2 * PAGE + 99);
    let grows = |c: &mut Catalogue| {
        c.change(&ep(0, 7), json!({ "guid": "handed over" }));
        while c.last() < 3 * PAGE as i64 {
            c.put_episode(episode(0, 5_000 + c.last() as usize));
        }
        let mut heir = episode(0, 9_000);
        heir["guid"] = json!("g-7");
        c.put_episode(heir);
        c.change(&ep(0, 7), json!({ "title": "After its heir" }));
    };
    one_sync_is_enough(&Server(Mutex::new(small)), grows);
}

#[test]
fn a_page_that_was_made_empty_does_not_end_a_sync_once_the_log_has_reached_it() {
    // As above, but the third page fills up without a gap, so the next one starts where it was guessed.
    let mut small = Catalogue::default();
    subscribe(&mut small, 0, 2 * PAGE + 99);
    let grows = |c: &mut Catalogue| {
        while c.last() < 3 * PAGE as i64 + 50 {
            c.put_episode(episode(0, 5_000 + c.last() as usize));
        }
    };
    one_sync_is_enough(&Server(Mutex::new(small)), grows);
}

/// Changes something before every answer.
struct Restless<'a>(&'a Server, Mutex<usize>);

impl SyncTransport for &Restless<'_> {
    fn request(&self, method: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
        if path.starts_with("/api/library/") {
            let mut round = self.1.lock().unwrap();
            let mut c = self.0.lock();
            let p = *round % PODCASTS;
            c.put_episode(episode(p, 400 + *round));
            for n in 0..60 {
                c.change(
                    &ep(p, n * 3),
                    json!({ "published": 60_000 + *round * 100 + n }),
                );
            }
            set_subscribed(&mut c, p, round.is_multiple_of(2));
            c.edit(json!({ "_tag": "SetStar", "episodeId": ep(p, 80), "starred": true }));
            *round += 1;
        }
        self.0.request(method, path, body)
    }
}

#[test]
fn a_sync_ends_though_something_always_changes() {
    for through in BOTH {
        let (home, server) = (Home::new(), server());
        let db = Mutex::new(open(&home.library()));
        let restless = Restless(&server, Mutex::default());
        import(&db, &restless, through).unwrap();
        let asked = server.lock().asked.len();
        assert!(asked < PAGES * 2, "{asked} pages");
        import(&db, &server, through).unwrap();
        drop(db);
        same(&home.library(), &afterwards(&server), "restless");
    }
}

/// Lists as they are defined, without an index or anything that stands in for one.
fn check_lists(path: &Path) -> usize {
    const SHOWN: &str = "FROM episode e JOIN subscription s ON s.id = e.subscription_id
        LEFT JOIN episode_state st ON st.episode_id = e.id
        WHERE (s.unsubscribed_at IS NULL OR st.starred = 1
            OR EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = e.id))";
    let db = open(path);
    let conn = db.connection();
    // One moment for all of it.
    conn.execute_batch("BEGIN").unwrap();
    let ids = |sql: String| -> Vec<String> {
        let mut rows = conn.prepare(&sql).unwrap();
        let rows = rows.query_map([], |r| r.get(0)).unwrap();
        rows.collect::<rusqlite::Result<_>>().unwrap()
    };
    let list = |filter: Value, sort| {
        let input = ViewQueryInput {
            filter: serde_json::from_value(filter).unwrap(),
            sort,
            limit: None,
        };
        let ids = db.query_view_ids(&input, 0, true).unwrap();
        let count = db.query_view_count(&input, 0, true).unwrap();
        assert_eq!(count as usize, ids.len());
        ids
    };
    let (all, newest) = (json!({}), "ORDER BY +e.published DESC, +e.id");
    let shown = list(all.clone(), ViewSort::PublishedDesc);
    assert!(shown == ids(format!("SELECT e.id {SHOWN} {newest}")));
    let oldest = list(all, ViewSort::PublishedAsc);
    assert!(oldest == ids(format!("SELECT e.id {SHOWN} ORDER BY +e.published, +e.id")));
    let unplayed = list(json!({ "played": "unplayed" }), ViewSort::PublishedDesc);
    let is_unplayed = "AND st.played_at IS NULL";
    assert!(unplayed == ids(format!("SELECT e.id {SHOWN} {is_unplayed} {newest}")));
    let found = list(json!({ "text": "tramlines" }), ViewSort::PublishedDesc);
    let is_found = "AND e.title LIKE 'Tramlines%'";
    assert!(found == ids(format!("SELECT e.id {SHOWN} {is_found} {newest}")));
    let retained = EpisodeListQuery::RetainedPodcast {
        subscription_id: pod(0),
    };
    let of_podcast = format!(
        "SELECT id FROM episode e WHERE subscription_id = '{}' {newest}",
        pod(0)
    );
    assert!(db.list_episode_ids(&retained).unwrap() == ids(of_podcast));
    let mut counts: Vec<_> = db.count_podcasts().unwrap().into_iter().collect();
    counts.retain(|(_, count)| count.episodes > 0);
    counts.sort_by(|a, b| a.0.cmp(&b.0));
    let counts: Vec<_> = counts
        .iter()
        .map(|(id, c)| format!("{id} {} {}", c.episodes, c.unplayed))
        .collect();
    assert_eq!(
        counts,
        ids(
            "SELECT e.subscription_id || ' ' || count(*) || ' ' || sum(st.played_at IS NULL)
        FROM episode e LEFT JOIN episode_state st ON st.episode_id = e.id
        GROUP BY e.subscription_id ORDER BY 1"
                .into()
        )
    );
    conn.execute_batch("COMMIT").unwrap();
    shown.len()
}

#[test]
fn lists_on_this_device_are_right_after_every_page() {
    for through in BOTH {
        let (home, server) = (Home::new(), server());
        let restless = Restless(&server, Mutex::default());
        let mut sizes = Vec::new();
        let db = open(&home.library());
        let look = |sizes: &mut Vec<usize>| sizes.push(check_lists(&home.library()));
        match through {
            Through::Own => {
                let (mut db, looked) = (db, &mut sizes);
                let mut client = SyncClient::new(&restless);
                client
                    .import(&mut db, "Mac", &mut |_| look(looked))
                    .unwrap();
            }
            Through::Shared => {
                let mut client = SyncClient::new(&restless);
                let mut look = |_, _| look(&mut sizes);
                client
                    .import_with_db_mutex(&Mutex::new(db), "Phone", &mut look)
                    .unwrap();
            }
        }
        sizes.push(check_lists(&home.library()));
        assert!(
            sizes.len() >= 3 && sizes.last() > sizes.first(),
            "{sizes:?}"
        );
    }
}

/// Another Device stars an Episode while this one is importing. Someone looks at a phone for
/// minutes then, and shouldn't have to wait for the end.
#[test]
fn state_from_elsewhere_shows_before_a_long_import_ends() {
    let (home, server) = (Home::new(), server());
    let db = Mutex::new(open(&home.library()));
    let starred = ep(0, 100);
    let change = json!({ "_tag": "SetStar", "episodeId": starred, "starred": true });
    let script =
        Scripted::new(&server, &home.library()).at(When::After(PAGE), End::GoesOn, |server, _| {
            server.lock().edit(change);
            // The connection is slow.
            std::thread::sleep(Duration::from_secs(4));
        });
    let mut shown = false;
    SyncClient::new(&script)
        .import_with_db_mutex(&db, "Phone", &mut |step, _| {
            let db = db.lock().unwrap();
            let states = db
                .episode_states_of([starred.as_str()].into_iter())
                .unwrap();
            shown |= step == ImportStep::State
                && !states.is_empty()
                && !db.catalogue_complete().unwrap();
        })
        .unwrap();
    script.finish();
    assert!(shown, "only after the import");
}
