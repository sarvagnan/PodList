package app.podlist.data

import app.podlist.domain.*
import kotlinx.serialization.encodeToString
import java.util.Collections
import java.util.UUID
import java.util.concurrent.atomic.AtomicInteger

class UnsupportedServerChange : IllegalArgumentException("Update the PodList server to save this change")

// The server never learns Chapters read from a stored file: an empty catalogue answer for the
// same audio keeps them, and replaced audio clears the lookup (as the Mac does).
private const val sameAudio = "episode.audio_url = excluded.audio_url AND episode.audio_updated_at IS excluded.audio_updated_at"
private const val keptChaptersExpr = "CASE WHEN excluded.chapters = '[]' AND episode.chapters_fetched_at IS NOT NULL AND $sameAudio THEN episode.chapters ELSE excluded.chapters END"
private const val keptChaptersFetchedExpr = "CASE WHEN $sameAudio THEN episode.chapters_fetched_at END"

// Nor of a cover that this device found in the audio. The feed's own always replaces it.
internal val keptArtworkExpr = "coalesce(excluded.artwork_url, CASE WHEN $sameAudio AND ${PictureInAudio.isOne("episode.artwork_url")} THEN episode.artwork_url END)"

private const val SQL_UPSERT_SUB_WITH_WEB = """INSERT INTO subscription (id, feed_url, title, title_folded, author, description, artwork_url, subscribed_at, unsubscribed_at, played_threshold, playback_settings, website_url)
VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
ON CONFLICT (id) DO UPDATE SET feed_url = excluded.feed_url, title = excluded.title, title_folded = excluded.title_folded, author = excluded.author, description = excluded.description, artwork_url = excluded.artwork_url, subscribed_at = excluded.subscribed_at, unsubscribed_at = excluded.unsubscribed_at, played_threshold = excluded.played_threshold, playback_settings = excluded.playback_settings, website_url = excluded.website_url"""

private const val SQL_UPSERT_SUB_NO_WEB = """INSERT INTO subscription (id, feed_url, title, title_folded, author, description, artwork_url, subscribed_at, unsubscribed_at, played_threshold, playback_settings)
VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
ON CONFLICT (id) DO UPDATE SET feed_url = excluded.feed_url, title = excluded.title, title_folded = excluded.title_folded, author = excluded.author, description = excluded.description, artwork_url = excluded.artwork_url, subscribed_at = excluded.subscribed_at, unsubscribed_at = excluded.unsubscribed_at, played_threshold = excluded.played_threshold, playback_settings = excluded.playback_settings"""

private val SQL_UPSERT_EP_WITH_WEB = """INSERT INTO episode (id, subscription_id, guid, title, title_folded, description_folded, description, published, duration, audio_url, artwork_url, chapters, audio_updated_at, website_url)
VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
ON CONFLICT (id) DO UPDATE SET subscription_id = excluded.subscription_id, guid = excluded.guid, title = excluded.title, title_folded = excluded.title_folded, description_folded = excluded.description_folded, description = excluded.description, published = excluded.published, duration = excluded.duration, audio_url = excluded.audio_url, artwork_url = $keptArtworkExpr, chapters = $keptChaptersExpr, audio_updated_at = excluded.audio_updated_at, website_url = excluded.website_url, chapters_fetched_at = $keptChaptersFetchedExpr"""

private val SQL_UPSERT_EP_NO_WEB = """INSERT INTO episode (id, subscription_id, guid, title, title_folded, description_folded, description, published, duration, audio_url, artwork_url, chapters, audio_updated_at)
VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
ON CONFLICT (id) DO UPDATE SET subscription_id = excluded.subscription_id, guid = excluded.guid, title = excluded.title, title_folded = excluded.title_folded, description_folded = excluded.description_folded, description = excluded.description, published = excluded.published, duration = excluded.duration, audio_url = excluded.audio_url, artwork_url = $keptArtworkExpr, chapters = $keptChaptersExpr, audio_updated_at = excluded.audio_updated_at, chapters_fetched_at = $keptChaptersFetchedExpr"""

private const val SQL_GET_META = "SELECT value FROM sync_meta WHERE key = ?"
private const val SQL_SET_META = "INSERT INTO sync_meta (key, value) VALUES (?, ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value"
private const val SQL_INSERT_PLAYLIST = "INSERT INTO playlist (id, ordinal, doc) VALUES (?, ?, ?)"
private const val SQL_UPDATE_PLAYLIST = "UPDATE playlist SET ordinal = ?, doc = ? WHERE id = ?"
private const val SQL_UPDATE_PLAYLIST_ORD = "UPDATE playlist SET ordinal = ? WHERE id = ?"
private const val SQL_DELETE_PLAYLIST = "DELETE FROM playlist WHERE id = ?"
private const val SQL_INSERT_ENTRY = "INSERT INTO entry_index (playlist_id, episode_id, ordinal, position) VALUES (?, ?, ?, ?)"
private const val SQL_UPDATE_ENTRY_POS = "UPDATE entry_index SET position = ? WHERE playlist_id = ? AND episode_id = ?"
private const val SQL_UPDATE_ENTRY_ORD_POS = "UPDATE entry_index SET ordinal = ?, position = ? WHERE playlist_id = ? AND episode_id = ?"
private const val SQL_DELETE_ENTRY = "DELETE FROM entry_index WHERE playlist_id = ? AND episode_id = ?"
private const val SQL_DELETE_PLAYLIST_ENTRIES = "DELETE FROM entry_index WHERE playlist_id = ?"
private const val SQL_INSERT_VIEW = "INSERT INTO view (id, ordinal, doc) VALUES (?, ?, ?)"
private const val SQL_UPDATE_VIEW = "UPDATE view SET ordinal = ?, doc = ? WHERE id = ?"
private const val SQL_UPDATE_VIEW_ORD = "UPDATE view SET ordinal = ? WHERE id = ?"
private const val SQL_DELETE_VIEW = "DELETE FROM view WHERE id = ?"
private const val SQL_UPSERT_EP_STATE = "INSERT INTO episode_state (episode_id, played_at, played_source, starred) VALUES (?, ?, ?, ?) ON CONFLICT (episode_id) DO UPDATE SET played_at = excluded.played_at, played_source = excluded.played_source, starred = excluded.starred"
private const val SQL_DELETE_EP_STATE = "DELETE FROM episode_state WHERE episode_id = ?"
private const val SQL_INSERT_DOWNLOAD_RULE = "INSERT INTO download_rule (subscription_id, device_id, mode, keep_at_most, since) VALUES (?, ?, ?, ?, ?)"
private const val SQL_UPSERT_SETTING = "INSERT INTO setting (key, value) VALUES (?, ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value"
private const val SQL_DELETE_SETTING = "DELETE FROM setting WHERE key = ?"

private const val MaxCachedStatements = 128

/** Native bundled SQLite on both Android and JVM. A connection is serialized by this owner.
 * HTTP runs outside transactions; readers and durable commits share this lock.
 */
class LocalDatabase(internal val path: String, internal val standalone: Boolean = false) : AutoCloseable {
    // Regular sync and bring-over can create separate clients over this connection.
    internal val syncLock = Any()
    /** The loan to Rust that this connection may edit in. See [joinLoan]. */
    @Volatile internal var joinedLoan: Long? = null
    /** Rust's side of this Library, while the app shares it. */
    @Volatile var portable: PortableLibrary? = null
        internal set
    /** Told when Rust couldn't read a list and Kotlin read it instead. */
    @Volatile var onListFailure: ((Exception) -> Unit)? = null
    /** Kotlin transactions waiting for SQLite's write lock, which isn't fair. */
    internal val waitingWriters = AtomicInteger()
    private var transactionDepth = 0
    private val connection: PodListSqliteConnection = RustSqliteDriver.open(path)
    private val statementCache = LinkedHashMap<String, PodListSqliteStatement>(MaxCachedStatements, 0.75f, true)
    private var cacheEnabled = false
    private var dataVersionStmt: PodListSqliteStatement? = null
    private var cachedDataVersion = -1L
    private var cachedState: State? = null
    private var cachedConfirmedState: State? = null
    private var cachedSeenOperations: Set<String>? = null

