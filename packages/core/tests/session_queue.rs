//! Up next, Playlist target, Listening Timeline and Rewind through the session protocol,
//! against a seeded temporary standalone Library.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::types::{
    Entry, Episode, EpisodeState, HistoryItem, PlaybackSettings, Played, PlayedSource, Playlist,
    State, Subscription, TimelinePoint,
};
use podlist_core::session::{
    Command, Event, Library, QueueSnapshot, RestoredEntries, RustSession, SessionBackend,
    SessionConfig,
};
use podlist_core::storage::LocalDatabase;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const HOUR: i64 = 3_600_000;

fn wait_for(rx: &async_channel::Receiver<Event>, mut pred: impl FnMut(&Event) -> bool) -> Event {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(evt) = rx.try_recv()
            && pred(&evt)
        {
            return evt;
        }
        assert!(Instant::now() < deadline, "timed out waiting for event");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn queue(
    rx: &async_channel::Receiver<Event>,
    role: &str,
    mut pred: impl FnMut(&QueueSnapshot) -> bool,
) -> QueueSnapshot {
    match wait_for(
        rx,
        |e| matches!(e, Event::Queue(q) if q.role == role && pred(q)),
    ) {
        Event::Queue(q) => q,
        _ => unreachable!(),
    }
}

fn id(i: usize) -> String {
    format!("ep-{i:03}")
}

fn seed(dir: &std::path::Path, now: i64) {
    let base = dir.join("standalone");
    std::fs::create_dir_all(&base).unwrap();
    let mut db = LocalDatabase::open(base.join("library.sqlite")).unwrap();
    db.upsert_subscriptions(&[Subscription {
        id: "pod-1".into(),
        feed_url: "https://example.test/feed".into(),
        website_url: None,
        title: "Test Podcast".into(),
        author: None,
        description: None,
        artwork: None,
        subscribed_at: 0,
        unsubscribed_at: None,
        played_threshold: None,
        playback_settings: Default::default(),
    }])
    .unwrap();
    let episodes: Vec<Episode> = (0..130)
        .map(|i| Episode {
            id: id(i),
            subscription_id: "pod-1".into(),
            guid: format!("guid-{i}"),
            title: format!("Episode {i}"),
            description: String::new(),
            published: 1_000_000 - i as i64,
            duration: Some(1800.0),
            audio_url: format!("https://example.test/{i}.mp3"),
            website_url: None,
            artwork: None,
            chapters: Vec::new(),
            audio_updated_at: None,
        })
        .collect();
    db.upsert_episodes(&episodes).unwrap();

    let mut state = State::initial(PlaybackSettings::default());
    state.playlists.push(Playlist {
        id: "q".into(),
        name: "Commute".into(),
        is_default: false,
        clear_on_played: true,
        entries: (0..100)
            .map(|i| Entry {
                episode_id: id(i),
                position: if i == 0 { 30.0 } else { 0.0 },
                position_at: now - HOUR,
            })
            .collect(),
        cursor: Some(id(0)),
        history: vec![HistoryItem {
            episode_id: id(120),
            finished_at: now - 2 * HOUR,
            followed_by: Some(Some(id(0))),
        }],
        timeline: vec![
            TimelinePoint {
                at: now - 3 * HOUR,
                episode_id: id(120),
                position: 100.0,
            },
            TimelinePoint {
                at: now - HOUR,
                episode_id: id(0),
                position: 30.0,
            },
        ],
        edits: None,
    });
    state.episode_states.insert(
        id(120),
        EpisodeState {
            episode_id: id(120),
            played: Some(Played {
                at: now - 2 * HOUR,
                source: PlayedSource::Playback {
                    playlist_id: "q".into(),
                },
            }),
            starred: false,
        },
    );
    db.save_state(&state).unwrap();
}

#[test]
fn up_next_target_reorder_timeline_and_rewind() {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    let dir = std::env::temp_dir().join(format!("podlist-queue-test-{}", uuid::Uuid::new_v4()));
    seed(&dir, now);
    let opened = RustSession::open_with_config(SessionConfig {
        data_dir: Some(dir.clone()),
        muted: true,
        mcp_enabled: Some(false),
        cli_enabled: None,
        use_memory_secrets: true,
    });
    let (s, rx) = (&opened.backend, &opened.events);
    let send = |a: &str, i: &str, v: &str, n: f64| s.send(Command::new(a, i, v, n));

    send("start", "", "", 0.0);
    send("standalone", "", "", 0.0);

    // Up next follows the Active (Default) Playlist until a target is chosen.
    let initial = queue(rx, "target", |_| true);
    assert!(!initial.chosen);
    assert!(initial.active);
    assert_eq!(initial.upcoming, 0);
    assert!(
        initial
            .playlists
            .iter()
            .any(|p| p.id == "q" && p.count == 100)
    );
    queue(rx, "playing", |q| q.playlist_id == initial.playlist_id);

    // Choosing a target sends its Cursor Entry and only the first block of upcoming rows.
    send("target", "q", "", 0.0);
    let q = queue(rx, "target", |q| q.playlist_id == "q");
    assert!(q.chosen && !q.active);
    assert_eq!(q.current.as_ref().unwrap().id, id(0));
    assert_eq!(q.current.as_ref().unwrap().position, 30.0);
    assert_eq!(q.upcoming, 99);
    assert_eq!(q.rows.len(), q.block);
    assert_eq!(q.rows[0].id, id(1));
    assert!(
        q.rows
            .iter()
            .all(|r| r.available && r.title.starts_with("Episode "))
    );

    // Later blocks come on request, and a stale generation is ignored.
    send(
        "queueRange",
        &q.generation.to_string(),
        "target",
        q.block as f64,
    );
    match wait_for(rx, |e| matches!(e, Event::QueueRows { .. })) {
        Event::QueueRows {
            role, offset, rows, ..
        } => {
            assert_eq!(role, "target");
            assert_eq!(offset, q.block);
            assert_eq!(rows.len(), 99 - q.block);
            assert_eq!(rows[0].id, id(q.block + 1));
        }
        _ => unreachable!(),
    }

    // Play Next and Play Last with no Playlist named go to the chosen target.
    send("add", &id(110), "", 0.0);
    queue(rx, "target", |q| q.playlist_id == "q" && q.upcoming == 100);

    // Stepping never goes above the Entry at the Cursor.
    send("queueStep", &id(1), "q", -1.0);
    send("queueStep", &id(2), "q", -1.0);
    let stepped = queue(rx, "target", |q| {
        q.rows.first().is_some_and(|r| r.id == id(2))
    });
    assert_eq!(stepped.current.as_ref().unwrap().id, id(0));
    assert_eq!(stepped.rows[1].id, id(1));

    // Dropping with no anchor puts it first in Up next; Undo takes it back.
    send(
        "queueMove",
        &id(50),
        r#"{"playlist":"q","after":null}"#,
        0.0,
    );
    queue(rx, "target", |q| {
        q.rows.first().is_some_and(|r| r.id == id(50))
    });
    send("undo", "", "", 0.0);
    queue(rx, "target", |q| {
        q.rows.first().is_some_and(|r| r.id == id(2))
    });

    // The Timeline of the open Playlist, newest first under day headings.
    send("browse", "playlist", "q", 0.0);
    let timeline = match wait_for(
        rx,
        |e| matches!(e, Event::Timeline(t) if t.playlist_id == "q"),
    ) {
        Event::Timeline(t) => t,
        _ => unreachable!(),
    };
    assert_eq!(timeline.rows[0].kind, "day");
    let kinds: Vec<_> = timeline
        .rows
        .iter()
        .filter(|r| r.kind != "day")
        .map(|r| (r.kind.as_str(), r.episode_id.clone()))
        .collect();
    // This session's own edits come first (newest), then playback, newest first.
    assert_eq!(kinds.first(), Some(&("moved", id(50))));
    assert!(kinds.contains(&("moved", id(2))));
    assert!(kinds.contains(&("added", id(110))));
    let playback: Vec<_> = kinds
        .iter()
        .filter(|(k, _)| matches!(*k, "listened" | "finished"))
        .cloned()
        .collect();
    assert_eq!(
        playback,
        vec![
            ("listened", id(0)),
            ("finished", id(120)),
            ("listened", id(120)),
        ]
    );
    let moment = timeline
        .rows
        .iter()
        .find(|r| r.kind == "listened" && r.episode_id == id(120))
        .unwrap();
    assert_eq!(moment.title, "Episode 120");
    assert_eq!(moment.label.len(), 5);

    // Preview, then Rewind as one undoable step.
    let to = moment.at + 60_000;
    send("previewRewind", "q", "", to as f64);
    match wait_for(rx, |e| matches!(e, Event::RewindPreview(_))) {
        Event::RewindPreview(p) => {
            assert!(p.changes);
            assert_eq!(p.name, "Commute");
            assert_eq!(p.cursor_title, "Episode 120");
            assert_eq!(p.position, 100.0);
            assert_eq!(p.unplayed, vec!["Episode 120".to_string()]);
            assert_eq!(p.restored, vec!["Episode 120".to_string()]);
        }
        _ => unreachable!(),
    }
    send("previewRewind", "q", "", (now - 10 * HOUR) as f64);
    wait_for(rx, |e| matches!(e, Event::RewindPreview(p) if !p.changes));

    send("rewind", "q", "", to as f64);
    let rewound = queue(rx, "target", |q| {
        q.current.as_ref().is_some_and(|c| c.id == id(120))
    });
    assert_eq!(rewound.current.as_ref().unwrap().position, 100.0);
    assert!(!rewound.current.as_ref().unwrap().played);
    assert_eq!(rewound.rows[0].id, id(0));
    wait_for(
        rx,
        |e| matches!(e, Event::Timeline(t) if t.playlist_id == "q"),
    );

    send("undo", "", "", 0.0);
    let undone = queue(rx, "target", |q| {
        q.current.as_ref().is_some_and(|c| c.id == id(0))
    });
    assert_eq!(undone.current.as_ref().unwrap().position, 30.0);
    assert!(!undone.rows.iter().any(|r| r.id == id(120)));

    // Back to following the Active Playlist.
    send("target", "", "", 0.0);
    queue(rx, "target", |q| !q.chosen && q.playlist_id != "q");

    send("quit", "", "", 0.0);
    opened
        .closed
        .recv_blocking()
        .expect("session closes cleanly");
    let _ = std::fs::remove_dir_all(&dir);
}

fn library(rx: &async_channel::Receiver<Event>, mut pred: impl FnMut(&Library) -> bool) -> Library {
    match wait_for(rx, |e| matches!(e, Event::Library(l) if pred(l))) {
        Event::Library(l) => l,
        _ => unreachable!(),
    }
}

fn restored(rx: &async_channel::Receiver<Event>) -> Vec<RestoredEntries> {
    match wait_for(rx, |e| matches!(e, Event::Restored { .. })) {
        Event::Restored { entries } => entries,
        _ => unreachable!(),
    }
}

#[test]
fn inspect_beside_the_list_and_show_restored_entries() {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    let dir = std::env::temp_dir().join(format!("podlist-reveal-test-{}", uuid::Uuid::new_v4()));
    seed(&dir, now);
    let opened = RustSession::open_with_config(SessionConfig {
        data_dir: Some(dir.clone()),
        muted: true,
        mcp_enabled: Some(false),
        cli_enabled: None,
        use_memory_secrets: true,
    });
    let (s, rx) = (&opened.backend, &opened.events);
    let send = |a: &str, i: &str, v: &str, n: f64| s.send(Command::new(a, i, v, n));

    // No Library yet: nothing is editable.
    send("start", "", "", 0.0);
    let welcome = library(rx, |_| true);
    assert!(!welcome.editable);
    send("standalone", "", "", 0.0);
    let all = library(rx, |l| l.scope == "all" && l.total > 0);
    assert!(all.editable, "a local-first Library accepts edits");

    // Opening an Entry of the target Playlist beside All Episodes leaves the list alone.
    send("target", "q", "", 0.0);
    queue(rx, "target", |q| q.playlist_id == "q");
    send("inspect", &id(0), "q", 0.0);
    match wait_for(rx, |e| matches!(e, Event::Inspected(_))) {
        Event::Inspected(e) => {
            assert_eq!(e.id, id(0));
            assert_eq!(e.title, "Episode 0");
            assert_eq!(e.podcast, "Test Podcast");
            assert_eq!(
                e.position, 30.0,
                "Position in the Playlist it was opened from"
            );
            assert!(e.cursor);
            assert!(!e.starred);
        }
        _ => unreachable!(),
    }
    wait_for(
        rx,
        |e| matches!(e, Event::Notes { id: n, .. } if *n == id(0)),
    );

    // Starring it resends it; the browsed list keeps its scope and selection.
    send("star", &id(0), "", 1.0);
    let after_star = library(rx, |l| l.scope == "all");
    assert_eq!(after_star.selection, all.selection);
    match wait_for(rx, |e| matches!(e, Event::Inspected(_))) {
        Event::Inspected(e) => assert!(e.starred && e.id == id(0)),
        _ => unreachable!(),
    }
    // An unknown Episode is said to be unavailable; an empty id closes it.
    send("inspect", "missing", "", 0.0);
    wait_for(
        rx,
        |e| matches!(e, Event::Inspected(x) if x.id == "missing" && x.title == "Episode unavailable"),
    );
    send("inspect", "", "", 0.0);

    // A Rewind that brings Entries back offers them.
    send("browse", "playlist", "q", 0.0);
    let timeline = match wait_for(
        rx,
        |e| matches!(e, Event::Timeline(t) if t.playlist_id == "q"),
    ) {
        Event::Timeline(t) => t,
        _ => unreachable!(),
    };
    let moment = timeline
        .rows
        .iter()
        .find(|r| r.kind == "listened" && r.episode_id == id(120))
        .unwrap();
    send("rewind", "q", "", (moment.at + 60_000) as f64);
    let offer = restored(rx);
    assert_eq!(
        offer,
        vec![RestoredEntries {
            playlist_id: "q".into(),
            name: "Commute".into(),
            episode_ids: vec![id(120)],
        }]
    );

    // Show Restored Entries browses to the Playlist with that Entry selected.
    send("browse", "all", "", 0.0);
    library(rx, |l| l.scope == "all");
    send("reveal", "q", &format!("gone\n{}", id(120)), 0.0);
    let shown = library(rx, |l| l.scope == "playlist" && l.key == "q");
    let row = &shown.rows[shown.selection - shown.offset];
    assert_eq!(row.id, id(120));
    // Back goes to where it was revealed from.
    send("back", "", "", 0.0);
    library(rx, |l| l.scope == "all");

    // Undoing the Rewind takes the Entry out again: nothing to offer, and reveal says so.
    send("undo", "", "", 0.0);
    queue(rx, "target", |q| {
        q.current.as_ref().is_some_and(|c| c.id == id(0))
    });
    send("reveal", "q", &id(120), 0.0);
    wait_for(
        rx,
        |e| matches!(e, Event::Notice { message } if message == "Those Entries are no longer in Commute"),
    );

    // Undoing a removal brings the Entry back and offers it too.
    send("remove", &id(5), "q", 0.0);
    queue(rx, "target", |q| q.upcoming == 98);
    send("undo", "", "", 0.0);
    let offer = restored(rx);
    assert_eq!(offer.len(), 1);
    assert_eq!(offer[0].episode_ids, vec![id(5)]);

    send("quit", "", "", 0.0);
    opened
        .closed
        .recv_blocking()
        .expect("session closes cleanly");
    let _ = std::fs::remove_dir_all(&dir);
}
