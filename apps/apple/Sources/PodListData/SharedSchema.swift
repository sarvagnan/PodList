// Mirrors Android SharedSchema.kt and the shared Sql.ts migrations. Guarded by tests.
public struct Migration: Sendable {
    public let id: Int
    public let name: String
    public let statements: [String]
}

public enum SharedSchema {
    public static let migrations: [Migration] = [
        Migration(id: 1, name: "library_and_state", statements: [
            "CREATE TABLE subscription (\n        id TEXT PRIMARY KEY,\n        feed_url TEXT NOT NULL UNIQUE,\n        title TEXT NOT NULL,\n        author TEXT,\n        description TEXT,\n        artwork_url TEXT,\n        subscribed_at INTEGER NOT NULL,\n        unsubscribed_at INTEGER,\n        played_threshold REAL,\n        playback_settings TEXT NOT NULL DEFAULT '{}'\n      )",
            "CREATE TABLE episode (\n        id TEXT PRIMARY KEY,\n        subscription_id TEXT NOT NULL REFERENCES subscription (id),\n        guid TEXT NOT NULL,\n        title TEXT NOT NULL,\n        description TEXT NOT NULL,\n        published INTEGER NOT NULL,\n        duration REAL,\n        audio_url TEXT NOT NULL,\n        artwork_url TEXT,\n        chapters TEXT NOT NULL DEFAULT '[]',\n        audio_updated_at INTEGER,\n        UNIQUE (subscription_id, guid)\n      )",
            "CREATE INDEX episode_published ON episode (published DESC)",
            "CREATE INDEX episode_subscription_published ON episode (subscription_id, published DESC)",
            "CREATE TABLE episode_state (\n        episode_id TEXT PRIMARY KEY,\n        played_at INTEGER,\n        played_source TEXT,\n        starred INTEGER NOT NULL DEFAULT 0\n      )",
            "CREATE TABLE entry_index (\n        playlist_id TEXT NOT NULL,\n        episode_id TEXT NOT NULL,\n        ordinal INTEGER NOT NULL,\n        position REAL NOT NULL,\n        PRIMARY KEY (playlist_id, episode_id)\n      )",
            "CREATE INDEX entry_index_episode ON entry_index (episode_id)",
            "CREATE TABLE playlist (id TEXT PRIMARY KEY, doc TEXT NOT NULL)",
            "CREATE TABLE view (id TEXT PRIMARY KEY, doc TEXT NOT NULL)",
            "CREATE TABLE download_rule (\n        subscription_id TEXT NOT NULL,\n        device_id TEXT NOT NULL,\n        mode TEXT NOT NULL,\n        keep_at_most INTEGER,\n        PRIMARY KEY (subscription_id, device_id)\n      )",
            "CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
        ]),
        Migration(id: 2, name: "episode_chapters_source", statements: [
            "ALTER TABLE episode ADD COLUMN chapters_url TEXT",
            "ALTER TABLE episode ADD COLUMN chapters_fetched_at INTEGER",
        ]),
        Migration(id: 3, name: "list_order", statements: [
            "ALTER TABLE playlist ADD COLUMN ordinal INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE view ADD COLUMN ordinal INTEGER NOT NULL DEFAULT 0",
            "UPDATE playlist SET ordinal = CASE WHEN id = 'default' THEN 0\n         ELSE 1 + (SELECT count(*) FROM playlist p WHERE p.id <> 'default' AND p.rowid < playlist.rowid) END",
            "UPDATE view SET ordinal = (SELECT count(*) FROM view v WHERE v.rowid < view.rowid)",
        ]),
        Migration(id: 4, name: "mentions_and_rule_since", statements: [
            "ALTER TABLE subscription ADD COLUMN title_folded TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE episode ADD COLUMN title_folded TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE episode ADD COLUMN description_folded TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE download_rule ADD COLUMN since INTEGER",
        ]),
    ]
    public static let clientMigrations: [Migration] = [
        Migration(id: 1, name: "outbox", statements: [
            "CREATE TABLE outbox (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE, operation TEXT NOT NULL)",
            "CREATE TABLE sync_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
        ]),
        Migration(id: 2, name: "download", statements: [
            "CREATE TABLE download (episode_id TEXT PRIMARY KEY, manual INTEGER NOT NULL, bytes INTEGER NOT NULL, saved_at INTEGER NOT NULL)",
        ]),
    ]
    public static let platformMigrations: [Migration] = [
        Migration(id: 1, name: "publisher_links", statements: [
            "ALTER TABLE subscription ADD COLUMN website_url TEXT",
            "ALTER TABLE episode ADD COLUMN website_url TEXT",
        ]),
    ]
    // StateRules moves an updated Download Rule to the end. Preserve that order
    // independently of the row's physical position when updating it in place.
    static let appleMigrations: [Migration] = platformMigrations + [
        Migration(id: 2, name: "download_rule_order", statements: [
            "ALTER TABLE download_rule ADD COLUMN ordinal INTEGER NOT NULL DEFAULT 0",
            """
            WITH ranked AS (
                SELECT rowid AS id, row_number() OVER (ORDER BY rowid) - 1 AS ordinal FROM download_rule
            )
            UPDATE download_rule SET ordinal = (SELECT ordinal FROM ranked WHERE ranked.id = download_rule.rowid)
            """,
        ]),
        Migration(id: 3, name: "episode_list_indexes_and_search", statements: [
            "DROP INDEX episode_published",
            "DROP INDEX episode_subscription_published",
            "CREATE INDEX episode_published ON episode (published DESC, id, subscription_id, duration)",
            "CREATE INDEX episode_published_asc ON episode (published, id, subscription_id, duration)",
            "CREATE INDEX episode_subscription_published ON episode (subscription_id, published DESC, id, duration)",
            "CREATE INDEX episode_subscription_published_asc ON episode (subscription_id, published, id, duration)",
            "CREATE INDEX episode_duration_asc ON episode (duration, id, subscription_id, published)",
            "CREATE INDEX episode_duration_desc ON episode (duration DESC, id, subscription_id, published)",
            "CREATE INDEX episode_starred ON episode_state (episode_id) WHERE starred = 1",
            "CREATE INDEX entry_in_progress ON entry_index (episode_id) WHERE position > 0",
            "CREATE INDEX entry_playlist_ordinal ON entry_index (playlist_id, ordinal, episode_id, position)",
            // The shared UNIQUE (subscription_id, guid) already supplies the lookup index.
            """
            CREATE TABLE episode_notes (
                search_id INTEGER PRIMARY KEY,
                episode_id TEXT NOT NULL UNIQUE REFERENCES episode(id) ON DELETE CASCADE,
                title_folded TEXT NOT NULL,
                description TEXT NOT NULL,
                description_folded TEXT NOT NULL
            )
            """,
            """
            INSERT INTO episode_notes (episode_id, title_folded, description, description_folded)
            SELECT id, title_folded, description, description_folded FROM episode ORDER BY rowid
            """,
            // A previous Mac build still reads these columns. Keep the base rows small.
            "UPDATE episode SET description = '', description_folded = ''",
            // Episode notes are indexed by the deferred worker after migration 7.
            """
            CREATE VIRTUAL TABLE subscription_search USING fts5(
                title_folded, content='subscription', tokenize='trigram', detail=none, columnsize=0
            )
            """,
            "INSERT INTO subscription_search (subscription_search) VALUES ('rebuild')",
            """
            CREATE TRIGGER subscription_search_insert AFTER INSERT ON subscription BEGIN
                INSERT INTO subscription_search (rowid, title_folded) VALUES (new.rowid, new.title_folded);
            END
            """,
            """
            CREATE TRIGGER subscription_search_delete AFTER DELETE ON subscription BEGIN
                INSERT INTO subscription_search (subscription_search, rowid, title_folded)
                VALUES ('delete', old.rowid, old.title_folded);
            END
            """,
            """
            CREATE TRIGGER subscription_search_update AFTER UPDATE OF title_folded ON subscription
            WHEN old.title_folded IS NOT new.title_folded BEGIN
                INSERT INTO subscription_search (subscription_search, rowid, title_folded)
                VALUES ('delete', old.rowid, old.title_folded);
                INSERT INTO subscription_search (rowid, title_folded) VALUES (new.rowid, new.title_folded);
            END
            """,
        ]),
        Migration(id: 4, name: "spotlight_pending", statements: [
            """
            CREATE TABLE spotlight_pending (
                seq INTEGER PRIMARY KEY AUTOINCREMENT,
                kind TEXT NOT NULL,
                id TEXT NOT NULL,
                UNIQUE (kind, id)
            )
            """,
            """
            CREATE TRIGGER spotlight_episode_insert AFTER INSERT ON episode BEGIN
                INSERT INTO spotlight_pending(kind, id) VALUES ('episode', new.id)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
                INSERT INTO spotlight_pending(kind, id)
                    SELECT 'podcast', feed_url FROM subscription WHERE id = new.subscription_id
                    AND new.published >= (SELECT published FROM episode WHERE subscription_id = new.subscription_id
                                           ORDER BY published DESC, id LIMIT 1)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
            """
            CREATE TRIGGER spotlight_episode_update AFTER UPDATE OF title, published, subscription_id ON episode
            WHEN old.title IS NOT new.title OR old.published IS NOT new.published OR old.subscription_id IS NOT new.subscription_id BEGIN
                INSERT INTO spotlight_pending(kind, id) VALUES ('episode', new.id)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
                INSERT INTO spotlight_pending(kind, id)
                    SELECT 'podcast', feed_url FROM subscription WHERE id IN (old.subscription_id, new.subscription_id)
                    AND (old.published IS NOT new.published OR old.subscription_id IS NOT new.subscription_id)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
            """
            CREATE TRIGGER spotlight_episode_delete AFTER DELETE ON episode BEGIN
                INSERT INTO spotlight_pending(kind, id) VALUES ('episode', old.id)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
                INSERT INTO spotlight_pending(kind, id)
                    SELECT 'podcast', feed_url FROM subscription WHERE id = old.subscription_id
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
            """
            CREATE TRIGGER spotlight_podcast_insert AFTER INSERT ON subscription BEGIN
                INSERT INTO spotlight_pending(kind, id) VALUES ('podcast', new.feed_url)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
            """
            CREATE TRIGGER spotlight_podcast_update AFTER UPDATE OF feed_url, title, author, unsubscribed_at ON subscription
            WHEN old.feed_url IS NOT new.feed_url OR old.title IS NOT new.title OR old.author IS NOT new.author
              OR (old.unsubscribed_at IS NULL) IS NOT (new.unsubscribed_at IS NULL) BEGIN
                INSERT INTO spotlight_pending(kind, id) VALUES ('podcast', old.feed_url)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
                INSERT INTO spotlight_pending(kind, id)
                    SELECT 'podcast', new.feed_url WHERE old.feed_url IS NOT new.feed_url
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
                INSERT INTO spotlight_pending(kind, id)
                    SELECT 'episode', id FROM episode WHERE subscription_id = new.id
                    AND (old.title IS NOT new.title OR (old.unsubscribed_at IS NULL) IS NOT (new.unsubscribed_at IS NULL))
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
            """
            CREATE TRIGGER spotlight_podcast_delete AFTER DELETE ON subscription BEGIN
                INSERT INTO spotlight_pending(kind, id) VALUES ('podcast', old.feed_url)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
            """
            CREATE TRIGGER spotlight_star_insert AFTER INSERT ON episode_state WHEN new.starred = 1 BEGIN
                INSERT INTO spotlight_pending(kind, id) VALUES ('episode', new.episode_id)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
            """
            CREATE TRIGGER spotlight_star_update AFTER UPDATE OF starred ON episode_state WHEN old.starred IS NOT new.starred BEGIN
                INSERT INTO spotlight_pending(kind, id) VALUES ('episode', new.episode_id)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
            """
            CREATE TRIGGER spotlight_star_delete AFTER DELETE ON episode_state WHEN old.starred = 1 BEGIN
                INSERT INTO spotlight_pending(kind, id) VALUES ('episode', old.episode_id)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
            """
            CREATE TRIGGER spotlight_entry_insert AFTER INSERT ON entry_index BEGIN
                INSERT INTO spotlight_pending(kind, id) SELECT 'episode', new.episode_id
                WHERE NOT EXISTS (SELECT 1 FROM entry_index WHERE episode_id = new.episode_id AND playlist_id <> new.playlist_id)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
            """
            CREATE TRIGGER spotlight_entry_delete AFTER DELETE ON entry_index BEGIN
                INSERT INTO spotlight_pending(kind, id) SELECT 'episode', old.episode_id
                WHERE NOT EXISTS (SELECT 1 FROM entry_index WHERE episode_id = old.episode_id)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
            """
            CREATE TRIGGER spotlight_playlist_insert AFTER INSERT ON playlist BEGIN
                INSERT INTO spotlight_pending(kind, id) VALUES ('playlist', new.id)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
            """
            CREATE TRIGGER spotlight_playlist_update AFTER UPDATE OF doc ON playlist
            WHEN json_extract(old.doc, '$.name') IS NOT json_extract(new.doc, '$.name') BEGIN
                INSERT INTO spotlight_pending(kind, id) VALUES ('playlist', new.id)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
            """
            CREATE TRIGGER spotlight_playlist_delete AFTER DELETE ON playlist BEGIN
                INSERT INTO spotlight_pending(kind, id) VALUES ('playlist', old.id)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
        ]),
        Migration(id: 5, name: "bring_over_episode_staging", statements: [
            "CREATE TABLE bring_over_episodes (subscription_id TEXT PRIMARY KEY, doc TEXT NOT NULL)"
        ]),
        Migration(id: 6, name: "episode_compatibility_and_search_nuls", statements: []),
        Migration(id: 7, name: "deferred_episode_search", statements: [
            "DROP TRIGGER IF EXISTS episode_search_insert",
            "DROP TRIGGER IF EXISTS episode_search_update",
            "DROP TRIGGER IF EXISTS episode_search_delete",
            "DROP TABLE IF EXISTS episode_search",
            "ALTER TABLE episode_notes ADD COLUMN search_pending INTEGER NOT NULL DEFAULT 1",
            """
            CREATE INDEX episode_notes_search_pending ON episode_notes (search_id, episode_id)
            WHERE search_pending = 1
            """,
            // A replacement can remove the old tokens without reading the old show notes.
            """
            CREATE VIRTUAL TABLE episode_search USING fts5(
                title_folded, description_folded, content='', contentless_delete=1,
                tokenize='trigram', detail=none
            )
            """,
            """
            CREATE TRIGGER episode_search_title_update AFTER UPDATE OF title_folded ON episode
            WHEN old.title_folded IS NOT new.title_folded BEGIN
                UPDATE episode_notes SET search_pending = 1 WHERE episode_id = new.id AND search_pending = 0;
            END
            """,
            """
            CREATE TRIGGER episode_search_notes_update AFTER UPDATE OF description ON episode_notes
            WHEN old.description IS NOT new.description AND new.search_pending = 0 BEGIN
                UPDATE episode_notes SET search_pending = 1, description_folded = '' WHERE search_id = new.search_id;
            END
            """,
            """
            CREATE TRIGGER episode_search_delete AFTER DELETE ON episode_notes BEGIN
                DELETE FROM episode_search WHERE rowid = old.search_id;
            END
            """,
        ]),
        Migration(id: 8, name: "skip_spotlight_queue_before_initial_rebuild", statements: [
            "DROP TRIGGER spotlight_episode_insert",
            "DROP TRIGGER spotlight_episode_update",
            """
            CREATE TRIGGER spotlight_episode_insert AFTER INSERT ON episode
            WHEN NOT EXISTS (SELECT 1 FROM sync_meta WHERE key = 'spotlightBulkCatalogue') BEGIN
                INSERT INTO spotlight_pending(kind, id) VALUES ('episode', new.id)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
                INSERT INTO spotlight_pending(kind, id)
                    SELECT 'podcast', feed_url FROM subscription WHERE id = new.subscription_id
                    AND new.published >= (SELECT published FROM episode WHERE subscription_id = new.subscription_id
                                           ORDER BY published DESC, id LIMIT 1)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
            """
            CREATE TRIGGER spotlight_episode_update AFTER UPDATE OF title, published, subscription_id ON episode
            WHEN (old.title IS NOT new.title OR old.published IS NOT new.published OR old.subscription_id IS NOT new.subscription_id)
              AND NOT EXISTS (SELECT 1 FROM sync_meta WHERE key = 'spotlightBulkCatalogue') BEGIN
                INSERT INTO spotlight_pending(kind, id) VALUES ('episode', new.id)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
                INSERT INTO spotlight_pending(kind, id)
                    SELECT 'podcast', feed_url FROM subscription WHERE id IN (old.subscription_id, new.subscription_id)
                    AND (old.published IS NOT new.published OR old.subscription_id IS NOT new.subscription_id)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
            END
            """,
        ]),
        Migration(id: 9, name: "library_revision", statements: [
            """
            CREATE TABLE library_revision (
                singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
                revision INTEGER NOT NULL, catalogue INTEGER NOT NULL,
                episode_state INTEGER NOT NULL, entries INTEGER NOT NULL
            )
            """,
            "INSERT INTO library_revision VALUES (1, 0, 0, 0, 0)",
            "CREATE INDEX episode_played ON episode_state (episode_id) WHERE played_at IS NOT NULL",
        ]),
        Migration(id: 10, name: "fetched_episode_chapters", statements: [
            "CREATE INDEX episode_chapters_fetched ON episode (id) WHERE chapters_fetched_at IS NOT NULL",
        ]),
        Migration(id: 11, name: "episode_list_revision", statements: [
            "ALTER TABLE library_revision ADD COLUMN episode_lists INTEGER NOT NULL DEFAULT 0",
            "UPDATE library_revision SET episode_lists = revision",
        ]),
    ]
    public static let deviceMigrations: [Migration] = [
        Migration(id: 1, name: "device_feeds", statements: [
            "CREATE TABLE feed_state (subscription_id TEXT PRIMARY KEY REFERENCES subscription(id), etag TEXT, last_modified TEXT, checked_at INTEGER, failures INTEGER NOT NULL DEFAULT 0, last_error TEXT)",
            "CREATE TABLE local_operation (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE, operation TEXT NOT NULL)",
        ]),
    ]
}