    init {
        try {
            execRaw("PRAGMA foreign_keys = ON")
            execRaw("PRAGMA journal_mode = WAL")
            execRaw("PRAGMA synchronous = FULL")
            execRaw("PRAGMA cache_size = -32000")
            execRaw("PRAGMA temp_store = MEMORY")
            // No busy_timeout: the driver waits five seconds for a lock, or until Rust has built an index,
            // and Rust's background work gives way to it. The PRAGMA would replace that.
            execRaw("CREATE TABLE IF NOT EXISTS android_migration (scope TEXT NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (scope, id))")
            for ((scope, migrations) in listOf("shared" to SharedSchema.migrations, "client" to SharedSchema.clientMigrations, "device" to SharedSchema.deviceMigrations, "android" to (SharedSchema.androidMigrations + AndroidPerfMigrations.migrations))) {
                for (migration in migrations) transaction {
                    if (query("SELECT id FROM android_migration WHERE scope = ? AND id = ?", listOf(scope, migration.id)).isEmpty()) {
                        for (statement in migration.statements) execRaw(statement)
                        if (scope == "shared" && migration.id == 4) backfillMentions()
                        if (scope == "android" && migration.id == 2) prepareEpisodeSearch()
                        execRaw("INSERT INTO android_migration (scope, id, name) VALUES (?, ?, ?)", listOf(scope, migration.id, migration.name))
                    }
                }
            }
            cacheEnabled = true
            dataVersionStmt = connection.prepare("PRAGMA data_version")
        } catch (error: Throwable) {
            runCatching { dataVersionStmt?.close() }
            connection.close()
            throw error
        }
    }

    private fun prepareEpisodeSearch() {
        val large = query("SELECT 1 FROM episode LIMIT 1 OFFSET 512").isNotEmpty()
        if (large) {
            execRaw("CREATE TABLE android_search_progress (last_rowid INTEGER)")
            execRaw("INSERT INTO android_search_progress VALUES (NULL)")
        } else {
            AndroidPerfMigrations.coveringIndexes.forEach { execRaw(it) }
            execRaw("INSERT INTO episode_search(episode_search) VALUES ('rebuild')")
        }
        AndroidPerfMigrations.episodeTriggers(large).forEach { execRaw(it) }
    }

    // Old, already-indexed Libraries have no progress table and need no rebuild.
    internal fun searchReady() =
        query("SELECT 1 FROM sqlite_schema WHERE type='table' AND name='android_search_progress'").isEmpty()

    /** Whether the search index covers every Episode. Rust also leaves some of an import for later. */
    private fun searchCovers(): Boolean = searchReady() && (owner() == Writer.Kotlin ||
        query("SELECT 1 FROM episode_search_pending LIMIT 1").isEmpty())

    /** The index a search may use. Without it a search reads every Episode, and still finds them all. */
    internal fun canSearchIndex(filter: ViewFilter) = filter.text == null || searchCovers()

    /** Defer live FTS5 trigram maintenance during a multi-page initial catalogue
     * sync so thousands of HTML descriptions don't lock the writer mid-sync. The
     * existing background SearchUpgrade job indexes them in 512-row batches. */
    @Synchronized
    internal fun deferEpisodeSearchForBulkSync() = transaction {
        if (!searchReady()) return@transaction
        // Rust's triggers keep a prepared Library indexed. A second set would index each Episode twice.
        if (query("SELECT 1 FROM sqlite_schema WHERE type = 'trigger' AND name = 'episode_search_insert'").isNotEmpty()) return@transaction
        val maxRowid = query("SELECT MAX(rowid) AS last FROM episode").single()["last"] as Long?
        execRaw("CREATE TABLE IF NOT EXISTS android_search_progress (last_rowid INTEGER)")
        execRaw("DELETE FROM android_search_progress")
        execRaw("INSERT INTO android_search_progress VALUES (?)", listOf(maxRowid))
        for (suffix in listOf("ai", "ad", "au")) execRaw("DROP TRIGGER IF EXISTS episode_search_$suffix")
        AndroidPerfMigrations.episodeTriggers(true).forEach { execRaw(it) }
    }

    /** True once the initial catalogue download has finished (or standalone starter views exist). */
    @Synchronized
    fun hasCompletedLibrarySync(): Boolean =
        getMeta("starterViewsMade") != null ||
            if (owner() == Writer.Rust) getMeta("librarySyncCompleted") == "true"
            else getMeta("catalogueCursor") != null && getMeta("catalogueInitialSyncPending") != "true"

    // Use a dedicated WAL connection. Both sorting a covering index and
    // merging FTS segments can take hundreds of milliseconds. Neither should
    // hold the foreground connection's monitor while a listener browses.
    fun pendingSearchUpgrade(): SearchUpgrade? =
        if (searchReady()) null else SearchUpgrade(LocalDatabase(path))

    class SearchUpgrade internal constructor(private val writer: LocalDatabase) : AutoCloseable {
        /** CREATE INDEX cannot be paged. Allow writes between sorts and
         * resume via IF NOT EXISTS if a previous pass stopped partway. */
        fun prepareIndexes(canContinue: () -> Boolean): Boolean {
            writer.execRaw("PRAGMA temp_store = FILE")
            for (sql in AndroidPerfMigrations.coveringIndexes) {
                if (!canContinue()) return false
                writer.execRaw(sql)
            }
            return true
        }

        fun indexNextBatch() = writer.indexNextEpisodeBatch()
        override fun close() = writer.close()
    }

    /** Commit the rows and their watermark together. Release the connection
     * between calls so playback, browsing and sync can continue during upgrade. */
    @Synchronized
    private fun indexNextEpisodeBatch(): Boolean {
        if (searchReady()) return false
        return transaction {
            // A second connection may have finished while we waited for the writer.
            if (searchReady()) return@transaction false
            val last = query("SELECT last_rowid FROM android_search_progress").single()["last_rowid"] as Long?
            val after = if (last == null) "" else "WHERE rowid > ?"
            val args = listOfNotNull(last)
            val page = "FROM episode $after ORDER BY rowid LIMIT 512"
            val end = query("SELECT MAX(rowid) AS last FROM (SELECT rowid $page)", args).single()["last"] as Long?
            if (end != null) {
                execRaw("""INSERT INTO episode_search(rowid, title_folded, description_folded)
                    SELECT rowid, title_folded, description_folded $page""", args)
                execRaw("UPDATE android_search_progress SET last_rowid = ?", listOf(end))
                return@transaction true
            }
            for (suffix in listOf("ai", "ad", "au")) execRaw("DROP TRIGGER episode_search_$suffix")
            AndroidPerfMigrations.episodeTriggers(false).forEach { execRaw(it) }
            execRaw("DROP TABLE android_search_progress")
            false
        }
    }

    private fun invalidateCaches() {
        cachedState = null
        cachedConfirmedState = null
        cachedSeenOperations = null
        cachedDataVersion = -1L
    }

    private fun readDataVersion(): Long {
        val stmt = dataVersionStmt ?: return -1L
        return try {
            if (stmt.step()) stmt.getLong(0) else -1L
        } finally {
            stmt.reset()
        }
    }

    private fun advanceDataVersion(dv: Long) {
        if (dv == -1L) return
        if (cachedDataVersion != -1L && dv != cachedDataVersion) {
            invalidateCaches()
        }
        cachedDataVersion = dv
    }

