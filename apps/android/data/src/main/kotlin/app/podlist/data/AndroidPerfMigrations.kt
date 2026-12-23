package app.podlist.data

/**
 * Android-specific SQLite performance indexes and FTS5 trigram search tables.
 * Kept separate from [SharedSchema] (just as Apple keeps `appleMigrations` separate
 * from `platformMigrations`) so cross-platform shared-schema drift tests only compare
 * shared tables/columns.
 */
internal object AndroidPerfMigrations {
    val coveringIndexes = listOf(
        "CREATE INDEX IF NOT EXISTS episode_sub_pub_cov ON episode (subscription_id, published DESC, id, duration)",
        "CREATE INDEX IF NOT EXISTS episode_pub_cov ON episode (published DESC, id, subscription_id, duration)",
        "CREATE INDEX IF NOT EXISTS episode_duration_cov ON episode (duration, id)",
        "CREATE INDEX IF NOT EXISTS episode_state_cov ON episode_state (episode_id, played_at, starred)",
        "CREATE INDEX IF NOT EXISTS episode_state_starred ON episode_state (episode_id) WHERE starred = 1",
        "CREATE INDEX IF NOT EXISTS episode_state_played ON episode_state (episode_id) WHERE played_at IS NOT NULL",
        "CREATE INDEX IF NOT EXISTS entry_index_in_progress ON entry_index (episode_id) WHERE position > 0",
    )

    val migrations = listOf(
        Migration(2, "search_and_perf_indexes", listOf(
            "CREATE VIRTUAL TABLE IF NOT EXISTS episode_search USING fts5(title_folded, description_folded, content='episode', content_rowid='rowid', tokenize='trigram', detail=none, columnsize=0)",
            "INSERT INTO episode_search(episode_search, rank) VALUES ('pgsz', 4096)",
            "INSERT INTO episode_search(episode_search, rank) VALUES ('automerge', 8)",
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
            "INSERT INTO subscription_search(subscription_search) VALUES ('rebuild')"
        ))
    )

    /** The names Rust's `CoreLibrary` migrations use for the same triggers. */
    val portableTriggerNames = mapOf(
        "episode_search_ai" to "episode_search_insert",
        "episode_search_ad" to "episode_search_delete",
        "episode_search_au" to "episode_search_update",
    )

    // During an upgrade only the prefix through last_rowid has been indexed.
    // Newer rows are read from the live catalogue by a later batch. A deletion
    // for an unindexed row would corrupt an external-content FTS index.
    fun episodeTriggers(building: Boolean): List<String> {
        val covered = "<= (SELECT last_rowid FROM android_search_progress)"
        val inserted = if (building) "WHEN new.rowid $covered" else ""
        val deleted = if (building) "WHEN old.rowid $covered" else ""
        val existing = if (building) "old.rowid $covered AND" else ""
        return listOf(
            """CREATE TRIGGER IF NOT EXISTS episode_search_ai AFTER INSERT ON episode $inserted BEGIN
                INSERT INTO episode_search(rowid, title_folded, description_folded)
                VALUES (new.rowid, new.title_folded, new.description_folded);
            END""",
            """CREATE TRIGGER IF NOT EXISTS episode_search_ad AFTER DELETE ON episode $deleted BEGIN
                INSERT INTO episode_search(episode_search, rowid, title_folded, description_folded)
                VALUES ('delete', old.rowid, old.title_folded, old.description_folded);
            END""",
            """CREATE TRIGGER IF NOT EXISTS episode_search_au AFTER UPDATE OF title_folded, description_folded ON episode
            WHEN $existing (old.title_folded IS NOT new.title_folded OR old.description_folded IS NOT new.description_folded) BEGIN
                INSERT INTO episode_search(episode_search, rowid, title_folded, description_folded)
                VALUES ('delete', old.rowid, old.title_folded, old.description_folded);
                INSERT INTO episode_search(rowid, title_folded, description_folded)
                VALUES (new.rowid, new.title_folded, new.description_folded);
            END"""
        )
    }
}
