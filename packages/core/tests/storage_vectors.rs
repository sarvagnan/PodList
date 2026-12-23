#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use podlist_core::domain::types::{
    Entry, Episode, EpisodeState, PlaybackSettings, State, Subscription, View,
};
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
        let recent = active_db.recent_search_ids(&input, now, 2).unwrap();
        if input.filter.text.is_some()
            && input.sort == podlist_core::domain::types::ViewSort::PublishedDesc
        {
            assert_eq!(
                recent,
                &case.expected[..case.expected.len().min(2)],
                "{}",
                case.name
            );
        } else {
            assert!(recent.is_empty(), "{}", case.name);
        }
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
fn initial_catalogue_keeps_only_two_covering_indexes_and_sorts_ties() {
    use podlist_core::domain::types::ViewSort::*;
    use podlist_core::domain::view_query::{CompileOptions, compile_ids};
    let db = LocalDatabase::open_in_memory().unwrap();
    let conn = db.connection();
    // Exclude the primary key and (subscription_id, guid) uniqueness constraints.
    let indexes: i64 = conn
        .query_row(
            "SELECT count(*) FROM pragma_index_list('episode') WHERE origin='c'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(indexes, 2);
    conn.execute_batch("INSERT INTO subscription(id,feed_url,title,subscribed_at) VALUES ('s','url','pod',0);
        INSERT INTO episode(id,subscription_id,guid,title,description,published,duration,audio_url) VALUES
          ('z','s','z','','',1,10,''),
          ('a','s','a','','',1,10,''),
          ('b','s','b','','',2,NULL,''),
          ('c','s','c','','',3,5,'');").unwrap();
    for (sort, expected) in [
        (PublishedDesc, ["c", "b", "a", "z"]),
        (PublishedAsc, ["a", "z", "b", "c"]),
        (DurationAsc, ["c", "a", "z", "b"]),
        (DurationDesc, ["a", "z", "c", "b"]),
    ] {
        let input = ViewQueryInput {
            sort,
            filter: Default::default(),
            limit: None,
        };
        let sql = compile_ids(
            &input,
            0,
            &CompileOptions {
                all_subscribed: true,
                use_fts5: true,
            },
        );
        let plan: String = conn
            .query_row(&format!("EXPLAIN QUERY PLAN {}", sql.sql), [], |r| r.get(3))
            .unwrap();
        assert!(plan.contains("COVERING INDEX"), "{sort:?}: {plan}");
        assert_eq!(db.query_view_ids(&input, 0, true).unwrap(), expected);
        assert_eq!(
            db.query_view_ids(
                &ViewQueryInput {
                    limit: Some(2),
                    ..input
                },
                0,
                true
            )
            .unwrap(),
            &expected[..2]
        );
    }
}

#[test]
fn sidebar_totals_follow_episode_writes_and_rollback() {
    let mut conn = Connection::open_in_memory().unwrap();
    schema::migrate_shared_up_to(&mut conn, i64::MAX).unwrap();
    conn.execute_batch(
        "INSERT INTO subscription(id,feed_url,title,subscribed_at) VALUES ('s','url','pod',0), ('t','url2','two',0);
         INSERT INTO episode(id,subscription_id,guid,title,description,published,audio_url)
         VALUES ('a','s','a','','',1,'');",
    ).unwrap();
    schema::migrate_all(&mut conn).unwrap();
    let verify = || {
        let mismatch: bool = conn.query_row(
            "WITH expected AS (SELECT subscription_id, count(*) FROM episode GROUP BY subscription_id)
             SELECT EXISTS(SELECT * FROM expected EXCEPT SELECT * FROM episode_totals)
                 OR EXISTS(SELECT * FROM episode_totals EXCEPT SELECT * FROM expected)",
            [], |r| r.get(0),
        ).unwrap();
        assert!(!mismatch);
    };
    verify();
    let replay =
        "INSERT INTO episode(id,subscription_id,guid,title,description,published,audio_url)
                   VALUES ('b','s','b','','',2,'')
                   ON CONFLICT(id) DO UPDATE SET subscription_id=excluded.subscription_id;";
    conn.execute_batch(replay).unwrap();
    conn.execute_batch(replay).unwrap();
    verify();
    conn.execute_batch("UPDATE episode SET subscription_id='t' WHERE id='a'")
        .unwrap();
    verify();
    conn.execute_batch("BEGIN; DELETE FROM episode;").unwrap();
    verify();
    conn.execute_batch("ROLLBACK;").unwrap();
    verify();

    // Played state can arrive separately from the catalogue, including
    // records for Episodes that are not yet present on this device.
    let db = LocalDatabase::from_connection(conn).unwrap();
    db.connection()
        .execute_batch(
            "INSERT INTO episode_state(episode_id,played_at)
             VALUES ('a',42), ('b',NULL), ('absent',10);",
        )
        .unwrap();
    let counts = db.count_podcasts().unwrap();
    assert_eq!(counts.len(), 2);
    assert_eq!((counts["s"].episodes, counts["s"].unplayed), (1, 1));
    assert_eq!((counts["t"].episodes, counts["t"].unplayed), (1, 0));
    db.connection()
        .execute_batch("UPDATE episode_state SET played_at=NULL WHERE episode_id='a'")
        .unwrap();
    assert_eq!(db.count_podcasts().unwrap()["t"].unplayed, 1);
}

#[test]
fn existing_catalogue_keeps_its_sort_indexes_on_upgrade() {
    let mut conn = Connection::open_in_memory().unwrap();
    schema::migrate_all(&mut conn).unwrap();
    conn.execute_batch(
        "DELETE FROM _podlist_migrations WHERE scope='portable' AND id=6;
        CREATE INDEX episode_duration_asc ON episode (duration, id, subscription_id, published);
        INSERT INTO subscription(id,feed_url,title,subscribed_at) VALUES ('s','url','pod',0);
        INSERT INTO episode(id,subscription_id,guid,title,description,published,audio_url)
        VALUES ('a','s','a','','',1,'');",
    )
    .unwrap();
    schema::migrate_all(&mut conn).unwrap();
    schema::migrate_all(&mut conn).unwrap();
    let id: String = conn
        .query_row(
            "SELECT id FROM episode INDEXED BY episode_duration_asc",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(id, "a");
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
        all_matches: false,
        generation: 7,
        ranges: vec![[0, 2], [498, 500]],
        target: String::new(),
        boundary: None,
    };
    let resolved = order.resolve_batch(&batch).unwrap();
    assert_eq!(resolved, vec!["ep-000", "ep-001", "ep-498", "ep-499"]);

    // Stale generation is safely rejected.
    let stale = BatchSelection {
        all_matches: false,
        generation: 6,
        ranges: vec![[0, 1]],
        target: String::new(),
        boundary: None,
    };
    assert!(order.resolve_batch(&stale).is_none());

    // The view can finish before an action on its preview reaches the session.
    // A manual range covering every visible match must remain a range.
    let mut search = order.clone();
    search.query = EpisodeListQuery::Search {
        query: "episode".into(),
    };
    let mut preview = BatchSelection {
        ranges: vec![[0, 2]],
        ..batch.clone()
    };
    assert_eq!(search.resolve_batch(&preview).unwrap(), search.ids[..2]);
    preview.all_matches = true;
    assert_eq!(search.resolve_batch(&preview).unwrap(), search.ids);
    assert!(order.resolve_batch(&preview).is_none());
    preview.generation = 6;
    assert!(search.resolve_batch(&preview).is_none());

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
fn compact_search_still_checks_the_complete_word_in_one_field() {
    let db = LocalDatabase::open_in_memory().unwrap();
    db.connection().execute_batch(
        "INSERT INTO subscription(id,feed_url,title,title_folded,subscribed_at)
          VALUES ('s','url','Podcast','podcast',0);
         INSERT INTO episode(id,subscription_id,guid,title,title_folded,description,description_folded,published,audio_url)
          VALUES ('a','s','a','abc','abc','abcdefghi','abcdefghi',1,''),
                 ('b','s','b','abc def','abc def','ghi bcd cde efg fgh','ghi bcd cde efg fgh',2,''),
                 ('c','s','c','other','other','猫犬鳥魚 a\"bcd %_x🍏','猫犬鳥魚 a\"bcd %_x🍏',3,''),
                 ('d','s','d','aaaa','aaaa','internationalization','internationalization',4,'');
         CREATE VIRTUAL TABLE temp.tokens USING fts5vocab(main, episode_search, instance);",
    ).unwrap();
    let hits = |text: &str| {
        db.list_episode_ids(&EpisodeListQuery::Search { query: text.into() })
            .unwrap()
    };
    assert_eq!(hits("abcdefghi"), ["a"]);
    assert_eq!(hits("猫犬鳥魚"), ["c"]);
    assert_eq!(hits("a\"bcd %_x🍏"), ["c"]);
    assert_eq!(hits("podcast abc"), ["b", "a"]);
    assert_eq!(hits("aaaa"), ["d"]);
    assert!(hits("aaaaa").is_empty());
    assert_eq!(hits("internationalization"), ["d"]);
    // The sampled trigrams of this long query omit the last character.
    assert!(hits("internationalizatiox").is_empty());
    // Repeated trigrams, even across both fields, occupy one posting per row.
    let postings: i64 = db
        .connection()
        .query_row("SELECT count(*) FROM tokens WHERE term='abc'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(postings, 2);
}

#[test]
fn existing_search_index_survives_upgrade_without_a_rebuild() {
    let mut conn = Connection::open_in_memory().unwrap();
    schema::migrate_all(&mut conn).unwrap();
    conn.execute_batch(
        "DELETE FROM _podlist_migrations WHERE scope='portable' AND id=8;
         DROP TABLE episode_search;
         CREATE VIRTUAL TABLE episode_search USING fts5(title_folded, description_folded,
             content='episode', content_rowid='rowid', tokenize='trigram');
         INSERT INTO subscription(id,feed_url,title,subscribed_at) VALUES ('s','url','pod',0);
         INSERT INTO episode(id,subscription_id,guid,title,title_folded,description,published,audio_url)
           VALUES ('a','s','a','Astronomy','astronomy','',1,'');",
    ).unwrap();
    let db = LocalDatabase::from_connection(conn).unwrap();
    assert_eq!(
        db.list_episode_ids(&EpisodeListQuery::Search {
            query: "astronomy".into()
        })
        .unwrap(),
        ["a"]
    );
    assert_eq!(
        db.connection()
            .query_row("SELECT count(*) FROM episode_search_docsize", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        1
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

#[test]
fn unsubscribe_hides_episodes_from_lists_but_not_from_the_retained_podcast() {
    #[derive(Deserialize)]
    struct Catalogue {
        subscriptions: Vec<Subscription>,
        episodes: Vec<Episode>,
    }
    let mut data: Catalogue = read_json("views.json");
    let template = data.episodes.remove(0);
    let episodes: Vec<Episode> = [("b", 5), ("a", 5), ("star", 9), ("entry", 1), ("other", 7)]
        .map(|(id, published)| {
            let mut e = template.clone();
            (e.id, e.guid, e.published) = (id.into(), id.into(), published);
            e.subscription_id = if id == "other" { "tech" } else { "sci" }.into();
            e
        })
        .into();
    let mut state = State::initial(PlaybackSettings::default());
    state.episode_states.insert(
        "star".into(),
        EpisodeState {
            episode_id: "star".into(),
            played: None,
            starred: true,
        },
    );
    state.playlists[0].entries.push(Entry {
        episode_id: "entry".into(),
        position: 0.0,
        position_at: 0,
    });
    let mut db = LocalDatabase::open_in_memory().unwrap();
    db.upsert_subscriptions(&data.subscriptions).unwrap();
    db.upsert_episodes(&episodes).unwrap();
    db.save_state(&state).unwrap();

    let podcast = |search: &str| EpisodeListQuery::Podcast {
        subscription_id: "sci".into(),
        search: search.into(),
    };
    let retained = |id: &str| EpisodeListQuery::RetainedPodcast {
        subscription_id: id.into(),
    };
    let all = EpisodeListQuery::Search {
        query: String::new(),
    };
    let everything = ["star", "a", "b", "entry"];
    assert_eq!(db.list_episode_ids(&retained("sci")).unwrap(), everything);
    assert_eq!(db.list_episode_ids(&podcast("")).unwrap(), everything);

    let sub = data.subscriptions.iter_mut().find(|s| s.id == "sci");
    sub.unwrap().unsubscribed_at = Some(1);
    db.upsert_subscriptions(&data.subscriptions).unwrap();
    assert_eq!(db.list_episode_ids(&retained("sci")).unwrap(), everything);
    assert_eq!(
        db.list_episode_ids(&podcast("")).unwrap(),
        ["star", "entry"]
    );
    assert_eq!(
        db.list_episode_ids(&all).unwrap(),
        ["star", "other", "entry"]
    );
    let order = EpisodeOrder::build(&db, retained("sci"), 1).unwrap();
    let rows = order.rows(&db, 0).unwrap().unwrap();
    assert!(rows.iter().map(|r| &r.id).eq(everything) && rows[0].starred);
    assert!(db.list_episode_ids(&retained("none")).unwrap().is_empty());
    // It isn't a View, so nothing can send it to the server.
    assert!(retained("sci").view_input().is_none());
}