    private fun checkExternalChanges() {
        if (cachedState == null && cachedConfirmedState == null && cachedSeenOperations == null) return
        val dv = readDataVersion()
        if (dv != -1L && cachedDataVersion != -1L && dv != cachedDataVersion) {
            invalidateCaches()
        }
    }

    private fun snapshotPlaylist(p: Playlist): Playlist = p.copy(
        entries = Collections.unmodifiableList(ArrayList(p.entries)),
        history = Collections.unmodifiableList(ArrayList(p.history)),
        timeline = Collections.unmodifiableList(ArrayList(p.timeline)),
        edits = p.edits?.let { Collections.unmodifiableList(ArrayList(it)) },
    )

    private fun snapshotView(v: View): View {
        val podcasts = v.filter.podcasts ?: return v
        return v.copy(
            filter = v.filter.copy(
                podcasts = podcasts.copy(
                    subscriptionIds = Collections.unmodifiableList(ArrayList(podcasts.subscriptionIds))
                )
            )
        )
    }

    private fun snapshotState(state: State): State = state.copy(
        playlists = Collections.unmodifiableList(state.playlists.map(::snapshotPlaylist)),
        episodeStates = Collections.unmodifiableMap(LinkedHashMap(state.episodeStates)),
        views = Collections.unmodifiableList(state.views.map(::snapshotView)),
        downloadRules = Collections.unmodifiableList(ArrayList(state.downloadRules)),
        trash = state.trash?.let { list ->
            Collections.unmodifiableList(list.map { it.copy(playlist = snapshotPlaylist(it.playlist)) })
        },
        listeningLog = state.listeningLog?.let { log ->
            val copy = LinkedHashMap<String, Map<String, Double>>(log.size * 2)
            for ((day, bySub) in log) {
                copy[day] = Collections.unmodifiableMap(LinkedHashMap(bySub))
            }
            Collections.unmodifiableMap(copy)
        },
    )

    private fun isUncacheable(sql: String): Boolean {
        if (sql.length > 2048) return true
        val c = sql.firstOrNull() ?: return true
        if (c == 'B' || c == 'C' || c == 'R' || c == 'S' || c == 'P' || c == 'A' || c == 'D') {
            if (sql.startsWith("BEGIN") || sql.startsWith("COMMIT") || sql.startsWith("ROLLBACK") ||
                sql.startsWith("SAVEPOINT") || sql.startsWith("RELEASE") || sql.startsWith("PRAGMA") ||
                sql.startsWith("CREATE") || sql.startsWith("ALTER") || sql.startsWith("DROP")) {
                return true
            }
        }
        return false
    }

    @Synchronized
    internal fun <T> withCachedStatement(sql: String, block: (PodListSqliteStatement) -> T): T = withStatement(sql, block)

    private inline fun <T> withStatement(sql: String, block: (PodListSqliteStatement) -> T): T {
        if (!cacheEnabled || isUncacheable(sql)) {
            return connection.prepare(sql).use(block)
        }
        val statement = statementCache.remove(sql) ?: connection.prepare(sql)
        return try {
            block(statement)
        } finally {
            var returned = false
            try {
                statement.reset()
                statement.clearBindings()
                if (statementCache.size >= MaxCachedStatements) {
                    val eldest = statementCache.entries.iterator().next()
                    statementCache.remove(eldest.key)
                    runCatching { eldest.value.close() }
                }
                statementCache[sql] = statement
                returned = true
            } catch (_: Throwable) {
                // Close broken statement handle below
            }
            if (!returned) runCatching { statement.close() }
        }
    }

    private fun execRaw(sql: String, params: List<Any?> = emptyList()) {
        connection.prepare(sql).use { statement ->
            bind(statement, params)
            statement.step()
        }
    }

    private fun execSql(sql: String, params: List<Any?> = emptyList()) {
        withStatement(sql) { statement ->
            bind(statement, params)
            statement.step()
        }
    }

    private fun backfillMentions() {
        for (table in listOf("subscription", "episode")) {
            var after: String? = null
            while (true) {
                val rows = query("SELECT id, title${if (table == "episode") ", description" else ""} FROM $table ${if (after == null) "" else "WHERE id > ?"} ORDER BY id LIMIT 128", if (after == null) emptyList() else listOf(after))
                if (rows.isEmpty()) break
                for (row in rows) {
                    val title = Mentions.fold(row.getValue("title") as String)
                    if (table == "episode") execRaw("UPDATE episode SET title_folded = ?, description_folded = ? WHERE id = ?", listOf(title, Mentions.fold(row.getValue("description") as String), row["id"]))
                    else execRaw("UPDATE subscription SET title_folded = ? WHERE id = ?", listOf(title, row["id"]))
                    after = row.getValue("id") as String
                }
            }
        }
    }

    @Synchronized
    fun execute(sql: String, params: List<Any?> = emptyList()) {
        execSql(sql, params)
        invalidateCaches()
    }

    @Synchronized
    fun query(sql: String, params: List<Any?> = emptyList()): List<Row> = queryRows(sql, params)

    // Each call owns fresh rows. Only mutate them here, before publishing the read-only result.
    private fun queryRows(sql: String, params: List<Any?> = emptyList()): List<MutableMap<String, Any?>> = withStatement(sql) { statement ->
        bind(statement, params)
        if (!statement.step()) return@withStatement emptyList()
        val colCount = statement.getColumnCount()
        val colNames = Array(colCount) { statement.getColumnName(it) }
        val rows = ArrayList<MutableMap<String, Any?>>()
        do {
            val row = LinkedHashMap<String, Any?>(colCount * 2)
            for (index in 0 until colCount) {
                row[colNames[index]] = when (statement.getColumnType(index)) {
                    1 -> statement.getLong(index) // SQLite INTEGER
                    2 -> statement.getDouble(index) // SQLite REAL
                    3 -> statement.getText(index) // SQLite TEXT
                    4 -> statement.getBlob(index) // SQLite BLOB
                    else -> null
                }
            }
            rows.add(row)
        } while (statement.step())
        rows
    }

    private fun bind(statement: PodListSqliteStatement, params: List<Any?>) {
        for (i in params.indices) {
            val idx = i + 1
            when (val value = params[i]) {
                null -> statement.bindNull(idx)
                is String -> statement.bindText(idx, value)
                is Double -> statement.bindDouble(idx, value)
                is Float -> statement.bindDouble(idx, value.toDouble())
                is Number -> statement.bindLong(idx, value.toLong())
                is ByteArray -> statement.bindBlob(idx, value)
                else -> error("Unsupported SQLite parameter type: ${value::class.simpleName}")
            }
        }
    }

    private fun bindNullableText(statement: PodListSqliteStatement, idx: Int, value: String?) {
        if (value == null) statement.bindNull(idx) else statement.bindText(idx, value)
    }

    private fun bindNullableLong(statement: PodListSqliteStatement, idx: Int, value: Long?) {
        if (value == null) statement.bindNull(idx) else statement.bindLong(idx, value)
    }

    private fun bindNullableDouble(statement: PodListSqliteStatement, idx: Int, value: Double?) {
        if (value == null) statement.bindNull(idx) else statement.bindDouble(idx, value)
    }

    @Synchronized
    fun <T> readTransaction(block: LocalDatabase.() -> T): T =
        runTransaction("BEGIN DEFERRED", pinSnapshot = true, syncWriteSnapshot = false, block = block)

    @Synchronized
    fun <T> transaction(block: LocalDatabase.() -> T): T =
        runTransaction("BEGIN IMMEDIATE", pinSnapshot = false, syncWriteSnapshot = true, block = block)

