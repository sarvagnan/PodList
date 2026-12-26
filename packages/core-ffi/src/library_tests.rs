//! What a host saves for one Episode, and how it learns which side is too old. The servers and
//! publishers are on 127.0.0.1 and every Library is made up.
use crate::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

struct NoSecrets;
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

fn library() -> Arc<CoreLibrary> {
    CoreLibrary::open_in_memory(Box::new(NoSecrets)).unwrap()
}

fn sql(library: &CoreLibrary, sql: &str) {
    let db = library.db.lock().unwrap();
    db.connection().execute_batch(sql).unwrap();
}

/// Every row of these tables, to show that something else stayed as it was.
fn rows(library: &CoreLibrary, query: &str) -> Vec<Vec<String>> {
    let db = library.db.lock().unwrap();
    let mut stmt = db.connection().prepare(query).unwrap();
    let columns = stmt.column_count();
    let read = stmt.query_map([], |r| {
        (0..columns)
            .map(|i| Ok(format!("{:?}", r.get_ref(i)?)))
            .collect()
    });
    read.unwrap().map(Result::unwrap).collect()
}

fn catalogue(library: &CoreLibrary) -> [Vec<Vec<String>>; 4] {
    [
        "SELECT * FROM subscription ORDER BY id",
        "SELECT * FROM episode ORDER BY id",
        "SELECT * FROM feed_poll ORDER BY subscription_id",
        "SELECT * FROM sync_meta ORDER BY key",
    ]
    .map(|query| rows(library, query))
}

/// One Episode, as `[chapters, chapters_url, chapters_fetched_at, audio_url, audio_updated_at]`.
fn media(library: &CoreLibrary, id: &str) -> Vec<Value> {
    let db = library.db.lock().unwrap();
    let query = "SELECT chapters, chapters_url, chapters_fetched_at, audio_url, audio_updated_at
                 FROM episode WHERE id = ?";
    let read = db.connection().query_row(query, [id], |r| {
        let (chapters, url): (String, Option<String>) = (r.get(0)?, r.get(1)?);
        let (at, audio): (Option<i64>, String) = (r.get(2)?, r.get(3)?);
        let updated: Option<i64> = r.get(4)?;
        Ok(vec![
            serde_json::from_str(&chapters).unwrap(),
            json!(url),
            json!(at),
            json!(audio),
            json!(updated),
        ])
    });
    read.unwrap()
}

type Answer = (u16, String);

/// Answers every request with what `answer` says of its path.
fn serve(answer: impl Fn(&str) -> Answer + Send + Sync + 'static) -> String {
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
                let (status, body) = answer(&path);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    origin
}

struct Item {
    guid: &'static str,
    title: &'static str,
    audio: &'static str,
    seconds: u32,
    chapters: Option<&'static str>,
}

const ONE: Item = Item {
    guid: "one",
    title: "One",
    audio: "https://a.test/1.mp3",
    seconds: 600,
    chapters: Some("https://a.test/1.json"),
};
const TWO: Item = Item {
    guid: "two",
    title: "Two",
    audio: "https://a.test/2.mp3",
    chapters: None,
    ..ONE
};

fn feed(title: &str, items: &[Item]) -> String {
    let items: String = items
        .iter()
        .map(|i| {
            let chapters = i.chapters.map_or(String::new(), |url| {
                format!("<podcast:chapters url=\"{url}\" type=\"application/json+chapters\"/>")
            });
            format!(
                "<item><guid>{}</guid><title>{}</title><link>https://a.test/{}</link>\
                 <itunes:duration>{}</itunes:duration>{chapters}\
                 <enclosure url=\"{}\" type=\"audio/mpeg\"/></item>",
                i.guid, i.title, i.title, i.seconds, i.audio
            )
        })
        .collect();
    format!(
        "<rss version=\"2.0\" xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\" \
         xmlns:podcast=\"https://podcastindex.org/namespace/1.0\"><channel><title>{title}</title>\
         {items}</channel></rss>"
    )
}

/// A publisher whose one feed a test can change.
struct Publisher {
    url: String,
    body: Arc<Mutex<Answer>>,
}

