package app.podlist.data

/**
 * Android-specific SQLite performance indexes and FTS5 trigram search tables.
 * Kept separate from [SharedSchema] (just as Apple keeps `appleMigrations` separate
 * from `platformMigrations`) so cross-platform shared-schema drift tests only compare
 * shared tables/columns.
 */
internal object AndroidPerfMigrations {
    val migrations = listOf(
        Migration(2, "search_and_perf_indexes", listOf(
            "CREATE INDEX IF NOT EXISTS episode_sub_pub_cov ON episode (subscription_id, published DESC, id, duration)",
            "CREATE INDEX IF NOT EXISTS episode_pub_cov ON episode (published DESC, id, subscription_id, duration)",
            "CREATE INDEX IF NOT EXISTS episode_duration_cov ON episode (duration, id)",
            "CREATE INDEX IF NOT EXISTS episode_state_cov ON episode_state (episode_id, played_at, starred)",
            "CREATE INDEX IF NOT EXISTS episode_state_starred ON episode_state (episode_id) WHERE starred = 1",
            "CREATE INDEX IF NOT EXISTS episode_state_played ON episode_state (episode_id) WHERE played_at IS NOT NULL",
            "CREATE INDEX IF NOT EXISTS entry_index_in_progress ON entry_index (episode_id) WHERE position > 0",
            "CREATE VIRTUAL TABLE IF NOT EXISTS episode_search USING fts5(title_folded, description_folded, content='episode', content_rowid='rowid', tokenize='trigram')",
            "INSERT INTO episode_search(episode_search, rank) VALUES ('pgsz', 4096)",
            "INSERT INTO episode_search(episode_search, rank) VALUES ('automerge', 8)",
            """CREATE TRIGGER IF NOT EXISTS episode_search_ai AFTER INSERT ON episode BEGIN
                INSERT INTO episode_search(rowid, title_folded, description_folded)
                VALUES (new.rowid, new.title_folded, new.description_folded);
            END""",
            """CREATE TRIGGER IF NOT EXISTS episode_search_ad AFTER DELETE ON episode BEGIN
                INSERT INTO episode_search(episode_search, rowid, title_folded, description_folded)
                VALUES ('delete', old.rowid, old.title_folded, old.description_folded);
            END""",
            """CREATE TRIGGER IF NOT EXISTS episode_search_au AFTER UPDATE OF title_folded, description_folded ON episode
            WHEN old.title_folded IS NOT new.title_folded OR old.description_folded IS NOT new.description_folded BEGIN
                INSERT INTO episode_search(episode_search, rowid, title_folded, description_folded)
                VALUES ('delete', old.rowid, old.title_folded, old.description_folded);
                INSERT INTO episode_search(rowid, title_folded, description_folded)
                VALUES (new.rowid, new.title_folded, new.description_folded);
            END""",
            "CREATE VIRTUAL TABLE IF NOT EXISTS subscription_search USING fts5(title_folded, content='subscription', content_rowid='rowid', tokenize='trigram')",
            """CREATE TRIGGER IF NOT EXISTS subscription_search_ai AFTER INSERT ON subscription BEGIN
                INSERT INTO subscription_search(rowid, title_folded)
                VALUES (new.rowid, new.title_folded);
            END""",
            """CREATE TRIGGER IF NOT EXISTS subscription_search_ad AFTER DELETE ON subscription BEGIN
                INSERT INTO subscription_search(subscription_search, rowid, title_folded)
                VALUES ('delete', old.rowid, old.title_folded);
            END""",
            """CREATE TRIGGER IF NOT EXISTS subscription_search_au AFTER UPDATE OF title_folded ON subscription
            WHEN old.title_folded IS NOT new.title_folded BEGIN
                INSERT INTO subscription_search(subscription_search, rowid, title_folded)
                VALUES ('delete', old.rowid, old.title_folded);
                INSERT INTO subscription_search(rowid, title_folded)
                VALUES (new.rowid, new.title_folded);
            END""",
            "INSERT INTO episode_search(episode_search) VALUES ('rebuild')",
            "INSERT INTO subscription_search(subscription_search) VALUES ('rebuild')"
        ))
    )
}
