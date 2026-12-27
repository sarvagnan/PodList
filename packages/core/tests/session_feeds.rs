//! Feed refresh progress and Cancel, OPML review, per-feed results and Retry failed
//! imports, Add Podcasts directory results and Podcast previews, through the session
//! protocol against a temporary standalone Library and a local feed server.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::opml::OpmlPodcast;
use podlist_core::domain::types::Subscription;
use podlist_core::session::{
    Command, Event, FeedCheck, FeedRefreshStatus, OpmlImportStatus, PanelState, PodcastPreview,
    RefreshTally, RustSession, SessionBackend, SessionConfig, checked_ago, feed_refresh_message,
    looks_like_feed, parse_directory_results, parse_refresh_result, parse_server_preview,
    podcast_refresh_message,
};
use podlist_core::storage::LocalDatabase;
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MINUTE: i64 = 60_000;

#[test]
fn checked_ago_matches_the_web() {
    let now = 1_000 * 60 * MINUTE;
    assert_eq!(checked_ago(now - 30_000, now), "Checked just now");
    assert_eq!(checked_ago(now - MINUTE, now), "Checked 1 minute ago");
    assert_eq!(
        checked_ago(now - 12 * MINUTE - 59_000, now),
        "Checked 12 minutes ago"
    );
    assert_eq!(checked_ago(now - 90 * MINUTE, now), "Checked 1 hour ago");
    assert_eq!(
        checked_ago(now - 5 * 60 * MINUTE, now),
        "Checked 5 hours ago"
    );
    assert_eq!(
        checked_ago(now - 49 * 60 * MINUTE, now),
        "Checked 2 days ago"
    );
}

#[test]
fn refresh_now_messages_match_the_web() {
    let now = 1_000 * 60 * MINUTE;
    let m = |checked, failed, not_due: &[i64]| feed_refresh_message(checked, failed, not_due, now);
    assert_eq!(m(3, 0, &[]), "Feeds refreshed.");
    assert_eq!(
        m(3, 1, &[now]),
        "Could not refresh 1 of 3 feeds. Try again."
    );
    assert_eq!(m(0, 0, &[now - 12 * MINUTE]), "Checked 12 minutes ago.");
    assert_eq!(
        m(0, 0, &[now - 2 * MINUTE, now - 27 * MINUTE - 1]),
        "All feeds were checked within the last 28 minutes."
    );
    assert_eq!(
        m(2, 0, &[now - 10_000]),
        "Refreshed 2 feeds. The other 1 was checked within the last minute."
    );
    assert_eq!(
        m(1, 0, &[now - 3 * 60 * MINUTE, now - MINUTE]),
        "Refreshed 1 feed. The other 2 were checked within the last 3 hours."
    );

    // Failed feeds count among the checked ones, as on the web.
    let mut tally = RefreshTally::default();
    tally.record(Ok(FeedCheck::Checked { added: 2 }));
    tally.record(Err("Network error".into()));
    let done = tally.finish(now);
    assert_eq!(done.message, "Could not refresh 1 of 2 feeds. Try again.");
    assert!(done.error);
    assert_eq!(
        RefreshTally::default().finish(now).message,
        "No subscribed podcasts to refresh."
    );
}

