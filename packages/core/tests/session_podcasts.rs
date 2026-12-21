//! Podcast settings and the Library page through the session protocol: unplayed counts,
//! per-Podcast overrides, Unsubscribe with Undo and Redo, and bulk Download Rules as one
//! undoable step, against a seeded temporary standalone Library.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::types::{
    Episode, EpisodeState, PlaybackSettings, Played, PlayedSource, State, Subscription,
};
use podlist_core::session::{
    Command, Event, Library, PanelState, RustSession, SessionBackend, SessionConfig, ToolsSnapshot,
};
use podlist_core::storage::LocalDatabase;
use std::time::{Duration, Instant};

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

fn tools(
    rx: &async_channel::Receiver<Event>,
    mut pred: impl FnMut(&ToolsSnapshot) -> bool,
) -> ToolsSnapshot {
    match wait_for(
        rx,
        |e| matches!(e, Event::Panel(PanelState::Tools(t)) if pred(t)),
    ) {
        Event::Panel(PanelState::Tools(t)) => t,
        _ => unreachable!(),
    }
}

fn library(rx: &async_channel::Receiver<Event>, mut pred: impl FnMut(&Library) -> bool) -> Library {
    match wait_for(rx, |e| matches!(e, Event::Library(l) if pred(l))) {
        Event::Library(l) => l,
        _ => unreachable!(),
    }
}

fn podcast_count(lib: &Library, id: &str) -> Option<usize> {
    lib.items
        .iter()
        .find(|i| i.scope == "podcast" && i.key == id)
        .map(|i| i.count)
}

fn subscription(id: &str, title: &str) -> Subscription {
    Subscription {
        id: id.into(),
        feed_url: format!("https://example.test/{id}.xml"),
        website_url: None,
        title: title.into(),
        author: Some("Someone".into()),
        description: None,
        artwork: None,
        subscribed_at: 0,
        unsubscribed_at: None,
        played_threshold: None,
        playback_settings: Default::default(),
    }
}

