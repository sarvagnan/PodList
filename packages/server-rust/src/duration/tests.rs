use super::*;
use axum::{body::to_bytes, extract::Query};
use reqwest::Client;

const TAG: u64 = 402353;
const TOTAL: u64 = 30055985;

// Same ID3 size, byte count and MPEG frame headers as the durationless
// 48 kHz, 64 kbps feed item. Generate only the requested bytes.
fn fixture(start: u64, end: u64) -> Vec<u8> {
    let mut bytes = vec![0; (end - start + 1) as usize];
    if start == 0 {
        bytes[..4].copy_from_slice(b"ID3\x04");
        for i in 0..4 {
            bytes[9 - i] = (((TAG - 10) >> (i * 7)) & 127) as u8;
        }
    }
    for (i, b) in bytes.iter_mut().enumerate() {
        let n = start + i as u64;
        if n >= TAG {
            *b = [0xff, 0xfb, 0x54, 0xc4]
                .get(((n - TAG) % 192) as usize)
                .copied()
                .unwrap_or(0);
        }
    }
    bytes
}

async fn body(response: Response) -> Value {
    assert_eq!(response.status(), StatusCode::OK);
    serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap()
}

#[tokio::test]
async fn ingestion_to_catalogue_and_web_before_play() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let log = requests.clone();
    let routes = Router::new()
        .route(
            "/feed",
            get(|| async {
                r#"<rss><channel><title>Night Service</title>
        <item><guid>1</guid><title>Train</title><enclosure url="http://publisher.example/train.mp3"
        type="audio/mpeg" length="30055985"/></item></channel></rss>"#
            }),
        )
        .route(
            "/train.mp3",
            get(move |h: HeaderMap| {
                let log = log.clone();
                async move {
                    let (a, b) = header(&h, "range")
                        .strip_prefix("bytes=")
                        .unwrap()
                        .split_once('-')
                        .unwrap();
                    let start = a.parse::<u64>().unwrap();
                    let end = b.parse::<u64>().unwrap().min(TOTAL - 1);
                    log.lock().unwrap().push((start, end));
                    (
                        StatusCode::PARTIAL_CONTENT,
                        [("content-range", format!("bytes {start}-{end}/{TOTAL}"))],
                        fixture(start, end),
                    )
                }
            }),
        );
    let server = tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
    let client = Client::builder()
        .no_proxy()
        .resolve("publisher.example", addr)
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.db");
    let path = path.to_str().unwrap();
    let db = db::open(path).unwrap();
    prepare(&db).unwrap();
    let app = Arc::new(Mutex::new(Server {
        db,
        state: Library::default(),
        data_version: -1,
        paging_key: [0; 32],
        announcements: Default::default(),
        page_total: None,
    }));
    let mut headers = HeaderMap::new();
    headers.insert(VERSION_HEADER, "12".parse().unwrap());
    let response = library::subscribe(
        State(app.clone()),
        headers.clone(),
        Json(json!({"feedUrl":format!("http://{addr}/feed")})),
    )
    .await
    .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let before = cursors(&app.lock().unwrap().db).unwrap();
    assert!(requests.lock().unwrap().is_empty());
    assert!(process(app.clone(), &client).await.unwrap());
    assert_eq!(
        *requests.lock().unwrap(),
        vec![(0, 16383), (TAG, TAG + 16383), (TOTAL - 16384, TOTAL - 1)]
    );
    assert!(!process(app.clone(), &client).await.unwrap());
    let q = serde_json::from_value(json!({"since":before.library})).unwrap();
    let page = body(
        catalogue::changes(
            State(catalogue::Pages::new(path)),
            axum::http::Method::HEAD,
            headers,
            Query(q),
        )
        .await
        .unwrap(),
    )
    .await;
    assert_eq!(page["episodes"].as_array().unwrap().len(), 1);
    let ep = &page["episodes"][0];
    assert_eq!(ep["duration"], 3706.704);
    assert_eq!(
        cursors(&app.lock().unwrap().db).unwrap().state,
        before.state
    );
    let id = ep["id"].as_str().unwrap().to_owned();
    let web = body(
        reads::episode(State(app), axum::extract::Path(id))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(web["duration"], 3706.704);
    let reopened = db::open(path).unwrap();
    prepare(&reopened).unwrap();
    assert!(next(&reopened, now_ms()).unwrap().is_none());
    server.abort();
}