#[test]
fn refresh_status_lines_and_podcast_messages() {
    let mut status = FeedRefreshStatus {
        kind: "running".into(),
        total: 0,
        ..Default::default()
    };
    assert_eq!(status.line(), "Refreshing feeds…");
    status.total = 4;
    status.checked = 1;
    assert_eq!(status.line(), "Checking feed 2 of 4…");
    status.podcast_id = "p".into();
    status.podcast_title = "Show".into();
    assert_eq!(status.line(), "Refreshing Show…");
    assert_eq!(FeedRefreshStatus::default().line(), "");

    let now = 10 * 60 * MINUTE;
    assert_eq!(
        podcast_refresh_message("Show", FeedCheck::Checked { added: 0 }, now),
        "Show is up to date."
    );
    assert_eq!(
        podcast_refresh_message("Show", FeedCheck::Checked { added: 1 }, now),
        "1 new Episode in Show."
    );
    assert_eq!(
        podcast_refresh_message("Show", FeedCheck::Checked { added: 3 }, now),
        "3 new Episodes in Show."
    );
    assert_eq!(
        podcast_refresh_message(
            "Show",
            FeedCheck::NotDue {
                checked_at: now - 5 * MINUTE
            },
            now
        ),
        "Show was checked 5 minutes ago."
    );

    assert_eq!(
        parse_refresh_result(r#"{"_tag":"Updated","added":2,"changed":1}"#),
        Some(FeedCheck::Checked { added: 2 })
    );
    assert_eq!(
        parse_refresh_result(r#"{"_tag":"NotModified"}"#),
        Some(FeedCheck::Checked { added: 0 })
    );
    assert_eq!(
        parse_refresh_result(r#"{"_tag":"NotDue","checkedAt":5}"#),
        Some(FeedCheck::NotDue { checked_at: 5 })
    );
    assert_eq!(parse_refresh_result("{}"), None);
}

#[test]
fn opml_review_dedupes_marks_known_and_retries_only_failed() {
    let pod = |url: &str, title: &str| OpmlPodcast {
        feed_url: url.into(),
        title: title.into(),
    };
    let known: HashSet<String> = ["https://b.test/feed".to_owned()].into();
    let mut import = OpmlImportStatus::review(
        "subs.opml",
        vec![
            pod("https://a.test/feed", "A"),
            pod("https://b.test/feed", "B"),
            pod("https://a.test/feed", "A again"),
            pod("https://c.test/feed", "C"),
        ],
        &known,
    );
    assert_eq!(import.phase, "ready");
    assert_eq!(import.podcasts.len(), 3);
    assert_eq!(import.podcasts[0].title, "A");
    assert_eq!(import.already(), 1);
    // Retry is only offered once an import has finished.
    assert_eq!(import.begin(true), None);
    assert_eq!(import.begin(false), Some(vec![0, 1, 2]));
    assert!(import.running());
    assert_eq!(import.summary(), "Importing 0 of 3 · subs.opml");
    import.podcasts[0].result = "added".into();
    import.podcasts[1].result = "already".into();
    import.podcasts[2].result = "failed".into();
    import.podcasts[2].reason = "Network error".into();
    import.phase = "finished".into();
    assert_eq!(import.summary(), "Imported 3 of 3 · subs.opml");
    assert_eq!(import.podcasts[2].label(), "Failed: Network error");
    assert_eq!(import.podcasts[1].label(), "Already in the Library");
    assert_eq!(import.begin(false), None);
    assert_eq!(import.begin(true), Some(vec![2]));
    assert_eq!(import.podcasts[2].result, "pending");
    assert!(import.podcasts[2].reason.is_empty());
    assert_eq!(import.podcasts[0].result, "added");
}

#[test]
fn feed_addresses_and_server_answers() {
    assert!(looks_like_feed("https://example.com/feed.xml"));
    assert!(looks_like_feed("  http://feeds.example.org/x  "));
    assert!(!looks_like_feed("the daily"));
    assert!(!looks_like_feed("https://localhost/feed"));
    assert!(!looks_like_feed("https://example.com/a b"));

    let rows = parse_directory_results(
        r#"[{"title":"A","author":null,"feedUrl":"https://a.test/f","artworkUrl":"https://a.test/a.png","source":"itunes"},
            {"title":"B","author":"Bea","feedUrl":"https://b.test/f","artworkUrl":null,"source":"feed"}]"#,
    )
    .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].artwork_url, "https://a.test/a.png");
    assert_eq!(rows[1].author, "Bea");

    let preview = parse_server_preview(
        "https://a.test/f",
        r#"{"title":"A Show","author":"Ann","description":"<p>Hi</p>","artworkUrl":null,
            "link":"javascript:alert(1)","episodes":[
              {"guid":"1","title":"Old","description":"","published":10,"duration":60,"audioUrl":"x","artworkUrl":null,"chaptersUrl":null,"link":null},
              {"guid":"2","title":"New","description":"","published":20,"duration":null,"audioUrl":"y","artworkUrl":null,"chaptersUrl":null,"link":null},
              {"guid":"2","title":"New copy","description":"","published":5,"duration":null,"audioUrl":"y","artworkUrl":null,"chaptersUrl":null,"link":null}]}"#,
        |html| html.replace("<p>", "").replace("</p>", ""),
    )
    .unwrap();
    assert_eq!(preview.phase, "loaded");
    assert_eq!(preview.description, "Hi");
    assert_eq!(preview.website, "", "only http(s) publisher links");
    let titles: Vec<&str> = preview.episodes.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(titles, ["New", "Old"]);
    assert_eq!(preview.as_entry().author, "Ann");
}