    private fun <T> runTransaction(
        beginSql: String,
        pinSnapshot: Boolean,
        syncWriteSnapshot: Boolean,
        block: LocalDatabase.() -> T,
    ): T {
        val depth = transactionDepth
        val savepoint = "android_nested_$depth"
        if (depth == 0 && syncWriteSnapshot) {
            waitingWriters.incrementAndGet()
            try { execRaw(beginSql) } finally { waitingWriters.decrementAndGet() }
        } else execRaw(if (depth == 0) beginSql else "SAVEPOINT $savepoint")
        transactionDepth++
        return try {
            if (depth == 0 && cacheEnabled) {
                if (pinSnapshot) {
                    // Pin the WAL read snapshot immediately so data_version and queries share one snapshot.
                    withStatement(SQL_GET_META) { stmt ->
                        stmt.bindText(1, "")
                        stmt.step()
                    }
                }
                if (syncWriteSnapshot) {
                    // BEGIN IMMEDIATE holds the write lock; reconcile cache with this snapshot atomically.
                    advanceDataVersion(readDataVersion())
                }
            }
            val result = block()
            execRaw(if (depth == 0) "COMMIT" else "RELEASE SAVEPOINT $savepoint")
            result
        } catch (error: Throwable) {
            invalidateCaches()
            try {
                if (depth == 0) execRaw("ROLLBACK") else {
                    execRaw("ROLLBACK TO SAVEPOINT $savepoint")
                    execRaw("RELEASE SAVEPOINT $savepoint")
                }
            } catch (rollback: Throwable) { error.addSuppressed(rollback) }
            throw error
        } finally { transactionDepth-- }
    }

    private fun modeToDb(mode: DownloadMode): String = when (mode) {
        DownloadMode.Never -> "never"
        DownloadMode.OnEntry -> "onEntry"
        DownloadMode.AllNew -> "allNew"
    }

    private fun modeFromDb(mode: String): DownloadMode = when (mode) {
        "never" -> DownloadMode.Never
        "onEntry" -> DownloadMode.OnEntry
        "allNew" -> DownloadMode.AllNew
        else -> ProtocolJson.decodeFromString("\"$mode\"")
    }

    private fun upsertSetting(key: String, encodedValue: String?) {
        if (encodedValue == null) {
            withStatement(SQL_DELETE_SETTING) { stmt ->
                stmt.bindText(1, key)
                stmt.step()
            }
        } else {
            withStatement(SQL_UPSERT_SETTING) { stmt ->
                stmt.bindText(1, key)
                stmt.bindText(2, encodedValue)
                stmt.step()
            }
        }
    }

    private fun insertEntryRow(playlistId: String, episodeId: String, ordinal: Int, position: Double) {
        withStatement(SQL_INSERT_ENTRY) { stmt ->
            stmt.bindText(1, playlistId)
            stmt.bindText(2, episodeId)
            stmt.bindLong(3, ordinal.toLong())
            stmt.bindDouble(4, position)
            stmt.step()
        }
    }

    private fun upsertEpisodeStateRow(fact: EpisodeState) {
        withStatement(SQL_UPSERT_EP_STATE) { stmt ->
            stmt.bindText(1, fact.episodeId)
            val played = fact.played
            bindNullableLong(stmt, 2, played?.at)
            bindNullableText(stmt, 3, played?.let { ProtocolJson.encodeToString(it) })
            stmt.bindLong(4, if (fact.starred) 1L else 0L)
            stmt.step()
        }
    }

    private fun persistFullState(state: State) {
        execSql("DELETE FROM playlist")
        execSql("DELETE FROM entry_index")
        for ((ordinal, p) in state.playlists.withIndex()) {
            withStatement(SQL_INSERT_PLAYLIST) { stmt ->
                stmt.bindText(1, p.id)
                stmt.bindLong(2, ordinal.toLong())
                stmt.bindText(3, ProtocolJson.encodeToString(p))
                stmt.step()
            }
            for ((eOrd, e) in p.entries.withIndex()) {
                insertEntryRow(p.id, e.episodeId, eOrd, e.position)
            }
        }

        execSql("DELETE FROM view")
        for ((ordinal, v) in state.views.withIndex()) {
            withStatement(SQL_INSERT_VIEW) { stmt ->
                stmt.bindText(1, v.id)
                stmt.bindLong(2, ordinal.toLong())
                stmt.bindText(3, ProtocolJson.encodeToString(v))
                stmt.step()
            }
        }

        execSql("DELETE FROM episode_state")
        for (fact in state.episodeStates.values) {
            upsertEpisodeStateRow(fact)
        }

        execSql("DELETE FROM download_rule")
        for (r in state.downloadRules) {
            withStatement(SQL_INSERT_DOWNLOAD_RULE) { stmt ->
                stmt.bindText(1, r.subscriptionId)
                stmt.bindText(2, r.deviceId)
                stmt.bindText(3, modeToDb(r.mode))
                bindNullableLong(stmt, 4, r.keepAtMost)
                bindNullableLong(stmt, 5, if (r.mode == DownloadMode.AllNew) r.since else null)
                stmt.step()
            }
        }

        execSql("DELETE FROM setting")
        state.listeningLog?.let { upsertSetting("listeningLog", ProtocolJson.encodeToString(it)) }
        upsertSetting("activePlaylistId", ProtocolJson.encodeToString(state.activePlaylistId))
        upsertSetting("playbackSettings", ProtocolJson.encodeToString(state.playbackSettings))
        state.trash?.let { upsertSetting("trash", ProtocolJson.encodeToString(it)) }
        state.trashDays?.let { upsertSetting("trashDays", ProtocolJson.encodeToString(it)) }
        state.audioSettings?.let { upsertSetting("audioSettings", ProtocolJson.encodeToString(it)) }
        state.playChoices?.let { upsertSetting("playChoices", ProtocolJson.encodeToString(it)) }
        state.feedRefreshMinutes?.let { upsertSetting("feedRefreshMinutes", ProtocolJson.encodeToString(it)) }
    }