impl Publisher {
    fn new(title: &str, items: &[Item]) -> Self {
        let body = Arc::new(Mutex::new((200, feed(title, items))));
        let shared = Arc::clone(&body);
        let origin = serve(move |_| shared.lock().unwrap().clone());
        Self {
            url: format!("{origin}/feed"),
            body,
        }
    }
    fn publish(&self, title: &str, items: &[Item]) {
        *self.body.lock().unwrap() = (200, feed(title, items));
    }
}

const CHAPTERS: &str = r#"[{"start":0.0,"title":"Intro","artwork":null,"url":null},{"start":61.5,"title":"News","artwork":{"url":"https://a.test/n.png"},"url":"https://a.test/n"}]"#;

fn with_episodes() -> Arc<CoreLibrary> {
    let library = library();
    sql(
        &library,
        "INSERT INTO subscription (id, feed_url, title, title_folded, subscribed_at)
             VALUES ('pod', 'https://a.test/feed', 'Pod', 'pod', 1);
         INSERT INTO episode (id, subscription_id, guid, title, title_folded, description,
             description_folded, published, audio_url, chapters_url, chapters)
             VALUES ('e1', 'pod', '1', 'One', 'one', 'notes', 'notes', 1, 'https://a.test/1.mp3',
                 'https://a.test/1.json', '[]'),
                 ('e2', 'pod', '2', 'Two', 'two', '', '', 2, 'https://a.test/2.mp3', NULL,
                 '[{\"start\":5.0,\"title\":\"Kept\",\"artwork\":null,\"url\":null}]');",
    );
    library
}

#[test]
fn chapters_are_saved_for_the_addresses_they_were_read_from() {
    let library = with_episodes();
    let save = |id: &str, at, chapters_url: Option<&str>, audio: &str| {
        library.save_chapters(
            id.into(),
            CHAPTERS.into(),
            None,
            at,
            chapters_url.map(Into::into),
            audio.into(),
        )
    };
    let (json_url, audio) = ("https://a.test/1.json", "https://a.test/1.mp3");
    let expected: Value = serde_json::from_str(CHAPTERS).unwrap();

    let changes = library.changes();
    assert!(save("e1", Some(70), Some(json_url), audio).unwrap());
    assert!(library.changes() > changes);
    assert_eq!(
        media(&library, "e1"),
        [
            expected.clone(),
            json!(json_url),
            json!(70),
            json!(audio),
            Value::Null
        ]
    );
    // Without a time, the chapters are there and the lookup isn't finished.
    assert!(save("e1", None, Some(json_url), audio).unwrap());
    assert_eq!(media(&library, "e1")[2], Value::Null);
    // An Episode whose feed names no chapters.
    assert!(save("e2", Some(71), None, "https://a.test/2.mp3").unwrap());
    assert_eq!(media(&library, "e2")[0], expected);
    let rest = "SELECT id, guid, title, description, published FROM episode WHERE id = 'e1'";
    assert!(rows(&library, rest)[0][3].contains("Text"));
}

#[test]
fn chapters_read_from_an_earlier_address_change_nothing() {
    let library = with_episodes();
    let before = catalogue(&library);
    let changes = library.changes();
    let (json_url, audio) = (Some("https://a.test/1.json"), "https://a.test/1.mp3");
    for (id, chapters_url, audio) in [
        ("e1", Some("https://a.test/old.json"), audio),
        ("e1", None, audio),
        ("e1", json_url, "https://a.test/old.mp3"),
        ("e2", Some("https://a.test/2.json"), "https://a.test/2.mp3"),
        ("gone", json_url, audio),
    ] {
        let saved = library.save_chapters(
            id.into(),
            CHAPTERS.into(),
            None,
            Some(70),
            chapters_url.map(Into::into),
            audio.into(),
        );
        assert!(!saved.unwrap(), "{id} {chapters_url:?} {audio}");
    }
    let unreadable = library.save_chapters(
        "e1".into(),
        "{}".into(),
        None,
        Some(70),
        json_url.map(Into::into),
        audio.into(),
    );
    assert!(matches!(unreadable, Err(CoreFfiError::Message { .. })));
    assert_eq!(catalogue(&library), before);
    assert_eq!(library.changes(), changes);
}

