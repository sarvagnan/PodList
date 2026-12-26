//! Chapters and pictures inside audio: looked up when an Episode plays, streamed or downloaded.
#![cfg(feature = "desktop")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::id3_chapters::{WHOLE_TAGS_SINCE, picture_in_audio};
use podlist_core::domain::types::{
    Artwork, Chapter, Entry, Episode, PlaybackSettings, Playlist, State, Subscription,
};
use podlist_core::session::{Command, Event, RustSession, SessionBackend, SessionConfig};
use podlist_core::storage::LocalDatabase;
use podlist_core::sync::{SyncError, SyncTransport, fetch_artwork_png, look_up_chapters};
use std::io::{BufRead, BufReader, Cursor, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

fn frame(id: &str, body: &[u8]) -> Vec<u8> {
    let size = (body.len() as u32).to_be_bytes();
    [id.as_bytes(), &size, &[0, 0], body].concat()
}

/// A picture that doesn't compress, so that a few of them make a tag of more than 512 KB.
fn picture(side: u32, shade: u8) -> Vec<u8> {
    let mut noise = u32::from(shade) + 1;
    let image = image::RgbImage::from_fn(side, side, |_, _| {
        noise = noise.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        image::Rgb([(noise >> 16) as u8, (noise >> 8) as u8, shade])
    });
    let mut out = Vec::new();
    image::DynamicImage::ImageRgb8(image)
        .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

fn apic(kind: u8, image: &[u8]) -> Vec<u8> {
    frame("APIC", &[b"\0image/png\0", &[kind, 0][..], image].concat())
}

/// Ten chapters, every third with a picture, and a cover after them. Then silence as WAV.
fn audio() -> Vec<u8> {
    let mut frames = Vec::new();
    for n in 0..10_u32 {
        let mut body = b"c\0".to_vec();
        body.extend((n * 2_000).to_be_bytes());
        body.extend([255; 12]);
        body.extend(frame("TIT2", format!("\x03Part {n}").as_bytes()));
        if n % 3 == 0 {
            body.extend(apic(0, &picture(400, n as u8)));
        }
        frames.extend(frame("CHAP", &body));
    }
    frames.extend(apic(3, &picture(640, 200)));
    let n = frames.len() as u32;
    let mut out = b"ID3\x03\0\0".to_vec();
    out.extend([n >> 21, n >> 14, n >> 7, n].map(|b| (b & 0x7f) as u8));
    out.extend(frames);
    let data = 8_000 * 20 * 2_u32;
    out.extend(b"RIFF");
    out.extend((36 + data).to_le_bytes());
    out.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    out.extend(8_000_u32.to_le_bytes());
    out.extend(16_000_u32.to_le_bytes());
    out.extend(b"\x02\0\x10\0data");
    out.extend(data.to_le_bytes());
    out.resize(out.len() + data as usize, 0);
    out
}

/// `/e.wav` is [`audio`], `/plain.wav` the same from a host that ignores ranges, `/cut.wav` ends
/// inside the tag. Everything else is missing.
struct Host {
    base: String,
    seen: Arc<Mutex<Vec<String>>>,
}

impl Host {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::<Mutex<Vec<String>>>::default();
        let (heard, body) = (seen.clone(), Arc::new(audio()));
        thread::spawn(move || {
            for stream in listener.incoming() {
                let (heard, body) = (heard.clone(), body.clone());
                thread::spawn(move || answer(stream.unwrap(), &heard, &body));
            }
        });
        Self { base, seen }
    }

    fn url(&self, name: &str) -> String {
        format!("{}/{name}", self.base)
    }

    fn requests(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
}

fn answer(mut stream: TcpStream, seen: &Mutex<Vec<String>>, body: &[u8]) {
    let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
    let Some(Ok(first)) = lines.next() else {
        return;
    };
    let path = first.split(' ').nth(1).unwrap().to_owned();
    let mut range = None;
    while let Some(Ok(line)) = lines.next()
        && !line.is_empty()
    {
        if let Some(value) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
            let (from, to) = value.split_once('-').unwrap();
            range = Some((from.parse().unwrap(), to.parse().unwrap_or(usize::MAX - 1)));
        }
    }
    seen.lock().unwrap().push(path.clone());
    let body = match path.as_str() {
        "/e.wav" => body,
        "/plain.wav" => {
            range = None;
            body
        }
        "/cut.wav" => &body[..600 * 1024],
        _ => {
            let _ = write!(
                stream,
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            return;
        }
    };
    let (from, to): (usize, usize) = range.unwrap_or((0, usize::MAX - 1));
    let to = (to + 1).min(body.len());
    let status = if range.is_some() {
        "206 Partial Content"
    } else {
        "200 OK"
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Range: bytes {from}-{}/{}\r\nContent-Length: {}\r\nETag: \"1\"\r\nConnection: close\r\n\r\n",
        to - 1,
        body.len(),
        to - from
    );
    // The reader may have all it needs.
    let _ = stream.write_all(&body[from..to]);
}

fn library(db: &mut LocalDatabase, audio_url: &str) {
    db.upsert_subscriptions(&[Subscription {
        id: "pod".into(),
        feed_url: "https://example.test/feed".into(),
        website_url: None,
        title: "Podcast".into(),
        author: None,
        description: None,
        artwork: None,
        subscribed_at: 0,
        unsubscribed_at: None,
        played_threshold: None,
        playback_settings: Default::default(),
    }])
    .unwrap();
    db.upsert_episodes(&[episode(audio_url)]).unwrap();
}

fn episode(audio_url: &str) -> Episode {
    Episode {
        id: "e".into(),
        subscription_id: "pod".into(),
        guid: "e".into(),
        title: "Episode".into(),
        description: String::new(),
        published: 0,
        duration: Some(20.0),
        audio_url: audio_url.into(),
        website_url: None,
        artwork: None,
        chapters: Vec::new(),
        audio_updated_at: None,
    }
}

/// A folder of its own, deleted afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("podlist-chapters-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn stored(db: &LocalDatabase) -> Episode {
    db.episode_detail("e").unwrap().unwrap().episode
}

struct Server {
    answer: Result<String, SyncError>,
    asked: Mutex<Vec<String>>,
}

impl SyncTransport for Server {
    fn request(&self, method: &str, path: &str, _: Option<&str>) -> Result<String, SyncError> {
        self.asked.lock().unwrap().push(format!("{method} {path}"));
        match &self.answer {
            Ok(answer) => Ok(answer.clone()),
            Err(_) => Err(SyncError::HttpStatus(502)),
        }
    }
}

#[test]
fn one_request_finds_every_chapter_and_picture() {
    let host = Host::new();
    for name in ["e.wav", "plain.wav"] {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        let url = host.url(name);
        library(&mut db, &url);
        // What the last version saved of the same tag.
        let part = [Chapter {
            start: 0.0,
            title: "Part 0".into(),
            artwork: None,
            url: None,
        }];
        let before = Some(WHOLE_TAGS_SINCE - 1);
        db.save_fetched_chapters("e", &part, None, before, None, &url)
            .unwrap();

        let asked = host.requests();
        assert_eq!(look_up_chapters(&mut db, "e", None, None), Ok(true));
        assert_eq!(host.requests(), asked + 1, "{name}");
        let found = stored(&db);
        assert_eq!(found.chapters.len(), 10, "{name}");
        assert_eq!(found.chapters[9].title, "Part 9");
        let with_picture = found.chapters.iter().filter(|c| c.artwork.is_some());
        assert_eq!(with_picture.count(), 4);

        // Its pictures are shown, whether or not the host knows ranges.
        let cover = found.artwork.clone().unwrap().url;
        assert_eq!(picture_in_audio(&cover).unwrap().0, url);
        let png = fetch_artwork_png(&cover, None, None, None).unwrap();
        assert_eq!(image::load_from_memory(&png).unwrap().width(), 512);
        let chapter = &found.chapters[3].artwork.as_ref().unwrap().url;
        let png = fetch_artwork_png(chapter, None, None, None).unwrap();
        assert_eq!(image::load_from_memory(&png).unwrap().width(), 400);

        // The feed says nothing of them, and doesn't take them away.
        db.upsert_episodes(&[episode(&url)]).unwrap();
        assert_eq!(stored(&db).artwork.unwrap().url, cover);
        assert_eq!(stored(&db).chapters.len(), 10);
        // Its own picture wins.
        let mut fed = episode(&url);
        let own = "https://example.test/own.jpg";
        fed.artwork = Some(Artwork { url: own.into() });
        db.upsert_episodes(&[fed]).unwrap();
        assert_eq!(stored(&db).artwork.unwrap().url, own);
        // Other audio has neither.
        db.upsert_episodes(&[episode(&host.url("other.wav"))])
            .unwrap();
        assert_eq!(stored(&db).artwork, None);
        assert_eq!(stored(&db).chapters, []);
    }
}

#[test]
fn what_could_not_be_read_is_asked_for_again() {
    let host = Host::new();
    for name in ["cut.wav", "missing.wav"] {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        library(&mut db, &host.url(name));
        look_up_chapters(&mut db, "e", None, None).unwrap_err();
        assert_eq!(db.chapter_lookup("e").unwrap().unwrap().fetched_at, None);
    }
}

#[test]
fn a_connected_device_asks_its_server_and_a_download_answers_for_itself() {
    let host = Host::new();
    let url = host.url("e.wav");
    let failing = Server {
        answer: Err(SyncError::HttpStatus(502)),
        asked: Mutex::default(),
    };
    let mut db = LocalDatabase::open_in_memory().unwrap();
    library(&mut db, &url);
    look_up_chapters(&mut db, "e", Some(&failing), None).unwrap_err();
    assert_eq!(db.chapter_lookup("e").unwrap().unwrap().fetched_at, None);

    let server = Server {
        answer: Ok(r#"[{"start":0,"title":"Start","artwork":null,"url":null}]"#.into()),
        asked: Mutex::default(),
    };
    look_up_chapters(&mut db, "e", Some(&server), None).unwrap();
    assert_eq!(stored(&db).chapters[0].title, "Start");
    assert_eq!(
        *server.asked.lock().unwrap(),
        ["GET /api/episodes/e/chapters"]
    );

    // With the file there, nobody is asked.
    let mut db = LocalDatabase::open_in_memory().unwrap();
    library(&mut db, &url);
    let folder = Folder::new();
    let file = folder.0.join("e.audio");
    std::fs::write(&file, audio()).unwrap();
    look_up_chapters(&mut db, "e", Some(&failing), Some(&file)).unwrap();
    let found = stored(&db);
    assert_eq!(found.chapters.len(), 10);
    let cover = found.artwork.unwrap().url;
    assert!(fetch_artwork_png(&cover, None, None, Some(&file)).is_some());
    assert_eq!(failing.asked.lock().unwrap().len(), 1);
    assert_eq!(host.requests(), 0);
}

#[test]
fn a_download_answers_after_the_server_had_none() {
    let mut db = LocalDatabase::open_in_memory().unwrap();
    library(&mut db, "https://example.test/e.wav");
    let server = Server {
        answer: Ok("[]".into()),
        asked: Mutex::default(),
    };
    let folder = Folder::new();
    let (file, plain) = (folder.0.join("e.audio"), folder.0.join("plain.audio"));
    std::fs::write(&file, audio()).unwrap();
    std::fs::write(&plain, b"RIFF").unwrap();
    let saved = [None, None, Some(&plain), Some(&file), Some(&file)]
        .map(|f| look_up_chapters(&mut db, "e", Some(&server), f.map(|f| f.as_path())).unwrap());
    assert_eq!(saved, [true, false, false, true, false]);
    assert_eq!(stored(&db).chapters.len(), 10);
    assert_eq!(server.asked.lock().unwrap().len(), 1);
}

#[test]
fn a_stream_shows_its_chapters_and_cover_once_it_plays() {
    let host = Host::new();
    let dir = Folder::new();
    let base = dir.0.join("standalone");
    std::fs::create_dir_all(&base).unwrap();
    let mut db = LocalDatabase::open(base.join("library.sqlite")).unwrap();
    library(&mut db, &host.url("e.wav"));
    let mut state = State::initial(PlaybackSettings::default());
    state.playlists.push(Playlist {
        id: "q".into(),
        name: "Commute".into(),
        is_default: false,
        clear_on_played: false,
        entries: vec![Entry {
            episode_id: "e".into(),
            position: 0.0,
            position_at: 1,
        }],
        cursor: Some("e".into()),
        history: Vec::new(),
        timeline: Vec::new(),
        edits: None,
    });
    db.save_state(&state).unwrap();
    drop(db);

    let session = RustSession::open_with_config(SessionConfig {
        data_dir: Some(dir.0.clone()),
        muted: true,
        mcp_enabled: Some(false),
        cli_enabled: Some(false),
        use_memory_secrets: true,
    });
    let send = |action: &str, id: &str, value: &str| {
        session.backend.send(Command::new(action, id, value, 0.0));
    };
    send("start", "", "");
    send("standalone", "", "");
    send("play", "e", "q");
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        assert!(Instant::now() < deadline, "no chapters came");
        if let Ok(Event::Player(player)) = session.events.try_recv() {
            assert_eq!(player.error, "");
            if player.chapter_list.len() == 10 && picture_in_audio(&player.art).is_some() {
                assert!(!player.chapter_list[3].art.is_empty());
                break;
            }
        } else {
            thread::sleep(Duration::from_millis(5));
        }
    }
    send("quit", "", "");
    session.closed.recv_blocking().unwrap();
}