    private fun persistState(previous: State?, next: State) {
        if (previous == null) {
            persistFullState(next)
            advanceDataVersion(readDataVersion())
            cachedState = next
            return
        }
        if (previous === next) return

        // 1. Playlists & entry_index
        if (previous.playlists !== next.playlists) {
            val prevById = HashMap<String, Pair<Int, Playlist>>(previous.playlists.size * 2)
            for ((ord, p) in previous.playlists.withIndex()) prevById[p.id] = ord to p
            val nextIds = HashSet<String>(next.playlists.size * 2)

            for ((ordinal, p) in next.playlists.withIndex()) {
                nextIds.add(p.id)
                val prev = prevById[p.id]
                if (prev == null) {
                    withStatement(SQL_INSERT_PLAYLIST) { stmt ->
                        stmt.bindText(1, p.id)
                        stmt.bindLong(2, ordinal.toLong())
                        stmt.bindText(3, ProtocolJson.encodeToString(p))
                        stmt.step()
                    }
                    for ((eOrd, e) in p.entries.withIndex()) insertEntryRow(p.id, e.episodeId, eOrd, e.position)
                } else {
                    val (prevOrd, prevP) = prev
                    if (prevP !== p && prevP != p) {
                        withStatement(SQL_UPDATE_PLAYLIST) { stmt ->
                            stmt.bindLong(1, ordinal.toLong())
                            stmt.bindText(2, ProtocolJson.encodeToString(p))
                            stmt.bindText(3, p.id)
                            stmt.step()
                        }
                        if (prevP.entries !== p.entries) {
                            syncPlaylistEntries(p.id, prevP.entries, p.entries)
                        }
                    } else if (prevOrd != ordinal) {
                        withStatement(SQL_UPDATE_PLAYLIST_ORD) { stmt ->
                            stmt.bindLong(1, ordinal.toLong())
                            stmt.bindText(2, p.id)
                            stmt.step()
                        }
                    }
                }
            }
            for (oldId in prevById.keys) {
                if (oldId !in nextIds) {
                    withStatement(SQL_DELETE_PLAYLIST) { stmt -> stmt.bindText(1, oldId); stmt.step() }
                    withStatement(SQL_DELETE_PLAYLIST_ENTRIES) { stmt -> stmt.bindText(1, oldId); stmt.step() }
                }
            }
        }

        // 2. Views
        if (previous.views !== next.views) {
            val prevById = HashMap<String, Pair<Int, View>>(previous.views.size * 2)
            for ((ord, v) in previous.views.withIndex()) prevById[v.id] = ord to v
            val nextIds = HashSet<String>(next.views.size * 2)
            for ((ordinal, v) in next.views.withIndex()) {
                nextIds.add(v.id)
                val prev = prevById[v.id]
                if (prev == null) {
                    withStatement(SQL_INSERT_VIEW) { stmt ->
                        stmt.bindText(1, v.id)
                        stmt.bindLong(2, ordinal.toLong())
                        stmt.bindText(3, ProtocolJson.encodeToString(v))
                        stmt.step()
                    }
                } else {
                    val (prevOrd, prevV) = prev
                    if (prevV !== v && prevV != v) {
                        withStatement(SQL_UPDATE_VIEW) { stmt ->
                            stmt.bindLong(1, ordinal.toLong())
                            stmt.bindText(2, ProtocolJson.encodeToString(v))
                            stmt.bindText(3, v.id)
                            stmt.step()
                        }
                    } else if (prevOrd != ordinal) {
                        withStatement(SQL_UPDATE_VIEW_ORD) { stmt ->
                            stmt.bindLong(1, ordinal.toLong())
                            stmt.bindText(2, v.id)
                            stmt.step()
                        }
                    }
                }
            }
            for (oldId in prevById.keys) {
                if (oldId !in nextIds) {
                    withStatement(SQL_DELETE_VIEW) { stmt -> stmt.bindText(1, oldId); stmt.step() }
                }
            }
        }

        // 3. Episode states
        if (previous.episodeStates !== next.episodeStates) {
            val prevMap = previous.episodeStates
            val nextMap = next.episodeStates
            for ((id, fact) in nextMap) {
                val prev = prevMap[id]
                if (prev !== fact && prev != fact) {
                    upsertEpisodeStateRow(fact)
                }
            }
            for (id in prevMap.keys) {
                if (id !in nextMap) {
                    withStatement(SQL_DELETE_EP_STATE) { stmt -> stmt.bindText(1, id); stmt.step() }
                }
            }
        }

        // 4. Download rules
        if (previous.downloadRules !== next.downloadRules && previous.downloadRules != next.downloadRules) {
            execSql("DELETE FROM download_rule")
            for (r in next.downloadRules) {
                withStatement(SQL_INSERT_DOWNLOAD_RULE) { stmt ->
                    stmt.bindText(1, r.subscriptionId)
                    stmt.bindText(2, r.deviceId)
                    stmt.bindText(3, modeToDb(r.mode))
                    bindNullableLong(stmt, 4, r.keepAtMost)
                    bindNullableLong(stmt, 5, if (r.mode == DownloadMode.AllNew) r.since else null)
                    stmt.step()
                }
            }
        }

        // 5. Settings (6 keys)
        if (previous.listeningLog !== next.listeningLog && previous.listeningLog != next.listeningLog) {
            upsertSetting("listeningLog", next.listeningLog?.let { ProtocolJson.encodeToString(it) })
        }
        if (previous.activePlaylistId != next.activePlaylistId) {
            upsertSetting("activePlaylistId", ProtocolJson.encodeToString(next.activePlaylistId))
        }
        if (previous.playbackSettings !== next.playbackSettings && previous.playbackSettings != next.playbackSettings) {
            upsertSetting("playbackSettings", ProtocolJson.encodeToString(next.playbackSettings))
        }
        if (previous.trash !== next.trash && previous.trash != next.trash) {
            upsertSetting("trash", next.trash?.let { ProtocolJson.encodeToString(it) })
        }
        if (previous.trashDays != next.trashDays) {
            upsertSetting("trashDays", next.trashDays?.let { ProtocolJson.encodeToString(it) })
        }
        if (previous.audioSettings != next.audioSettings) {
            upsertSetting("audioSettings", next.audioSettings?.let { ProtocolJson.encodeToString(it) })
        }
        if (previous.playChoices != next.playChoices) {
            upsertSetting("playChoices", next.playChoices?.let { ProtocolJson.encodeToString(it) })
        }
        if (previous.feedRefreshMinutes != next.feedRefreshMinutes) {
            upsertSetting("feedRefreshMinutes", next.feedRefreshMinutes?.let { ProtocolJson.encodeToString(it) })
        }

        advanceDataVersion(readDataVersion())
        cachedState = next
    }

    private fun syncPlaylistEntries(playlistId: String, prevEntries: List<Entry>, nextEntries: List<Entry>) {
        // Fast path: same length & same episodeId order (e.g., ReportPosition updates 1 entry's position)
        if (prevEntries.size == nextEntries.size) {
            var sameOrder = true
            for (i in nextEntries.indices) {
                if (prevEntries[i].episodeId != nextEntries[i].episodeId) {
                    sameOrder = false
                    break
                }
            }
            if (sameOrder) {
                for (i in nextEntries.indices) {
                    val ne = nextEntries[i]
                    if (prevEntries[i].position != ne.position) {
                        withStatement(SQL_UPDATE_ENTRY_POS) { stmt ->
                            stmt.bindDouble(1, ne.position)
                            stmt.bindText(2, playlistId)
                            stmt.bindText(3, ne.episodeId)
                            stmt.step()
                        }
                    }
                }
                return
            }
        }
        // General incremental diff for added/removed/reordered entries
        val prevById = HashMap<String, Pair<Int, Entry>>(prevEntries.size * 2)
        for ((ord, e) in prevEntries.withIndex()) prevById[e.episodeId] = ord to e
        val nextIds = HashSet<String>(nextEntries.size * 2)
        for ((ord, e) in nextEntries.withIndex()) {
            nextIds.add(e.episodeId)
            val prev = prevById[e.episodeId]
            if (prev == null) {
                insertEntryRow(playlistId, e.episodeId, ord, e.position)
            } else if (prev.first != ord || prev.second.position != e.position) {
                withStatement(SQL_UPDATE_ENTRY_ORD_POS) { stmt ->
                    stmt.bindLong(1, ord.toLong())
                    stmt.bindDouble(2, e.position)
                    stmt.bindText(3, playlistId)
                    stmt.bindText(4, e.episodeId)
                    stmt.step()
                }
            }
        }
        for (oldEpId in prevById.keys) {
            if (oldEpId !in nextIds) {
                withStatement(SQL_DELETE_ENTRY) { stmt ->
                    stmt.bindText(1, playlistId)
                    stmt.bindText(2, oldEpId)
                    stmt.step()
                }
            }
        }
    }

    private fun hasStoredState(): Boolean = withStatement("SELECT 1 FROM setting WHERE key = 'activePlaylistId'") { stmt ->
        stmt.step()
    }