#[test]
fn one_episode_is_brought_without_subscribing() {
    let publisher = Publisher::new("Show", &[ONE, TWO]);
    let library = library();
    let bring = |guid: &str| library.bring_standalone_episode(publisher.url.clone(), guid.into());

    let id = bring("one").unwrap();
    let all = "SELECT id, guid, website_url FROM episode ORDER BY guid";
    assert_eq!(rows(&library, all).len(), 1);
    assert_eq!(
        media(&library, &id),
        [
            json!([]),
            json!(ONE.chapters),
            Value::Null,
            json!(ONE.audio),
            Value::Null
        ]
    );
    let podcast = || {
        let json = library.list_subscriptions_json(true).unwrap();
        let mut all: Vec<Value> = serde_json::from_str(&json).unwrap();
        assert_eq!(all.len(), 1);
        all.remove(0)
    };
    let brought = podcast();
    assert_eq!(brought["title"], json!("Show"));
    assert!(brought["unsubscribedAt"].is_i64());
    // Its other Episodes weren't saved, so its feed doesn't count as checked.
    assert_eq!(catalogue(&library)[2], Vec::<Vec<String>>::new());

    // The same one again is the same Episode, and another joins it.
    assert_eq!(bring("one").unwrap(), id);
    assert_ne!(bring("two").unwrap(), id);
    assert_eq!(rows(&library, all).len(), 2);
    assert_eq!(podcast(), brought);

    // Subscribing later keeps the ids.
    library
        .subscribe_standalone_feed_json(publisher.url.clone())
        .unwrap();
    assert_eq!(podcast()["id"], brought["id"]);
    assert_eq!(podcast()["unsubscribedAt"], Value::Null);
    assert_eq!(rows(&library, all).len(), 2);
    assert!(rows(&library, all)[0][0].contains("Text"));
    assert_eq!(bring("one").unwrap(), id);
    assert_eq!(podcast()["unsubscribedAt"], Value::Null);
}

#[test]
fn bringing_an_episode_leaves_the_others_and_the_settings() {
    let publisher = Publisher::new("Show", &[ONE, TWO]);
    let library = library();
    library
        .subscribe_standalone_feed_json(publisher.url.clone())
        .unwrap();
    sql(
        &library,
        "UPDATE subscription SET played_threshold = 42, playback_settings = '{\"speed\":1.5}';
         INSERT INTO subscription (id, feed_url, title, title_folded, subscribed_at)
             VALUES ('other', 'https://b.test/feed', 'Other', 'other', 1);",
    );
    let others = "SELECT * FROM episode WHERE guid <> 'three' ORDER BY id";
    let settings = "SELECT id, feed_url, subscribed_at, unsubscribed_at, played_threshold,
                    playback_settings FROM subscription ORDER BY id";
    let polls = "SELECT * FROM feed_poll";
    let before = [others, settings, polls].map(|q| rows(&library, q));

    // The feed says something new about the others too. That is for the next check to save.
    let changed = Item {
        title: "Two, renamed",
        ..TWO
    };
    let three = Item {
        guid: "three",
        title: "Three",
        ..TWO
    };
    publisher.publish("Renamed", &[ONE, changed, three]);
    library
        .bring_standalone_episode(publisher.url.clone(), "three".into())
        .unwrap();
    assert_eq!([others, settings, polls].map(|q| rows(&library, q)), before);
    let titles = rows(&library, "SELECT title FROM subscription ORDER BY title");
    let show = library.list_subscriptions_json(false).unwrap();
    assert!(titles.len() == 2 && show.contains("Renamed") && show.contains("Other"));
}

