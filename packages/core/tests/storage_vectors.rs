#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use podlist_core::domain::types::{Episode, PlaybackSettings, State, Subscription, View};
use podlist_core::domain::view_query::ViewQueryInput;
use podlist_core::storage::{
    ArtworkCache, BLOCK_SIZE, BatchSelection, DownloadFiles, DownloadRecord, EpisodeListQuery,
    EpisodeOrder, LocalDatabase, plain_show_notes, schema,
};
use rusqlite::Connection;
use serde::Deserialize;
use std::fs;
use std::path::PathBuf;

fn protocol_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../domain/protocol")
}

fn read_json<T: for<'de> Deserialize<'de>>(relative: &str) -> T {
    let path = protocol_dir().join(relative);
    let raw = fs::read_to_string(&path).unwrap();
    serde_json::from_str(&raw).unwrap()
}

#[test]
fn all_views_vectors_match_sqlite_with_and_without_fts5() {
    #[derive(Deserialize)]
    struct ViewCase {
        name: String,
        view: View,
        now: Option<i64>,
        episodes: Option<Vec<Episode>>,
        expected: Vec<String>,
    }
    #[derive(Deserialize)]
    struct ViewsFile {
        now: i64,
        subscriptions: Vec<Subscription>,
        episodes: Vec<Episode>,
        state: State,
        cases: Vec<ViewCase>,
    }

    let file: ViewsFile = read_json("views.json");
    let mut db = LocalDatabase::open_in_memory().unwrap();
    db.upsert_subscriptions(&file.subscriptions).unwrap();
    db.upsert_episodes(&file.episodes).unwrap();
    db.save_state(&file.state).unwrap();

    // Verify full State round-trip through the shared SQLite tables.
    assert_eq!(db.load_state().unwrap(), file.state);

    assert!(!file.cases.is_empty());
    for case in &file.cases {
        let now = case.now.unwrap_or(file.now);
        let input = ViewQueryInput {
            filter: case.view.filter.clone(),
            sort: case.view.sort,
            limit: case.view.limit,
        };
        let custom_db;
        let active_db = if let Some(custom_eps) = &case.episodes {
            let mut isolated = LocalDatabase::open_in_memory().unwrap();
            isolated.upsert_subscriptions(&file.subscriptions).unwrap();
            isolated.upsert_episodes(custom_eps).unwrap();
            isolated.save_state(&file.state).unwrap();
            custom_db = isolated;
            &custom_db
        } else {
            &db
        };
        let without_fts5 = active_db.query_view_ids(&input, now, false).unwrap();
        assert_eq!(
            without_fts5, case.expected,
            "SQLite LIKE mismatch in view case '{}'",
            case.name
        );
        let with_fts5 = active_db.query_view_ids(&input, now, true).unwrap();
        assert_eq!(
            with_fts5, case.expected,
            "SQLite FTS5 mismatch in view case '{}'",
            case.name
        );
        let count = active_db.query_view_count(&input, now, true).unwrap();
        assert_eq!(
            count as usize,
            case.expected.len(),
            "SQLite count mismatch in view case '{}'",
            case.name
        );
    }
}