    private fun loadStateFromDb(): State {
        val playlists = withStatement("SELECT doc FROM playlist ORDER BY ordinal") { stmt ->
            buildList {
                while (stmt.step()) add(ProtocolJson.decodeFromString<Playlist>(stmt.getText(0)))
            }
        }
        val views = withStatement("SELECT doc FROM view ORDER BY ordinal") { stmt ->
            buildList {
                while (stmt.step()) add(ProtocolJson.decodeFromString<View>(stmt.getText(0)))
            }
        }
        val episodeStates = withStatement("SELECT episode_id, played_source, starred FROM episode_state ORDER BY rowid") { stmt ->
            val map = LinkedHashMap<String, EpisodeState>()
            while (stmt.step()) {
                val id = stmt.getText(0)
                val played = if (stmt.isNull(1)) null else ProtocolJson.decodeFromString<Played>(stmt.getText(1))
                val starred = stmt.getLong(2) == 1L
                map[id] = EpisodeState(id, played, starred)
            }
            map
        }
        val downloadRules = withStatement("SELECT subscription_id, device_id, mode, keep_at_most, since FROM download_rule ORDER BY rowid") { stmt ->
            buildList {
                while (stmt.step()) {
                    add(
                        DownloadRule(
                            subscriptionId = stmt.getText(0),
                            deviceId = stmt.getText(1),
                            mode = modeFromDb(stmt.getText(2)),
                            keepAtMost = if (stmt.isNull(3)) null else stmt.getLong(3),
                            since = if (stmt.isNull(4)) null else stmt.getLong(4)
                        )
                    )
                }
            }
        }
        val settings = withStatement("SELECT key, value FROM setting ORDER BY rowid") { stmt ->
            val map = HashMap<String, String>(16)
            while (stmt.step()) map[stmt.getText(0)] = stmt.getText(1)
            map
        }
        return snapshotState(
            State(
                playlists = playlists,
                activePlaylistId = ProtocolJson.decodeFromString(settings.getValue("activePlaylistId")),
                episodeStates = episodeStates,
                views = views,
                downloadRules = downloadRules,
                playbackSettings = ProtocolJson.decodeFromString(settings.getValue("playbackSettings")),
                trash = settings["trash"]?.let { ProtocolJson.decodeFromString(it) },
                trashDays = settings["trashDays"]?.let { ProtocolJson.decodeFromString(it) },
                listeningLog = settings["listeningLog"]?.let { ProtocolJson.decodeFromString(it) },
                audioSettings = settings["audioSettings"]?.let { ProtocolJson.decodeFromString(it) },
                playChoices = settings["playChoices"]?.let { ProtocolJson.decodeFromString(it) },
                feedRefreshMinutes = settings["feedRefreshMinutes"]?.let { ProtocolJson.decodeFromString(it) }
            )
        )
    }

    @Synchronized
    fun saveState(state: State) = transaction {
        val snapshot = snapshotState(state)
        persistState(cachedState, snapshot)
    }

    @Synchronized
    fun loadState(): State {
        if (transactionDepth > 0) {
            checkExternalChanges()
            cachedState?.let { return it }
            val loaded = loadStateFromDb()
            advanceDataVersion(readDataVersion())
            cachedState = loaded
            return loaded
        }
        checkExternalChanges()
        cachedState?.let { return it }
        return readTransaction {
            checkExternalChanges()
            cachedState?.let { return@readTransaction it }
            val loaded = loadStateFromDb()
            advanceDataVersion(readDataVersion())
            cachedState = loaded
            loaded
        }
    }

    @Synchronized
    fun ensureState(defaults: PlaybackSettings = PlaybackSettings(1.0, 0.0, 0.0, false)): State = transaction {
        if (!hasStoredState()) {
            val initial = snapshotState(State.initial(defaults))
            persistState(null, initial)
            return@transaction initial
        }
        loadState()
    }

    /** Initial Library setup and its once-only marker commit together, even across process death. */
    @Synchronized
    fun initializeStandalone() = transaction {
        val state = loadState()
        if (getMeta("starterViewsMade") == null) {
            if (state.views.isEmpty()) {
                val next = state.copy(views = listOf(
                    View("starter-new-this-week", "New this week", ViewFilter(published = PublishedFilter.LastDays(7), played = PlayedFilter.Unplayed), ViewSort.PublishedDesc, null),
                    View("starter-under-30", "Under 30 minutes", ViewFilter(played = PlayedFilter.Unplayed, maxDuration = 1800.0), ViewSort.DurationAsc, null),
                    View("starter-starred", "Starred", ViewFilter(starred = true), ViewSort.PublishedDesc, null)
                ))
                persistState(state, next)
            }
            setMeta("starterViewsMade", "true")
        }
    }

    // A loan can stop before Rust opens the Library. Portable migration 7 commits the
    // backfill and all three triggers together. They keep working after Kotlin takes it back.
    // Check the current snapshot, since Rust can migrate an already open Library.
    private fun hasEpisodeTotals() = query("""
        SELECT count(*) AS n FROM sqlite_schema
        WHERE (type = 'table' AND name IN ('_podlist_migrations', 'episode_totals'))
           OR (type = 'trigger' AND tbl_name = 'episode'
               AND name IN ('episode_total_insert', 'episode_total_delete', 'episode_total_move'))
    """.trimIndent()).single()["n"] == 5L &&
        query("SELECT 1 FROM _podlist_migrations WHERE scope = 'portable' AND id = 7 AND name = 'episode_totals_by_subscription'").isNotEmpty()

    internal fun subscriptionRowsSql(): String {
        val counts = if (hasEpisodeTotals()) "episode_totals"
            else "(SELECT subscription_id, count(*) AS episodes FROM episode GROUP BY subscription_id)"
        return """
            SELECT s.*, f.failures AS refresh_failures, f.checked_at AS refresh_checked_at,
              COALESCE(ec.episodes, 0) AS episode_count, rm.value AS refreshed_at
            FROM subscription s
            LEFT JOIN ${owner().feedChecks} f ON f.subscription_id = s.id
            LEFT JOIN $counts ec ON ec.subscription_id = s.id
            LEFT JOIN sync_meta rm ON rm.key = 'feedRefreshed:' || s.id
            ORDER BY s.title COLLATE NOCASE, s.id
        """.trimIndent()
    }

    @Synchronized
    fun subscriptionRows(): List<Row> {
        val rows = queryRows(subscriptionRowsSql())
        val overrides = pendingSubscriptionOverrides().associateBy { it.subscriptionId }
        for (row in rows) {
            row["refreshed_at"] = (row["refreshed_at"] as? String)?.toLongOrNull()
            val override = overrides[row["id"] as String] ?: continue
            row["playback_settings"] = ProtocolJson.encodeToString(PlaybackSettingsOverride.serializer(), override.playbackSettings)
            row["played_threshold"] = override.playedThreshold
        }
        return rows
    }

    /** [partial] rows are the first of a list that is still being read. */
    data class PagedRows(val rows: List<Row>, val totalCount: Int, val partial: Boolean = false)

    @Synchronized
    fun evaluate(view: View, now: Long): List<Row> {
        val compiled = ViewQuery.compile(view.filter, view.sort, view.limit, now, canSearchIndex(view.filter)) { query(it).isNotEmpty() }
        return query(compiled.sql, compiled.params)
    }

    /** Evaluate a View with a bounded row cap while computing the true match count. */
    @Synchronized
    fun evaluatePaged(view: View, now: Long, pageLimit: Int): PagedRows {
        val ready = canSearchIndex(view.filter)
        val effectiveLimit = minOf(view.limit ?: Long.MAX_VALUE, pageLimit.toLong())
        val compiled = ViewQuery.compile(view.filter, view.sort, effectiveLimit, now, ready) { query(it).isNotEmpty() }
        val rows = query(compiled.sql, compiled.params)
        val total = if (rows.size < effectiveLimit) {
            rows.size
        } else {
            val countQuery = ViewQuery.compileCount(view.filter, now, ready)
            val rawTotal = (query(countQuery.sql, countQuery.params).single()["total"] as Number).toLong()
            minOf(view.limit ?: Long.MAX_VALUE, rawTotal).toInt()
        }
        return PagedRows(rows, total)
    }