#[test]
fn a_brought_episode_keeps_its_chapters_until_its_recording_changes() {
    let publisher = Publisher::new("Show", &[ONE]);
    let library = library();
    let bring = || {
        library
            .bring_standalone_episode(publisher.url.clone(), "one".into())
            .unwrap()
    };
    let id = bring();
    let look_up = |chapters_url: Option<&str>, audio: &str| {
        let saved = library.save_chapters(
            id.clone(),
            CHAPTERS.into(),
            None,
            Some(70),
            chapters_url.map(Into::into),
            audio.into(),
        );
        assert!(saved.unwrap());
        media(&library, &id)
    };

    let saved = look_up(ONE.chapters, ONE.audio);
    assert_eq!(bring(), id);
    assert_eq!(media(&library, &id), saved);

    // Another address for the chapters.
    let moved = Some("https://a.test/moved.json");
    publisher.publish(
        "Show",
        &[Item {
            chapters: moved,
            ..ONE
        }],
    );
    bring();
    let empty = |chapters: Option<&str>, audio: &str| {
        vec![json!([]), json!(chapters), Value::Null, json!(audio)]
    };
    assert_eq!(media(&library, &id)[..4], empty(moved, ONE.audio));
    // An answer from the address before is too late.
    let late = library.save_chapters(
        id.clone(),
        CHAPTERS.into(),
        None,
        Some(71),
        ONE.chapters.map(Into::into),
        ONE.audio.into(),
    );
    assert!(!late.unwrap());

    // The same audio under another address keeps them, to be looked up again.
    look_up(moved, ONE.audio);
    let mirror = Item {
        chapters: moved,
        audio: "https://mirror.test/1.mp3",
        ..ONE
    };
    publisher.publish("Show", &[mirror]);
    bring();
    let kept = media(&library, &id);
    assert_eq!(kept[0], saved[0]);
    assert_eq!((&kept[2], &kept[4]), (&Value::Null, &Value::Null));

    // Another recording at the same address.
    look_up(moved, "https://mirror.test/1.mp3");
    let longer = Item {
        chapters: moved,
        audio: "https://mirror.test/1.mp3",
        seconds: 700,
        ..ONE
    };
    publisher.publish("Show", &[longer]);
    bring();
    let replaced = media(&library, &id);
    assert_eq!(replaced[..4], empty(moved, "https://mirror.test/1.mp3"));
    assert!(replaced[4].is_i64());
}

#[test]
fn a_feed_that_repeats_a_guid_gives_one_episode() {
    let again = Item {
        title: "One again",
        ..ONE
    };
    let publisher = Publisher::new("Show", &[ONE, again]);
    let library = library();
    for _ in 0..2 {
        library
            .bring_standalone_episode(publisher.url.clone(), "one".into())
            .unwrap();
        let titles = rows(&library, "SELECT title_folded FROM episode");
        assert_eq!(titles.len(), 1);
    }
    let detail = rows(
        &library,
        "SELECT 1 FROM episode WHERE title_folded = 'one again'",
    );
    assert_eq!(detail.len(), 1);
}

/// The ids of a Library's Episodes, by GUID.
fn ids(library: &CoreLibrary) -> Vec<(String, String)> {
    let db = library.db.lock().unwrap();
    let mut stmt = db
        .connection()
        .prepare("SELECT guid, id FROM episode ORDER BY guid")
        .unwrap();
    let read = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)));
    read.unwrap().map(Result::unwrap).collect()
}

/// Subscribed to a publisher's feed, with the Podcast's id.
fn subscribed(publisher: &Publisher) -> (Arc<CoreLibrary>, String) {
    let library = library();
    let json = library
        .subscribe_standalone_feed_json(publisher.url.clone())
        .unwrap();
    let podcast: Value = serde_json::from_str(&json).unwrap();
    (library, podcast["id"].as_str().unwrap().into())
}