#[test]
fn migrations_json_mentions_backfill_and_catalogue_replay() {
    #[derive(Deserialize)]
    struct MentionsSub {
        id: String,
        feed_url: String,
        title: String,
        subscribed_at: i64,
    }
    #[derive(Deserialize)]
    struct MentionsEp {
        id: String,
        subscription_id: String,
        guid: String,
        title: String,
        description: String,
        published: i64,
        audio_url: String,
    }
    #[derive(Deserialize)]
    struct ExpectedSub {
        id: String,
        title_folded: String,
    }
    #[derive(Deserialize)]
    struct ExpectedEp {
        id: String,
        title_folded: String,
        description_folded: String,
    }
    #[derive(Deserialize)]
    struct ExpectedMentions {
        subscription: ExpectedSub,
        episode: ExpectedEp,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct MentionsFixture {
        schema_version: i64,
        subscription: MentionsSub,
        episode: MentionsEp,
        expected: ExpectedMentions,
    }
    #[derive(Deserialize)]
    struct ReplayPage {
        subscriptions: Vec<Subscription>,
        episodes: Vec<Episode>,
    }
    #[derive(Deserialize)]
    struct ReplayExpected {
        podcast: Option<String>,
        episode: Option<String>,
    }
    #[derive(Deserialize)]
    struct ReplayStep {
        page: ReplayPage,
        expected: ReplayExpected,
    }
    #[derive(Deserialize)]
    struct ReplayInitial {
        subscriptions: Vec<Subscription>,
        episodes: Vec<Episode>,
    }
    #[derive(Deserialize)]
    struct CatalogueReplay {
        initial: ReplayInitial,
        steps: Vec<ReplayStep>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct File {
        mentions: MentionsFixture,
        catalogue_replay: CatalogueReplay,
    }

    let file: File = read_json("migrations.json");

    // 1. Upgrade from schema v3 -> v4 and verify folded text backfill.
    let mut conn = Connection::open_in_memory().unwrap();
    schema::migrate_shared_up_to(&mut conn, file.mentions.schema_version).unwrap();
    conn.execute(
        "INSERT INTO subscription (id, feed_url, title, subscribed_at) VALUES (?, ?, ?, ?)",
        rusqlite::params![
            file.mentions.subscription.id,
            file.mentions.subscription.feed_url,
            file.mentions.subscription.title,
            file.mentions.subscription.subscribed_at,
        ],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO episode (id, subscription_id, guid, title, description, published, audio_url)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        rusqlite::params![
            file.mentions.episode.id,
            file.mentions.episode.subscription_id,
            file.mentions.episode.guid,
            file.mentions.episode.title,
            file.mentions.episode.description,
            file.mentions.episode.published,
            file.mentions.episode.audio_url,
        ],
    )
    .unwrap();

    let db = LocalDatabase::from_connection(conn).unwrap();
    let sub_folded: String = db
        .connection()
        .query_row(
            "SELECT title_folded FROM subscription WHERE id = ?",
            [&file.mentions.expected.subscription.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(sub_folded, file.mentions.expected.subscription.title_folded);

    let (ep_title_folded, ep_desc_folded): (String, String) = db
        .connection()
        .query_row(
            "SELECT title_folded, description_folded FROM episode WHERE id = ?",
            [&file.mentions.expected.episode.id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(ep_title_folded, file.mentions.expected.episode.title_folded);
    assert_eq!(
        ep_desc_folded,
        file.mentions.expected.episode.description_folded
    );

    // 2. Catalogue replay preserves websiteUrl across pages.
    let mut replay_db = LocalDatabase::open_in_memory().unwrap();
    replay_db
        .upsert_subscriptions(&file.catalogue_replay.initial.subscriptions)
        .unwrap();
    replay_db
        .upsert_episodes(&file.catalogue_replay.initial.episodes)
        .unwrap();
    for step in file.catalogue_replay.steps {
        replay_db
            .upsert_subscriptions(&step.page.subscriptions)
            .unwrap();
        replay_db.upsert_episodes(&step.page.episodes).unwrap();
        let sub = replay_db.list_subscriptions(true).unwrap();
        assert_eq!(sub[0].website_url_str(), step.expected.podcast.as_deref());
        let detail = replay_db.episode_detail("fold-ep").unwrap().unwrap();
        assert_eq!(
            detail.episode.website_url_str(),
            step.expected.episode.as_deref()
        );
    }
}

#[test]
fn episode_order_paging_and_batch_selection_over_500_rows() {
    let mut db = LocalDatabase::open_in_memory().unwrap();
    db.upsert_subscriptions(&[Subscription {
        id: "pod-1".into(),
        feed_url: "https://example.test/feed".into(),
        website_url: None,
        title: "Long Podcast".into(),
        author: None,
        description: None,
        artwork: None,
        subscribed_at: 0,
        unsubscribed_at: None,
        played_threshold: None,
        playback_settings: Default::default(),
    }])
    .unwrap();

    let episodes: Vec<Episode> = (0..500)
        .map(|i| Episode {
            id: format!("ep-{i:03}"),
            subscription_id: "pod-1".into(),
            guid: format!("guid-{i:03}"),
            title: format!("Long Episode {:03}", i + 1),
            description: format!("<p>Notes for <b>{:03}</b></p>", i + 1),
            published: 1_000_000 - i as i64,
            duration: Some(120.0),
            audio_url: format!("https://example.test/{i:03}.mp3"),
            website_url: None,
            artwork: None,
            chapters: Vec::new(),
            audio_updated_at: None,
        })
        .collect();
    db.upsert_episodes(&episodes).unwrap();
    db.save_state(&State::initial(PlaybackSettings::default()))
        .unwrap();

    let order = EpisodeOrder::build(
        &db,
        EpisodeListQuery::Search {
            query: String::new(),
        },
        7,
    )
    .unwrap();
    assert_eq!(order.count(), 500);
    assert_eq!(order.index_of("ep-250", 0), 250);

    let block0 = order.rows(&db, 0).unwrap().unwrap();
    assert_eq!(block0.len(), BLOCK_SIZE);
    assert_eq!(block0[0].id, "ep-000");

    let last_block = order.rows(&db, 448).unwrap().unwrap();
    assert_eq!(last_block.len(), 52);
    assert_eq!(last_block.last().unwrap().id, "ep-499");

    let batch = BatchSelection {
        generation: 7,
        ranges: vec![[0, 2], [498, 500]],
        target: String::new(),
        boundary: None,
    };
    let resolved = order.resolve_batch(&batch).unwrap();
    assert_eq!(resolved, vec!["ep-000", "ep-001", "ep-498", "ep-499"]);

    // Stale generation is safely rejected.
    let stale = BatchSelection {
        generation: 6,
        ranges: vec![[0, 1]],
        target: String::new(),
        boundary: None,
    };
    assert!(order.resolve_batch(&stale).is_none());

    // Download record + file store + artwork cache + plain show notes.
    db.record_download(&DownloadRecord {
        episode_id: "ep-000".into(),
        manual: true,
        bytes: 1234,
        saved_at: 99,
    })
    .unwrap();
    assert_eq!(db.list_downloads().unwrap().len(), 1);

    let tmp = std::env::temp_dir().join("podlist-core-storage-test");
    let _ = fs::remove_dir_all(&tmp);
    let art = ArtworkCache::new(tmp.join("art")).unwrap();
    art.write("https://example.test/cover.png", b"png-bytes")
        .unwrap();
    assert_eq!(
        art.read("https://example.test/cover.png").as_deref(),
        Some(b"png-bytes".as_slice())
    );
    let files = DownloadFiles::new(tmp.join("dl")).unwrap();
    files.write("ep-000", b"mp3-bytes").unwrap();
    assert!(files.exists("ep-000"));
    files.remove("ep-000").unwrap();
    assert!(!files.exists("ep-000"));
    let _ = fs::remove_dir_all(&tmp);

    assert_eq!(
        plain_show_notes("<p>Hello &amp; <b>world</b></p><ul><li>Item 1</li></ul>"),
        "Hello & world\n• Item 1"
    );
}

#[test]
fn interrupted_index_keeps_pending_changes_searchable() {
    #[derive(Deserialize)]
    struct Catalogue {
        subscriptions: Vec<Subscription>,
        episodes: Vec<Episode>,
    }
    let mut data: Catalogue = read_json("views.json");
    let mut db = LocalDatabase::open_in_memory().unwrap();
    db.upsert_subscriptions(&data.subscriptions).unwrap();
    db.set_meta("deferSearch", "1").unwrap();
    db.upsert_episodes(&data.episodes).unwrap();
    db.delete_meta("deferSearch").unwrap();
    let (first, rest) = data.episodes.split_first_mut().unwrap();
    first.description = "sapphire-telescope".into();
    db.upsert_episodes(std::slice::from_ref(first)).unwrap();
    let search = EpisodeListQuery::Search {
        query: "sapphire".into(),
    };
    assert_eq!(
        db.list_episode_ids(&search).unwrap(),
        std::slice::from_ref(&first.id)
    );
    db.connection()
        .execute("DELETE FROM episode WHERE id = ?", [&rest[0].id])
        .unwrap();
    assert_eq!(db.index_pending_episodes(1).unwrap(), 1);
    assert_eq!(
        db.list_episode_ids(&search).unwrap(),
        std::slice::from_ref(&first.id)
    );
    first.description = "chrysanthemum".into();
    db.upsert_episodes(std::slice::from_ref(first)).unwrap();
    assert!(db.list_episode_ids(&search).unwrap().is_empty());
    assert_eq!(
        db.index_pending_episodes(500).unwrap(),
        data.episodes.len() - 2
    );
    assert_eq!(db.index_pending_episodes(500).unwrap(), 0);
    db.connection()
        .execute_batch(
            "INSERT INTO episode_search(episode_search,rank) VALUES ('integrity-check',1)",
        )
        .unwrap();
}