#[test]
fn failed_ranges_back_off_and_stale_results_are_ignored() {
    let db = db::open(":memory:").unwrap();
    prepare(&db).unwrap();
    db.execute_batch("INSERT INTO subscription(id,feed_url,title,title_folded,subscribed_at)
        VALUES ('s','https://example.org/feed','Train','train',1);
        INSERT INTO episode(id,subscription_id,guid,title,title_folded,description,description_folded,published,audio_url)
        VALUES ('old','s','old','old','old','','',1,'a'),
               ('new','s','new','new','new','','',2,'b');").unwrap();
    let now = now_ms();
    let item = next(&db, now).unwrap().unwrap();
    assert_eq!(item.id, "new");
    let cursor = cursors(&db).unwrap().library;
    finish(&db, item, None, now).unwrap();
    assert!(next(&db, now + DAY - 1).unwrap().is_none());
    assert_eq!(cursors(&db).unwrap().library, cursor);
    let stale = next(&db, now + DAY).unwrap().unwrap();
    db.execute("UPDATE episode SET audio_url='c' WHERE id='new'", [])
        .unwrap();
    finish(&db, stale, Some(100.), now).unwrap();
    let pending = next(&db, now).unwrap().unwrap();
    assert_eq!(pending.url, "c");
    db.execute("UPDATE episode SET duration=300 WHERE id='new'", [])
        .unwrap();
    finish(&db, pending, Some(100.), now).unwrap();
    assert_eq!(
        db.query_row("SELECT duration FROM episode WHERE id='new'", [], |r| r
            .get::<_, f64>(0))
            .unwrap(),
        300.
    );
    assert!(next(&db, now).unwrap().is_none());
    db.execute("INSERT INTO entry_index(playlist_id,episode_id,ordinal,position) VALUES('default','old',1,0)",[]).unwrap();
    let pending = next(&db, now).unwrap().unwrap();
    assert_eq!(pending.id, "old");
    db.execute("UPDATE subscription SET unsubscribed_at=3", [])
        .unwrap();
    let cursor = cursors(&db).unwrap().library;
    finish(&db, pending, Some(100.), now).unwrap();
    assert_eq!(cursors(&db).unwrap().library, cursor);
    assert!(next(&db, now).unwrap().is_none());
}

#[test]
fn frame_counts_variable_bitrates_and_inconsistent_samples() {
    let mut bytes = fixture(TAG, TAG + 4095);
    let frame = audio::Frame::parse(&bytes).unwrap();
    assert!(frame.constant(&bytes));
    bytes[192 + 2] = 0x64;
    assert!(!frame.constant(&bytes));
    bytes[21..25].copy_from_slice(b"Xing");
    bytes[25..29].copy_from_slice(&1u32.to_be_bytes());
    bytes[29..33].copy_from_slice(&1000u32.to_be_bytes());
    assert_eq!(frame.frame_seconds(&bytes), Some(24.));
    bytes[21..25].fill(0);
    bytes[36..40].copy_from_slice(b"VBRI");
    bytes[50..54].copy_from_slice(&2000u32.to_be_bytes());
    assert_eq!(frame.frame_seconds(&bytes), Some(48.));
    let mut last = Window {
        start: TOTAL - 16384,
        total: TOTAL,
        bytes: fixture(TOTAL - 16384, TOTAL - 1),
    };
    last.bytes[16384 - 192 + 2] = 0x64;
    assert!(frame.estimate(TAG, &last).is_none());
}

#[test]
fn m4a_skips_media_payload_and_reads_movie_timescale() {
    let mut bytes = vec![0u8; 64];
    bytes[..8].copy_from_slice(b"\0\0\0\x10ftyp");
    bytes[16..24].copy_from_slice(b"\0\x01\0\0mdat");
    assert!(matches!(
        audio::movie(&Window {
            start: 0,
            total: 65616,
            bytes
        }),
        Some(audio::Movie::Next(65552))
    ));
    let mut bytes = vec![0u8; 64];
    bytes[..8].copy_from_slice(b"\0\0\0\x40moov");
    bytes[8..16].copy_from_slice(b"\0\0\0\x38mvhd");
    bytes[28..32].copy_from_slice(&1000u32.to_be_bytes());
    bytes[32..36].copy_from_slice(&60000u32.to_be_bytes());
    assert!(matches!(
        audio::movie(&Window {
            start: 65552,
            total: 65616,
            bytes
        }),
        Some(audio::Movie::Seconds(60.))
    ));
}