    @Synchronized
    fun upsertLibrary(
        subscriptions: List<Subscription>,
        episodes: List<Episode>,
        cursor: Long? = null,
        initialSyncPending: Boolean? = null,
    ) = transaction {
        if (cursor != null) requireKotlinOwner()
        for (s in subscriptions) {
            val web = s.websiteUrl as? WebsiteUrl.Published
            val sql = if (web != null) SQL_UPSERT_SUB_WITH_WEB else SQL_UPSERT_SUB_NO_WEB
            withStatement(sql) { stmt ->
                stmt.bindText(1, s.id)
                stmt.bindText(2, s.feedUrl)
                stmt.bindText(3, s.title)
                stmt.bindText(4, Mentions.fold(s.title))
                bindNullableText(stmt, 5, s.author)
                bindNullableText(stmt, 6, s.description)
                bindNullableText(stmt, 7, s.artwork?.url)
                stmt.bindLong(8, s.subscribedAt)
                bindNullableLong(stmt, 9, s.unsubscribedAt)
                bindNullableDouble(stmt, 10, s.playedThreshold)
                stmt.bindText(11, ProtocolJson.encodeToString(s.playbackSettings))
                if (web != null) bindNullableText(stmt, 12, web.value)
                stmt.step()
            }
        }
        for (e in episodes) {
            val web = e.websiteUrl as? WebsiteUrl.Published
            val sql = if (web != null) SQL_UPSERT_EP_WITH_WEB else SQL_UPSERT_EP_NO_WEB
            val chaptersJson = if (e.chapters.isEmpty()) "[]" else ProtocolJson.encodeToString(e.chapters)
            withStatement(sql) { stmt ->
                stmt.bindText(1, e.id)
                stmt.bindText(2, e.subscriptionId)
                stmt.bindText(3, e.guid)
                stmt.bindText(4, e.title)
                stmt.bindText(5, Mentions.fold(e.title))
                stmt.bindText(6, Mentions.fold(e.description))
                stmt.bindText(7, e.description)
                stmt.bindLong(8, e.published)
                bindNullableDouble(stmt, 9, e.duration)
                stmt.bindText(10, e.audioUrl)
                bindNullableText(stmt, 11, e.artwork?.url)
                stmt.bindText(12, chaptersJson)
                bindNullableLong(stmt, 13, e.audioUpdatedAt)
                if (web != null) bindNullableText(stmt, 14, web.value)
                stmt.step()
            }
        }
        cursor?.let {
            setMeta("catalogueCursor", it.toString())
            setMeta("catalogueReaderV6", "true")
        }
        if (initialSyncPending != null) {
            setMeta("catalogueInitialSyncPending", if (initialSyncPending) "true" else "false")
            if (!initialSyncPending) setMeta("catalogueInitialSyncComplete", "true")
        }
    }

    @Synchronized
    fun getMeta(key: String): String? = withStatement(SQL_GET_META) { stmt ->
        stmt.bindText(1, key)
        if (stmt.step() && !stmt.isNull(0)) stmt.getText(0) else null
    }

    @Synchronized
    fun setMeta(key: String, value: String) {
        withStatement(SQL_SET_META) { stmt ->
            stmt.bindText(1, key)
            stmt.bindText(2, value)
            stmt.step()
        }
        if (key == "confirmedState") cachedConfirmedState = null
        else if (key == "seenOperations") cachedSeenOperations = null
    }

    /** One durable edit: stable id, increasing sequence, outbox, optimistic State and indexes. */
    @Synchronized
    fun record(change: Change, recordedAt: Long, id: String = UUID.randomUUID().toString()): Operation =
        recordAll(listOf(change), recordedAt, listOf(id)).first()

    /** Whether the server, as it last answered, knows this kind of change. */
    fun accepts(change: Change): Boolean = acceptsAll(listOf(change))
    private fun acceptsAll(changes: List<Change>): Boolean {
        if (standalone) return true
        val version = getMeta("serverProtocolVersion")?.toIntOrNull() ?: SyncProtocol.LegacyVersion
        return changes.all { SyncProtocol.minimumVersion(it) <= version }
    }

    /** Related changes (such as New Playlist + Add) either all commit or all roll back.
     * Local restores may also record a RenamePlaylist; remote replay never expands changes.
     */
    @Synchronized
    fun recordAll(
        changes: List<Change>,
        recordedAt: Long,
        ids: List<String> = changes.map { UUID.randomUUID().toString() },
        triggerSync: Boolean = true
    ): List<Operation> {
        require(ids.size == changes.size)
        if (changes.isEmpty()) return emptyList()
        if (!acceptsAll(changes)) throw UnsupportedServerChange()
        val result = transaction {
            val writer = requireWriter()
            val deviceId = getMeta("deviceId") ?: UUID.randomUUID().toString().also { setMeta("deviceId", it) }
            val sequence = getMeta(writer.sequence)?.toLong() ?: 0L
            val initialState = loadState()
            var state = initialState
            var nextSequence = sequence
            val insertOpSql = if (standalone) "INSERT INTO local_operation (id, operation) VALUES (?, ?)" else "INSERT INTO outbox (id, operation) VALUES (?, ?)"
            val operations = changes.flatMapIndexed { index, requested ->
                val expanded = if (requested is Change.RestorePlaylist) PlaylistRestores.changes(state, requested, recordedAt) else listOf(requested)
                expanded.mapIndexed { part, change ->
                    val operation = Operation(if (part == 0) ids[index] else UUID.randomUUID().toString(), deviceId, nextSequence++, recordedAt, change)
                    execSql(insertOpSql, listOf(operation.id, operation.encode()))
                    if (standalone) when (change) {
                        is Change.SetSubscriptionOverrides -> execSql("UPDATE subscription SET playback_settings = ?, played_threshold = ? WHERE id = ?", listOf(ProtocolJson.encodeToString(change.playbackSettings), change.playedThreshold, change.subscriptionId))
                        is Change.MarkSubscriptionPlayed -> {
                            val episodeIds = withStatement("SELECT id FROM episode WHERE subscription_id = ? ORDER BY published ASC") { stmt ->
                                stmt.bindText(1, change.subscriptionId)
                                buildList { while (stmt.step()) add(stmt.getText(0)) }
                            }
                            for (episode in episodeIds) {
                                if (state.episodeStates[episode]?.played == null) {
                                    val concrete = operation.copy(id = "${operation.id}:$episode", change = Change.MarkPlayed(episode, PlayedSource.User))
                                    execSql("INSERT INTO local_operation (id, operation) VALUES (?, ?)", listOf(concrete.id, concrete.encode()))
                                    state = StateRules.apply(state, concrete.change, recordedAt)
                                }
                            }
                        }
                        else -> Unit
                    }
                    state = StateRules.apply(state, change, recordedAt)
                    operation
                }
            }
            setMeta(writer.sequence, nextSequence.toString())
            persistState(initialState, state)
            operations
        }
        notifyChanged()
        if (triggerSync) onEdit?.invoke()
        return result
    }

    @Synchronized
    fun outbox(): List<Operation> = withStatement("SELECT operation FROM outbox ORDER BY seq") { stmt ->
        buildList {
            while (stmt.step()) add(Operation.decode(stmt.getText(0)))
        }
    }