fn refresh(library: &CoreLibrary, podcast: &str) -> u64 {
    match library.refresh_standalone_feed(podcast.into(), true) {
        Ok(CoreFeedRefresh::Updated { added }) => added,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_whole_feed_keeps_chapters_until_their_address_or_the_recording_changes() {
    let publisher = Publisher::new("Show", &[ONE, TWO]);
    let (library, podcast) = subscribed(&publisher);
    let stored = ids(&library);
    let (one, two) = (stored[0].1.as_str(), stored[1].1.as_str());
    let new = |item: &Item| {
        let (chapters, audio) = (json!(item.chapters), json!(item.audio));
        [json!([]), chapters, Value::Null, audio, Value::Null]
    };
    assert_eq!(media(&library, one), new(&ONE));
    assert_eq!(media(&library, two), new(&TWO));

    // As a native client left them: looked up, and of a recording that was replaced once.
    let look_up = |id: &str, item: &Item| {
        let saved = library.save_chapters(
            id.into(),
            CHAPTERS.into(),
            None,
            Some(70),
            item.chapters.map(Into::into),
            item.audio.into(),
        );
        assert!(saved.unwrap());
        media(&library, id)
    };
    sql(&library, "UPDATE episode SET audio_updated_at = 5");
    let kept = [look_up(one, &ONE), look_up(two, &TWO)];
    let chapters: Value = serde_json::from_str(CHAPTERS).unwrap();
    let publish = |item: Item| {
        publisher.publish("Show", &[item, TWO]);
        assert_eq!(refresh(&library, &podcast), 0);
        // The other Episode, whose feed names no chapters, never changes.
        assert_eq!(media(&library, two), kept[1]);
        assert_eq!(ids(&library), stored);
        media(&library, one)
    };

    // Only the text, or a length that is as good as the same.
    let item = Item {
        title: "One, renamed",
        seconds: 630,
        ..ONE
    };
    assert_eq!(publish(item), kept[0]);
    library
        .subscribe_standalone_feed_json(publisher.url.clone())
        .unwrap();
    assert_eq!(media(&library, one), kept[0]);

    // Another address for the chapters.
    let item = || Item {
        seconds: 630,
        chapters: Some("https://a.test/moved.json"),
        ..ONE
    };
    let moved = [
        json!([]),
        json!(item().chapters),
        Value::Null,
        json!(ONE.audio),
        json!(5),
    ];
    assert_eq!(publish(item()), moved);

    // The same recording at another address: they stay, to be looked up again.
    look_up(one, &item());
    let item = || Item {
        audio: "https://mirror.test/1.mp3",
        ..item()
    };
    let mirrored = publish(item());
    assert_eq!(mirrored[0], chapters);
    assert_eq!(
        mirrored[1..],
        [moved[1].clone(), Value::Null, json!(item().audio), json!(5)]
    );

    // Another recording at the same address.
    look_up(one, &item());
    let item = || Item {
        seconds: 661,
        ..item()
    };
    let replaced = publish(item());
    assert_eq!(replaced[..3], moved[..3]);
    let replaced_at = replaced[4].as_i64().unwrap();
    assert!(replaced_at > 5);

    // The feed stops naming any.
    look_up(one, &item());
    let item = Item {
        chapters: None,
        ..item()
    };
    let gone = [
        json!([]),
        Value::Null,
        Value::Null,
        json!(item.audio),
        json!(replaced_at),
    ];
    assert_eq!(publish(item), gone);
}

#[test]
fn an_episode_whose_guid_changes_keeps_its_id_and_its_chapters() {
    let publisher = Publisher::new("Show", &[ONE, TWO]);
    let (library, podcast) = subscribed(&publisher);
    let id = ids(&library)[0].1.clone();
    library
        .save_chapters(
            id.clone(),
            CHAPTERS.into(),
            None,
            Some(70),
            ONE.chapters.map(Into::into),
            ONE.audio.into(),
        )
        .unwrap();
    sql(&library, "UPDATE episode SET audio_updated_at = 5");
    let kept = media(&library, &id);

    // Two Episodes have its audio now. The first is the one it became.
    let renamed = Item {
        guid: "renamed",
        ..ONE
    };
    let copy = Item {
        guid: "copy",
        ..ONE
    };
    publisher.publish("Show", &[renamed, copy, TWO]);
    assert_eq!(refresh(&library, &podcast), 1);
    let now = ids(&library);
    let guids: Vec<&str> = now.iter().map(|(guid, _)| guid.as_str()).collect();
    assert_eq!(guids, ["copy", "renamed", "two"]);
    assert_eq!(now[1].1, id);
    assert_eq!(media(&library, &id), kept);
    assert_eq!(media(&library, &now[0].1)[0], json!([]));
}

#[test]
fn a_whole_feed_that_repeats_a_guid_keeps_its_last_item() {
    let again = || Item {
        title: "One again",
        audio: "https://a.test/again.mp3",
        chapters: Some("https://a.test/again.json"),
        ..ONE
    };
    let publisher = Publisher::new("Show", &[ONE, TWO, again()]);
    let (library, podcast) = subscribed(&publisher);
    let titles = || {
        rows(
            &library,
            "SELECT 1 FROM episode WHERE guid = 'one' AND title_folded = 'one again'",
        )
        .len()
    };
    let stored = ids(&library);
    assert_eq!((stored.len(), titles()), (2, 1));
    let one = stored[0].1.as_str();
    assert_eq!(media(&library, one)[1], json!(again().chapters));

    // What was done with it stays.
    sql(
        &library,
        &format!(
            "INSERT INTO episode_state (episode_id, played_at, starred) VALUES ('{one}', 9, 1)"
        ),
    );
    let state = "SELECT * FROM episode_state";
    let before = rows(&library, state);
    let same = || {
        assert_eq!(ids(&library), stored);
        assert_eq!(rows(&library, state), before);
    };
    publisher.publish("Show", &[ONE, TWO]);
    assert_eq!((refresh(&library, &podcast), titles()), (0, 0));
    same();
    publisher.publish("Show", &[ONE, again(), TWO]);
    assert_eq!((refresh(&library, &podcast), titles()), (0, 1));
    same();
    library
        .subscribe_standalone_feed_json(publisher.url.clone())
        .unwrap();
    same();

    // Repeated under another GUID.
    let renamed = || Item {
        guid: "renamed",
        ..again()
    };
    publisher.publish("Show", &[renamed(), renamed(), TWO]);
    assert_eq!(refresh(&library, &podcast), 0);
    assert_eq!(ids(&library)[0], ("renamed".into(), one.into()));
    assert_eq!(rows(&library, state), before);
}

#[test]
fn an_episode_that_cannot_be_brought_changes_nothing() {
    let publisher = Publisher::new("Show", &[ONE]);
    let library = with_episodes();
    sql(
        &library,
        &format!("UPDATE subscription SET feed_url = '{}'", publisher.url),
    );
    let before = catalogue(&library);
    let refused = |url: &str, guid: &str, reason: &str| {
        let error = library
            .bring_standalone_episode(url.into(), guid.into())
            .unwrap_err()
            .to_string();
        assert!(error.contains(reason), "{error}");
        assert!(catalogue(&library) == before, "{reason}");
    };
    refused(&publisher.url, "missing", "no longer in the feed");
    refused("file:///etc/feed", "one", "Invalid feed URL");
    *publisher.body.lock().unwrap() = (503, String::new());
    refused(&publisher.url, "one", "503");
    *publisher.body.lock().unwrap() = (200, "<html/>".into());
    refused(&publisher.url, "one", "Not an RSS feed");
}

#[test]
fn a_podcast_stored_under_the_address_as_typed_is_found() {
    let publisher = Publisher::new("Show", &[ONE]);
    // `http://127.0.0.1:1234`, which a URL parser writes with a slash at the end.
    let typed = publisher.url.strip_suffix("/feed").unwrap();
    let library = with_episodes();
    sql(
        &library,
        &format!("UPDATE subscription SET feed_url = '{typed}'"),
    );
    library
        .bring_standalone_episode(typed.into(), "one".into())
        .unwrap();
    let podcasts = "SELECT id FROM subscription WHERE unsubscribed_at IS NULL";
    assert_eq!(rows(&library, podcasts).len(), 1);
    assert_eq!(rows(&library, "SELECT id FROM subscription").len(), 1);
}

/// Runs `meanwhile` after the publisher was asked and before it answers.
fn bring_while(library: &CoreLibrary, meanwhile: impl FnOnce(&str)) -> Result<String, String> {
    let (asked_tx, asked) = channel();
    let (go, go_rx) = channel::<()>();
    let go_rx = Mutex::new(go_rx);
    let origin = serve(move |_| {
        let _ = asked_tx.send(());
        let _ = go_rx.lock().unwrap().recv_timeout(Duration::from_secs(10));
        (200, feed("Late", &[ONE]))
    });
    let url = format!("{origin}/feed");
    thread::scope(|s| {
        let run = s.spawn(|| library.bring_standalone_episode(url.clone(), "one".into()));
        asked.recv_timeout(Duration::from_secs(10)).unwrap();
        // Needs the Library, so it also shows that nothing holds it.
        meanwhile(&url);
        go.send(()).unwrap();
        run.join().unwrap().map_err(|e| e.to_string())
    })
}

#[test]
fn a_late_feed_keeps_what_changed_meanwhile() {
    // Subscribed, read and given settings by another job while this one waited.
    let library = library();
    let mut before = Vec::new();
    let id = bring_while(&library, |url| {
        sql(
            &library,
            &format!(
                "INSERT INTO subscription (id, feed_url, title, title_folded, subscribed_at, played_threshold)
                     VALUES ('pod', '{url}', 'Newer', 'newer', 5, 42);
                 INSERT INTO episode (id, subscription_id, guid, title, title_folded, description,
                     description_folded, published, audio_url)
                     VALUES ('mine', 'pod', 'one', 'Newer one', 'newer one', '', '', 1, 'https://a.test/new.mp3');
                 INSERT INTO feed_poll VALUES ('pod', 9, 0, 'new', NULL);"
            ),
        );
        before = catalogue(&library).to_vec();
    });
    assert_eq!(id.unwrap(), "mine");
    assert_eq!(catalogue(&library).to_vec(), before);

    // Unsubscribed meanwhile: that stands, and the Episode is still brought.
    let library = with_episodes();
    let brought = bring_while(&library, |url| {
        sql(
            &library,
            &format!("UPDATE subscription SET feed_url = '{url}', unsubscribed_at = 7"),
        );
    });
    assert_eq!(media(&library, &brought.unwrap())[3], json!(ONE.audio));
    let left = "SELECT id FROM subscription WHERE unsubscribed_at = 7 AND title = 'Late'";
    assert_eq!(rows(&library, left).len(), 1);
}

const INTERVAL: &str = r#"{"_tag":"SetFeedRefreshInterval","minutes":60}"#;

fn needs(minimum: Option<i64>, server: Option<i64>) -> CoreFfiError {
    CoreFfiError::ServerTooOld {
        minimum_version: minimum,
        server_version: server,
        detail: "Update the PodList server to keep syncing".into(),
    }
}

fn same(error: &CoreFfiError, expected: &CoreFfiError) {
    assert_eq!(format!("{error:?}"), format!("{expected:?}"));
}

#[test]
fn an_edit_the_server_is_too_old_for_says_so_and_is_not_recorded() {
    // Version 4 stands for a server that never said.
    for (known, version) in [(None, 4), (Some("7"), 7)] {
        let library = library();
        if let Some(known) = known {
            library
                .set_meta("serverProtocolVersion".into(), known.into())
                .unwrap();
        }
        let before = (library.load_state_json().unwrap(), catalogue(&library));
        let edits = || {
            vec![CoreEdit {
                change_json: INTERVAL.into(),
                id: None,
                at: None,
            }]
        };
        let expected = needs(Some(8), Some(version));
        let refused = [
            library
                .record_edit_json("phone".into(), INTERVAL.into(), 5, false)
                .unwrap_err(),
            library
                .record_edits("phone".into(), edits(), 5, false)
                .unwrap_err(),
            library
                .undo_edits("phone".into(), edits(), 5, false)
                .unwrap_err(),
        ];
        for error in &refused {
            same(error, &expected);
            assert_eq!(
                error.to_string(),
                "Update the PodList server to keep syncing"
            );
        }
        let after = (library.load_state_json().unwrap(), catalogue(&library));
        assert_eq!(after, before);
        assert!(rows(&library, "SELECT * FROM outbox").is_empty());

        // No server, or one that is new enough.
        library
            .set_meta("serverProtocolVersion".into(), "8".into())
            .unwrap();
        library
            .record_edits("phone".into(), edits(), 5, false)
            .unwrap();
        // Any other refusal has only a text.
        let broken = library.record_edit_json("phone".into(), "{}".into(), 5, false);
        assert!(matches!(broken, Err(CoreFfiError::Message { .. })));
    }
}

/// A home server at `version` that answers the push and the pull as given.
fn home(version: i64, push: Answer, pull: Answer) -> String {
    serve(move |path| {
        let ok = |body: Value| (200, body.to_string());
        match path.split('?').next().unwrap() {
            "/api/health" => ok(json!({ "status": "ok", "protocolVersion": version })),
            "/api/sync/push" => push.clone(),
            "/api/sync/pull" => pull.clone(),
            "/api/library/changes" => {
                ok(json!({ "cursor": 0, "more": false, "episodes": [], "subscriptions": [] }))
            }
            _ => (404, String::new()),
        }
    })
}

struct Quiet;
impl CoreSyncListener for Quiet {
    fn progressed(&self, _: CoreSyncProgress) {}
}

/// Both ways to sync, on a Library with an edit in its queue that needs version 8.
fn sync_with(origin: &str) -> (CoreFfiError, CoreReadFailure) {
    let library = library();
    for (key, value) in [("serverProtocolVersion", "12"), ("registered", "true")] {
        library.set_meta(key.into(), value.into()).unwrap();
    }
    library
        .record_edit_json("phone".into(), INTERVAL.into(), 5, false)
        .unwrap();
    let thrown = library
        .sync_server(origin.into(), "Phone".into(), true)
        .unwrap_err();
    let server = CoreBrowserServer {
        origin: origin.into(),
        user_agent: "PodList Test".into(),
        allow_insecure_localhost: true,
    };
    let end = library
        .sync_in_pages(
            server,
            "Phone".into(),
            "android".into(),
            CoreCancelToken::new(),
            Box::new(Quiet),
        )
        .unwrap();
    // The edit waits for whichever side is updated.
    assert_eq!(rows(&library, "SELECT * FROM outbox").len(), 1);
    let CoreSyncEnd::Failed { failure } = end else {
        panic!("{end:?}")
    };
    (thrown, failure)
}

#[test]
fn a_sync_tells_an_old_server_from_an_old_app() {
    let accepted = || (200, json!({ "cursor": 1, "accepted": 1 }).to_string());
    let nothing = || {
        let page = json!({ "cursor": 1, "snapshot": null, "operations": [] });
        (200, page.to_string())
    };
    let server = |minimum, version| {
        let detail = "Update the PodList server to keep syncing".into();
        let failure = CoreReadFailure::ServerTooOld {
            minimum_version: minimum,
            server_version: version,
            detail,
        };
        (needs(minimum, version), failure)
    };
    let app = |minimum_version| {
        let detail = String::from("Update PodList to keep syncing");
        (
            CoreFfiError::UpdateRequired {
                minimum_version,
                detail: detail.clone(),
            },
            CoreReadFailure::UpdateRequired {
                minimum_version,
                detail,
            },
        )
    };
    let refusal = |status, body: Value| (status, body.to_string());
    let unsupported = |body: Value| home(12, refusal(422, body), nothing());
    let too_new = |status, body: Value| home(12, accepted(), refusal(status, body));
    let future = json!({ "cursor": 3, "snapshot": null, "operations": [{ "id": "f",
        "deviceId": "o", "sequence": 1, "recordedAt": 1, "change": { "_tag": "FutureOperation" } }] });
    for (case, origin, expected) in [
        (
            "an old server",
            home(7, accepted(), nothing()),
            server(Some(8), Some(7)),
        ),
        (
            "a server that refuses the edit",
            unsupported(json!({ "_tag": "UnsupportedOperation", "serverProtocolVersion": 7 })),
            server(None, Some(7)),
        ),
        (
            "a server that doesn't say its version",
            unsupported(json!({ "_tag": "UnsupportedOperation" })),
            server(None, None),
        ),
        (
            "a server that needs a newer app",
            too_new(
                426,
                json!({ "_tag": "UpdateRequired", "minimumProtocolVersion": 13 }),
            ),
            app(Some(13)),
        ),
        (
            "a newer app of an unknown version",
            too_new(426, json!({ "_tag": "UpdateRequired" })),
            app(None),
        ),
        (
            "an edit this app doesn't know",
            too_new(200, future),
            app(Some(PROTOCOL_VERSION + 1)),
        ),
    ] {
        let (thrown, failure) = sync_with(&origin);
        assert_eq!(failure, expected.1, "{case}");
        assert_eq!(format!("{thrown:?}"), format!("{:?}", expected.0), "{case}");
    }
    // Neither side is too old.
    let (thrown, failure) = sync_with(&home(12, refusal(503, json!({})), nothing()));
    assert_eq!(failure, CoreReadFailure::Refused { status: 503 });
    assert!(matches!(thrown, CoreFfiError::Message { .. }));
}