fn seed(dir: &std::path::Path) {
    let base = dir.join("standalone");
    std::fs::create_dir_all(&base).unwrap();
    let mut db = LocalDatabase::open(base.join("library.sqlite")).unwrap();
    db.upsert_subscriptions(&[
        subscription("pod-a", "Alpha"),
        subscription("pod-b", "Beta"),
    ])
    .unwrap();
    let episodes: Vec<Episode> = (0..5)
        .map(|i| Episode {
            id: format!("ep-{i}"),
            subscription_id: if i < 3 { "pod-a" } else { "pod-b" }.into(),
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
    state.episode_states.insert(
        "ep-0".into(),
        EpisodeState {
            episode_id: "ep-0".into(),
            played: Some(Played {
                at: 1,
                source: PlayedSource::User {},
            }),
            starred: false,
        },
    );
    db.save_state(&state).unwrap();
}

#[test]
fn podcast_settings_unsubscribe_undo_and_bulk_rules() {
    let dir = std::env::temp_dir().join(format!("podlist-podcasts-test-{}", uuid::Uuid::new_v4()));
    seed(&dir);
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

    // The sidebar counts each Podcast's unplayed Episodes.
    let lib = library(rx, |l| podcast_count(l, "pod-a").is_some());
    assert_eq!(podcast_count(&lib, "pod-a"), Some(2));
    assert_eq!(podcast_count(&lib, "pod-b"), Some(2));

    send("markPodcastPlayed", "pod-a", "", 0.);
    let marked = library(rx, |l| podcast_count(l, "pod-a") == Some(0));
    assert_eq!(podcast_count(&marked, "pod-b"), Some(2));
    assert!(marked.undo_title.unwrap().contains("Mark all Played"));
    send("undo", "", "", 0.);
    library(rx, |l| podcast_count(l, "pod-a") == Some(2));
    send("redo", "", "", 0.);
    library(rx, |l| podcast_count(l, "pod-a") == Some(0));
    send("undo", "", "", 0.);
    library(rx, |l| podcast_count(l, "pod-a") == Some(2));

    // Marking an Episode Played recounts.
    send("played", "ep-3", "", 1.0);
    library(rx, |l| podcast_count(l, "pod-b") == Some(1));

    // The Library page lists counts, this Device's rule and the defaults.
    send("tools", "podcasts", "", 0.0);
    let t = tools(rx, |t| t.tab == "podcasts" && t.podcasts.len() == 2);
    let a = t.podcasts.iter().find(|p| p.id == "pod-a").unwrap();
    assert_eq!((a.episodes, a.unplayed), (3, 2));
    assert_eq!(a.download_mode, "never");
    assert_eq!(a.download_count, 0);
    assert_eq!(a.played_threshold, None);
    assert_eq!(t.playback_defaults.speed, 1.0);

    // Overrides and the Played threshold replace what the Podcast had.
    send(
        "setSubscriptionOverrides",
        "pod-a",
        r#"{"playbackSettings":{"speed":1.5,"skipIntro":30},"playedThreshold":60}"#,
        0.0,
    );
    let t = tools(rx, |t| {
        t.podcasts
            .iter()
            .any(|p| p.id == "pod-a" && p.played_threshold == Some(60.0))
    });
    let a = t.podcasts.iter().find(|p| p.id == "pod-a").unwrap();
    assert_eq!(a.playback.speed, Some(1.5));
    assert_eq!(a.playback.skip_intro, Some(30.0));
    assert_eq!(a.playback.volume_boost, None);

    // Back to Default for both.
    send(
        "setSubscriptionOverrides",
        "pod-a",
        r#"{"playbackSettings":{},"playedThreshold":null}"#,
        0.0,
    );
    tools(rx, |t| {
        t.podcasts
            .iter()
            .any(|p| p.id == "pod-a" && p.played_threshold.is_none() && p.playback.speed.is_none())
    });

    // Per-Podcast audio choices come back in the row.
    send("setAudioSettings", "pod-b", r#"{"monoAudio":true}"#, 0.0);
    tools(rx, |t| {
        t.podcasts
            .iter()
            .any(|p| p.id == "pod-b" && p.audio.mono_audio == Some(true))
    });

    // Several Podcasts change rule as one step; Undo puts each rule back.
    send("setDownloadRules", "allNew", r#"["pod-a","pod-b"]"#, 0.0);
    tools(rx, |t| {
        t.podcasts.iter().all(|p| p.download_mode == "allNew")
    });
    send("undo", "", "", 0.0);
    tools(rx, |t| {
        t.podcasts.iter().all(|p| p.download_mode == "never")
    });
    send("redo", "", "", 0.0);
    tools(rx, |t| {
        t.podcasts.iter().all(|p| p.download_mode == "allNew")
    });

    // Unsubscribe leaves the Library; Undo subscribes again with the settings kept.
    send(
        "setSubscriptionOverrides",
        "pod-b",
        r#"{"playbackSettings":{"speed":2},"playedThreshold":null}"#,
        0.0,
    );
    tools(rx, |t| {
        t.podcasts
            .iter()
            .any(|p| p.id == "pod-b" && p.playback.speed == Some(2.0))
    });
    send("unsubscribe", "pod-b", "", 0.0);
    let changed = library(rx, |l| podcast_count(l, "pod-b").is_none());
    assert!(
        changed
            .undo_title
            .as_deref()
            .is_some_and(|t| t.contains("Beta"))
    );
    let t = tools(rx, |t| t.podcasts.len() == 1);
    assert_eq!(t.podcasts[0].id, "pod-a");

    send("undo", "", "", 0.0);
    wait_for(
        rx,
        |e| matches!(e, Event::Notice { message } if message == "Subscribed to Beta"),
    );

    let t = tools(rx, |t| t.podcasts.len() == 2);
    let b = t.podcasts.iter().find(|p| p.id == "pod-b").unwrap();
    assert_eq!(b.playback.speed, Some(2.0));
    assert_eq!(b.download_mode, "allNew");
    assert_eq!(b.unplayed, 1);
    send("redo", "", "", 0.0);
    tools(rx, |t| t.podcasts.len() == 1);
    // The next Undo is still the Unsubscribe, then the bulk rule change.
    send("undo", "", "", 0.0);
    tools(rx, |t| t.podcasts.len() == 2);

    send("quit", "", "", 0.0);
    let _ = opened.closed.recv_blocking();
    let _ = std::fs::remove_dir_all(&dir);
}