    /** Coalesces consecutive reports while preserving Timeline points and the final position in each run.
     * Consecutive RecordListening operations are merged without reordering across other operation types.
     * Rows already attempted in a push stay untouched so retries preserve their IDs and payloads.
     */
    @Synchronized
    fun coalesceOutbox(): List<Operation> = transaction {
        requireWriter()
        val current = outbox()
        if (current.size < 2) return@transaction current
        val pushedSeq = getMeta("pushedOutboxSeq")?.toLong() ?: 0L
        val attempted = withStatement("SELECT COUNT(*) FROM outbox WHERE seq <= ?") { stmt ->
            stmt.bindLong(1, pushedSeq)
            check(stmt.step())
            stmt.getLong(0).toInt()
        }
        val merged = current.take(attempted).toMutableList()
        val deletedIds = mutableListOf<String>()
        val updated = mutableListOf<Operation>()
        val timelinePointIds by lazy(LazyThreadSafetyMode.NONE) { outboxTimelinePointIds(current) }
        var i = attempted
        while (i < current.size) {
            val first = current[i]
            when (val change = first.change) {
                is Change.ReportPosition -> {
                    var j = i + 1
                    while (j < current.size) {
                        val next = current[j].change
                        val previous = current[j - 1]
                        if (next !is Change.ReportPosition || next.playlistId != change.playlistId ||
                            next.episodeId != change.episodeId || next.listenedAt < (previous.change as Change.ReportPosition).listenedAt ||
                            current[j].recordedAt < previous.recordedAt) break
                        j++
                    }
                    if (j - i == 1) {
                        merged += first
                    } else {
                        val keptIndices = (i until j - 1).filter { current[it].id in timelinePointIds } + (j - 1)
                        var start = i
                        for ((index, kept) in keptIndices.withIndex()) {
                            val end = keptIndices.getOrElse(index + 1) { j }
                            val operation = current[kept]
                            if (end - start == 1) {
                                merged += operation
                            } else {
                                val listening = Listening.coalesce((start until end).flatMap {
                                    (current[it].change as Change.ReportPosition).listening.orEmpty()
                                })
                                val position = operation.change as Change.ReportPosition
                                val coalesced = operation.copy(change = position.copy(listening = listening.takeIf { it.isNotEmpty() }))
                                for (k in start until end) if (k != kept) deletedIds += current[k].id
                                updated += coalesced
                                merged += coalesced
                            }
                            start = end
                        }
                    }
                    i = j
                }
                is Change.RecordListening -> {
                    var j = i + 1
                    while (j < current.size && current[j].change is Change.RecordListening) j++
                    if (j - i == 1) {
                        merged += first
                    } else {
                        val run = current.subList(i, j)
                        val last = run.last()
                        val combined = Listening.coalesce(run.flatMap { (it.change as Change.RecordListening).amounts })
                        val coalesced = last.copy(change = Change.RecordListening(combined))
                        for (k in 0 until run.size - 1) deletedIds += run[k].id
                        updated += coalesced
                        merged += coalesced
                    }
                    i = j
                }
                else -> {
                    merged += first
                    i++
                }
            }
        }
        if (deletedIds.isNotEmpty()) {
            for (id in deletedIds) execSql("DELETE FROM outbox WHERE id = ?", listOf(id))
            for (op in updated) execSql("UPDATE outbox SET operation = ? WHERE id = ?", listOf(op.encode(), op.id))
        }
        merged
    }

    private fun outboxTimelinePointIds(outbox: List<Operation>): Set<String> = buildSet {
        // Use the same reducer as sync, including the confirmed Timeline and earlier pending edits.
        // Listening totals don't affect which reports become points.
        val state = (confirmedState() ?: State.initial()).copy(listeningLog = null)
        val changes = outbox.asSequence().map { operation ->
            when (val change = operation.change) {
                is Change.ReportPosition -> operation.copy(change = change.copy(listening = null))
                is Change.RecordListening -> operation.copy(change = Change.RecordListening(emptyList()))
                else -> operation
            }
        }
        StateRules.replay(state, changes.asIterable(), onTimelinePoint = { add(it.id) })
    }

    /** Rust doesn't record what it sends, so call this wherever it may have sent the queue. */
    internal fun markOutboxPushAttempted() = transaction {
        outbox().lastOrNull()?.let { markOutboxPushAttempted(it.id) }
    }

    /** The batch is an ordered prefix. Edits recorded after it was read have higher row sequences. */
    internal fun markOutboxPushAttempted(lastId: String) = transaction {
        val seq = query("SELECT seq FROM outbox WHERE id = ?", listOf(lastId)).single()["seq"] as Long
        val previous = getMeta("pushedOutboxSeq")?.toLong() ?: 0L
        if (seq > previous) setMeta("pushedOutboxSeq", seq.toString())
    }

    @Synchronized
    fun confirmedState(): State? {
        if (transactionDepth > 0) {
            checkExternalChanges()
            cachedConfirmedState?.let { return it }
            val loaded = getMeta("confirmedState")?.let(State::decode)?.let(::snapshotState)
            advanceDataVersion(readDataVersion())
            cachedConfirmedState = loaded
            return loaded
        }
        checkExternalChanges()
        cachedConfirmedState?.let { return it }
        return readTransaction {
            checkExternalChanges()
            cachedConfirmedState?.let { return@readTransaction it }
            val loaded = getMeta("confirmedState")?.let(State::decode)?.let(::snapshotState)
            advanceDataVersion(readDataVersion())
            cachedConfirmedState = loaded
            loaded
        }
    }

    private fun loadSeenOperations(): Set<String> {
        checkExternalChanges()
        cachedSeenOperations?.let { return it }
        val loaded = getMeta("seenOperations")?.let { ProtocolJson.decodeFromString<Set<String>>(it) }.orEmpty()
        advanceDataVersion(readDataVersion())
        cachedSeenOperations = loaded
        return loaded
    }

    // Confirmed State and userCursor are deliberately separate from optimistic State and catalogueCursor.
    @Synchronized
    fun saveConfirmed(state: State, cursor: Long) = transaction {
        val snapshot = snapshotState(state)
        setMeta("confirmedState", snapshot.encode())
        setMeta("userCursor", cursor.toString())
        advanceDataVersion(readDataVersion())
        cachedConfirmedState = snapshot
    }

    // A single repository observer wakes both UI readers and the lifecycle scheduler.
    @Volatile var onChanged: (() -> Unit)? = null
    @Volatile var onEdit: (() -> Unit)? = null
    fun notifyChanged() { onChanged?.invoke() }

    @Synchronized
    fun installation(): Device = transaction {
        val id = getMeta("deviceId") ?: UUID.randomUUID().toString().also { setMeta("deviceId", it) }
        val at = getMeta("registeredAt")?.toLong() ?: System.currentTimeMillis().also { setMeta("registeredAt", it.toString()) }
        Device(id, "PodList Android", DeviceKind.Android, at)
    }

    /** Acknowledgement, confirmed State, deduplication, cursor and optimistic rebuild commit together. */
    @Synchronized
    fun commitPull(page: PullPage, sent: List<Operation>) {
        requireKotlinOwner()
        if (page.operations.isEmpty() && page.snapshot == null && sent.isEmpty()) {
            val cursorText = page.cursor.toString()
            val existingCursor = getMeta("userCursor")
            if (existingCursor == cursorText) return
            if (existingCursor != null && getMeta("confirmedState") != null) {
                setMeta("userCursor", cursorText)
                return
            }
        }
        transaction {
            requireKotlinOwner() // It may have been lent since the check above.
            val seen = if (page.snapshot != null) emptySet() else loadSeenOperations()
            val baseState = page.snapshot ?: confirmedState() ?: State.initial()
            val replayed = StateRules.replay(baseState, page.operations, seen)
            for (operation in sent) execSql("DELETE FROM outbox WHERE id = ?", listOf(operation.id))
            setMeta("confirmedState", replayed.state.encode())
            setMeta("seenOperations", ProtocolJson.encodeToString(replayed.applied))
            setMeta("userCursor", page.cursor.toString())
            advanceDataVersion(readDataVersion())
            cachedConfirmedState = replayed.state
            cachedSeenOperations = replayed.applied
            val pending = outbox()
            val optimistic = if (pending.isEmpty()) replayed.state else StateRules.replay(replayed.state, pending).state
            val previous = cachedState ?: if (hasStoredState()) loadStateFromDb() else null
            persistState(previous, optimistic)
        }
        notifyChanged()
    }

    /** Closes Rust's side first. Both leave the Library as it is, lent or not. */
    override fun close() {
        portable?.close()
        closeConnection()
    }

    @Synchronized
    private fun closeConnection() {
        val statements = statementCache.values.toList()
        statementCache.clear()
        cacheEnabled = false
        for (stmt in statements) runCatching { stmt.close() }
        runCatching { dataVersionStmt?.close() }
        dataVersionStmt = null
        connection.close()
    }
}