// ---------------------------------------------------------------------------
// Session round trip against a local feed server
// ---------------------------------------------------------------------------

const GOOD_FEED: &str = r#"<?xml version="1.0"?>
<rss version="2.0"><channel><title>Good Show</title><link>https://example.com/</link>
<description>About the show</description>
<item><title>First</title><guid>g1</guid><pubDate>Mon, 01 Dec 2025 10:00:00 GMT</pubDate>
<enclosure url="https://example.com/1.mp3" type="audio/mpeg" length="1"/></item>
<item><title>Second</title><guid>g2</guid><pubDate>Tue, 02 Dec 2025 10:00:00 GMT</pubDate>
<enclosure url="https://example.com/2.mp3" type="audio/mpeg" length="1"/></item>
</channel></rss>"#;

/// Serves `/good.xml`, `/slow.xml` (after a pause) and 404 for anything else,
/// counting requests per path.
fn feed_server() -> (String, Arc<Mutex<HashMap<String, usize>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let hits: Arc<Mutex<HashMap<String, usize>>> = Arc::default();
    let counted = hits.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let counted = counted.clone();
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    return;
                }
                let path = line.split_whitespace().nth(1).unwrap_or("/").to_owned();
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).is_err() || header.trim().is_empty() {
                        break;
                    }
                }
                *counted.lock().unwrap().entry(path.clone()).or_default() += 1;
                let route = path.split('?').next().unwrap_or_default();
                let (status, body) = match route {
                    "/good.xml" => ("200 OK", GOOD_FEED),
                    "/slow.xml" => {
                        std::thread::sleep(Duration::from_millis(1500));
                        ("200 OK", GOOD_FEED)
                    }
                    // Answers once the test counts a visit to "release".
                    "/held.xml" => {
                        for _ in 0..3000 {
                            if counted.lock().unwrap().contains_key("release") {
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        ("200 OK", GOOD_FEED)
                    }
                    _ => ("404 Not Found", "missing"),
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: application/rss+xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    (base, hits)
}

fn wait_for(rx: &async_channel::Receiver<Event>, mut pred: impl FnMut(&Event) -> bool) -> Event {
    let deadline = Instant::now() + Duration::from_secs(20);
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

fn opml(rx: &async_channel::Receiver<Event>, phase: &str) -> OpmlImportStatus {
    match wait_for(
        rx,
        |e| matches!(e, Event::OpmlImport(s) if s.phase == phase),
    ) {
        Event::OpmlImport(s) => s,
        _ => unreachable!(),
    }
}

fn refreshed(rx: &async_channel::Receiver<Event>) -> FeedRefreshStatus {
    match wait_for(
        rx,
        |e| matches!(e, Event::FeedRefresh(s) if s.kind == "finished"),
    ) {
        Event::FeedRefresh(s) => s,
        _ => unreachable!(),
    }
}

fn preview(rx: &async_channel::Receiver<Event>, phase: &str) -> PodcastPreview {
    match wait_for(
        rx,
        |e| matches!(e, Event::Panel(PanelState::Subscribe { preview: Some(p), .. }) if p.phase == phase),
    ) {
        Event::Panel(PanelState::Subscribe {
            preview: Some(p), ..
        }) => p,
        _ => unreachable!(),
    }
}

#[test]
fn opml_import_refresh_cancel_and_preview_round_trip() {
    let (base, hits) = feed_server();
    let good = format!("{base}/good.xml");
    let bad = format!("{base}/bad.xml");
    let dir = std::env::temp_dir().join(format!("podlist-feeds-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let opml_path = dir.join("subs.opml");
    std::fs::write(
        &opml_path,
        format!(
            r#"<?xml version="1.0"?><opml version="2.0"><head><title>Subs</title></head><body>
<outline type="rss" text="Good" xmlUrl="{good}"/>
<outline type="rss" text="Bad" xmlUrl="{bad}"/>
<outline type="rss" text="Good twice" xmlUrl="{good}"/>
</body></opml>"#
        ),
    )
    .unwrap();

    let opened = RustSession::open_with_config(SessionConfig {
        data_dir: Some(dir.clone()),
        muted: true,
        mcp_enabled: Some(false),
        cli_enabled: None,
        use_memory_secrets: true,
    });
    let (s, rx) = (&opened.backend, &opened.events);
    let send = |a: &str, i: &str, v: &str| s.send(Command::new(a, i, v, 0.0));
    send("start", "", "");
    send("standalone", "", "");
    wait_for(rx, |e| matches!(e, Event::Library(l) if !l.busy));

    // Opening a file reviews it in Settings; nothing is subscribed yet.
    send("importOpml", "", opml_path.to_str().unwrap());
    wait_for(rx, |e| matches!(e, Event::Panel(PanelState::Settings(_))));
    let ready = opml(rx, "ready");
    assert_eq!(ready.name, "subs.opml");
    assert_eq!(ready.podcasts.len(), 2, "duplicate feeds are listed once");
    assert_eq!(ready.already(), 0);
    assert!(hits.lock().unwrap().is_empty(), "review reads no feed");

    // Import: one result per feed.
    send("opmlImport", "start", "");
    let done = opml(rx, "finished");
    let result = |s: &OpmlImportStatus, url: &str| {
        s.podcasts
            .iter()
            .find(|p| p.feed_url == url)
            .map(|p| (p.result.clone(), p.reason.clone()))
            .unwrap()
    };
    assert_eq!(result(&done, &good).0, "added");
    let (failed, reason) = result(&done, &bad);
    assert_eq!(failed, "failed");
    assert!(!reason.is_empty());
    assert_eq!(done.summary(), "Imported 2 of 2 · subs.opml");

    // Retry failed imports asks only for the failed feed.
    send("opmlImport", "retry", "");
    let again = opml(rx, "finished");
    assert_eq!(result(&again, &good).0, "added");
    assert_eq!(result(&again, &bad).0, "failed");
    {
        let hits = hits.lock().unwrap();
        assert_eq!(hits.get("/good.xml"), Some(&1));
        assert_eq!(hits.get("/bad.xml"), Some(&2));
    }

    // Refresh Now: the just-subscribed feed isn't due yet.
    send("refreshFeeds", "", "");
    let all = refreshed(rx);
    assert_eq!(all.message, "Checked just now.");
    assert!(!all.error);

    // One Podcast's Refresh checks it now.
    let db = LocalDatabase::open(dir.join("standalone").join("library.sqlite")).unwrap();
    let sub = db
        .list_subscriptions(false)
        .unwrap()
        .into_iter()
        .find(|s| s.feed_url == good)
        .unwrap();
    send("refreshFeeds", &sub.id, "");
    match wait_for(rx, |e| matches!(e, Event::FeedRefresh(s) if s.running())) {
        Event::FeedRefresh(s) => assert_eq!(s.line(), "Refreshing Good Show…"),
        _ => unreachable!(),
    }
    let one = refreshed(rx);
    assert_eq!(one.message, "Good Show is up to date.");
    assert_eq!(hits.lock().unwrap().get("/good.xml"), Some(&2));

    // Cancel stops between feeds and the cancelled job never overwrites the status.
    let mut db = db;
    let slow = |n: usize| Subscription {
        id: format!("slow-{n}"),
        feed_url: format!("{base}/slow.xml?{n}"),
        website_url: None,
        title: format!("Slow {n}"),
        author: None,
        description: None,
        artwork: None,
        subscribed_at: 0,
        unsubscribed_at: None,
        played_threshold: None,
        playback_settings: Default::default(),
    };
    // More than are read at once.
    let slow: Vec<_> = (1..=8).map(slow).collect();
    db.upsert_subscriptions(&slow).unwrap();
    send("refreshFeeds", "", "");
    wait_for(
        rx,
        |e| matches!(e, Event::FeedRefresh(s) if s.running() && s.total == 9),
    );
    send("cancelFeedRefresh", "", "");
    assert_eq!(refreshed(rx).message, "Feed refresh cancelled.");
    std::thread::sleep(Duration::from_millis(2500));
    let mut later = Vec::new();
    while let Ok(evt) = rx.try_recv() {
        if let Event::FeedRefresh(s) = evt {
            later.push(s);
        }
    }
    assert!(later.is_empty(), "cancelled job reported {later:?}");
    let slow_hits: usize = hits
        .lock()
        .unwrap()
        .iter()
        .filter(|(p, _)| p.starts_with("/slow.xml"))
        .map(|(_, n)| n)
        .sum();
    assert!(slow_hits <= 5, "Cancel stopped before every slow feed");

    // A Podcast read before subscribing, and a feed address in Search.
    send("subscribe", "", "");
    send("previewPodcast", "", &good);
    preview(rx, "loading");
    let shown = preview(rx, "loaded");
    assert_eq!(shown.title, "Good Show");
    assert_eq!(shown.description, "About the show");
    assert_eq!(shown.website, "https://example.com/");
    assert!(shown.subscribed);
    let titles: Vec<&str> = shown.episodes.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(titles, ["Second", "First"]);

    send("previewPodcast", "", &bad);
    let missing = preview(rx, "failed");
    assert!(!missing.message.is_empty());

    send("directorySearch", "", &good);
    match wait_for(
        rx,
        |e| matches!(e, Event::Panel(PanelState::Subscribe { busy: false, query, .. }) if *query == good),
    ) {
        Event::Panel(PanelState::Subscribe {
            results, preview, ..
        }) => {
            assert!(preview.is_none());
            assert_eq!(results.len(), 1);
            assert_eq!(results[0].title, "Good Show");
            assert!(results[0].subscribed);
        }
        _ => unreachable!(),
    }

    send("quit", "", "");
    let _ = opened.closed.recv_blocking();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn refresh_now_reads_five_feeds_at_once() {
    let (base, hits) = feed_server();
    let dir = std::env::temp_dir().join(format!("podlist-feeds-test-{}", uuid::Uuid::new_v4()));
    let library = dir.join("standalone");
    std::fs::create_dir_all(&library).unwrap();
    let mut db = LocalDatabase::open(library.join("library.sqlite")).unwrap();
    let held: Vec<_> = (1..=7)
        .map(|n| Subscription {
            id: format!("held-{n}"),
            feed_url: format!("{base}/held.xml?{n}"),
            website_url: None,
            title: format!("Held {n}"),
            author: None,
            description: None,
            artwork: None,
            subscribed_at: 0,
            unsubscribed_at: None,
            played_threshold: None,
            playback_settings: Default::default(),
        })
        .collect();
    db.upsert_subscriptions(&held).unwrap();
    let opened = RustSession::open_with_config(SessionConfig {
        data_dir: Some(dir.clone()),
        muted: true,
        mcp_enabled: Some(false),
        cli_enabled: None,
        use_memory_secrets: true,
    });
    let (s, rx) = (&opened.backend, &opened.events);
    let send = |a: &str| s.send(Command::new(a, "", "", 0.0));
    send("start");
    send("standalone");
    wait_for(rx, |e| matches!(e, Event::Library(l) if !l.busy));
    send("refreshFeeds");

    // None of them answers yet, so all five wait together and the others haven't been asked.
    let deadline = Instant::now() + Duration::from_secs(10);
    while hits.lock().unwrap().len() < 5 {
        assert!(Instant::now() < deadline, "feeds are read one by one");
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(hits.lock().unwrap().len(), 5);
    hits.lock().unwrap().insert("release".into(), 1);

    let mut counts = Vec::new();
    let status = match wait_for(rx, |e| {
        if let Event::FeedRefresh(s) = e
            && s.running()
            && s.total == 7
        {
            counts.push(s.checked);
        }
        matches!(e, Event::FeedRefresh(s) if s.kind == "finished")
    }) {
        Event::FeedRefresh(s) => s,
        _ => unreachable!(),
    };
    assert_eq!(counts, (0..=7).collect::<Vec<_>>());
    assert_eq!(
        (status.message.as_str(), status.error),
        ("Feeds refreshed.", false)
    );
    for sub in &held {
        assert_eq!(db.get_feed_poll(&sub.id).unwrap().unwrap().failures, 0);
    }
    assert_eq!(db.catalogue_size().unwrap(), 14);

    send("quit");
    let _ = opened.closed.recv_blocking();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unsubscribing_during_a_refresh_says_so_and_stays() {
    // One Podcast's Refresh, then Refresh Now.
    for (all, expected) in [
        (false, "You’re no longer subscribed to “Held”."),
        (true, "No subscribed podcasts to refresh."),
    ] {
        let (base, hits) = feed_server();
        let dir = std::env::temp_dir().join(format!("podlist-feeds-test-{}", uuid::Uuid::new_v4()));
        let library = dir.join("standalone");
        std::fs::create_dir_all(&library).unwrap();
        let mut db = LocalDatabase::open(library.join("library.sqlite")).unwrap();
        db.upsert_subscriptions(&[Subscription {
            id: "held".into(),
            feed_url: format!("{base}/held.xml"),
            website_url: None,
            title: "Held".into(),
            author: None,
            description: None,
            artwork: None,
            subscribed_at: 0,
            unsubscribed_at: None,
            played_threshold: None,
            playback_settings: Default::default(),
        }])
        .unwrap();
        let opened = RustSession::open_with_config(SessionConfig {
            data_dir: Some(dir.clone()),
            muted: true,
            mcp_enabled: Some(false),
            cli_enabled: None,
            use_memory_secrets: true,
        });
        let (s, rx) = (&opened.backend, &opened.events);
        let send = |a: &str, i: &str| s.send(Command::new(a, i, "", 0.0));
        send("start", "");
        send("standalone", "");
        wait_for(rx, |e| matches!(e, Event::Library(l) if !l.busy));
        send("refreshFeeds", if all { "" } else { "held" });
        let until = |done: &dyn Fn() -> bool| {
            let deadline = Instant::now() + Duration::from_secs(10);
            while !done() {
                assert!(Instant::now() < deadline, "timed out");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        until(&|| hits.lock().unwrap().contains_key("/held.xml"));
        send("unsubscribe", "held");
        until(&|| db.list_subscriptions(false).unwrap().is_empty());
        hits.lock().unwrap().insert("release".into(), 1);

        let status = refreshed(rx);
        assert_eq!((status.message.as_str(), status.error), (expected, false));
        let sub = db.list_subscriptions(true).unwrap().remove(0);
        assert!(sub.unsubscribed_at.is_some());
        assert_eq!(sub.title, "Held");
        assert_eq!(db.get_feed_poll("held").unwrap(), None);
        assert_eq!(db.catalogue_size().unwrap(), 0);

        send("quit", "");
        let _ = opened.closed.recv_blocking();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
