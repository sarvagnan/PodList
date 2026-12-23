package app.podlist.data

import app.podlist.domain.Change
import app.podlist.domain.Operation
import app.podlist.domain.ProtocolJson
import app.podlist.domain.State
import java.security.MessageDigest
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.encodeToString

/*
 * Lends this Library to Rust's `CoreLibrary` and takes it back. [PortableLibrary] decides when.
 *
 * Both clients share the catalogue, State, outbox and State cursor. Each keeps its own sequence,
 * catalogue cursor and feed checks, so exactly one of them may write at a time and those values are
 * copied when that changes. [HandoffKey] records whose turn it is and what both sides held then.
 * A side that moved out of turn is refused, never merged: neither cursor nor check says which is right.
 *
 * Rust reads the record too. It opens a Library only while it is lent, and checks inside each write
 * that this is still the loan it opened. An older `CoreLibrary`, or a late answer from a server or
 * publisher, can't change a Library that has been taken back, even once it is lent again. Close
 * `CoreLibrary` first all the same: whatever it still has to write is lost.
 *
 * The app's own [LocalDatabase] can join a loan with [joinLoan]. It then edits beside Rust, in its own
 * transactions but under Rust's names ([Writer]), so there is still one sequence and one record of
 * feed checks. Any other connection stays refused.
 *
 * [NativeProfileKey] makes Rust commit as durably as Kotlin and add standalone edits to
 * `local_operation`, which is what a bring-over sends.
 */

/** The Library is unchanged, and still belongs to whoever owned it. */
class PortableHandoffRefused(message: String, cause: Throwable? = null) : IllegalStateException(message, cause)

private const val HandoffKey = "portableHandoff"
private const val NativeProfileKey = "nativeProfile"

/** Rust's portable migration 4, which it skips when the table exists. */
private const val CreateFeedPoll = """CREATE TABLE IF NOT EXISTS feed_poll (
                subscription_id TEXT PRIMARY KEY REFERENCES subscription (id) ON DELETE CASCADE,
                checked_at INTEGER,
                failures INTEGER NOT NULL DEFAULT 0,
                etag TEXT,
                last_modified TEXT
            )"""

@Serializable
private enum class Owner { Kotlin, Rust }

/** What each client stores under its own names. Cursors are only ever compared for equality or refused. */
@Serializable
private data class Counters(val sequence: Long, val catalogueCursor: Long?, val feeds: String)

/** Where `local_operation` ended when the Library was lent. Only a standalone Library's may grow. */
@Serializable
private data class History(val standalone: Boolean, val rows: Long, val lastRow: Long) {
    val profile get() = if (standalone) "standalone" else "paired"
}

/**
 * [history] is missing from a Library lent before Rust could add to it. [generation] counts the
 * loans: without it two loans with nothing in between would look alike to Rust. It is only 0 in a
 * record from before Rust checked, which Rust refuses until the Library is lent again.
 */
@Serializable
private data class Handoff(
    val owner: Owner, val agreed: Counters, val deviceId: String?, val userCursor: Long?, val history: History? = null,
    val generation: Long = 0
)

private fun refuse(message: String): Nothing = throw PortableHandoffRefused(message)

private fun LocalDatabase.handoff(): Handoff? = getMeta(HandoffKey)?.let {
    try { ProtocolJson.decodeFromString<Handoff>(it) }
    catch (error: SerializationException) { throw PortableHandoffRefused("The record of who owns this Library is unreadable", error) }
}

/** Both clients would read an unreadable value as zero and start again. */
private fun LocalDatabase.number(key: String): Long? =
    getMeta(key)?.let { it.toLongOrNull()?.takeIf { n -> n >= 0 } ?: refuse("$key isn't a number") }

private fun LocalDatabase.has(table: String) =
    query("SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = ?", listOf(table)).isNotEmpty()

private fun LocalDatabase.forget(key: String) = execute("DELETE FROM sync_meta WHERE key = ?", listOf(key))

private fun LocalDatabase.feedChecks(table: String): String {
    val rows = if (!has(table)) emptyList() else
        query("SELECT subscription_id, checked_at, failures, etag, last_modified FROM $table ORDER BY subscription_id")
            .map { row -> row.values.map { it?.toString() } }
    return MessageDigest.getInstance("SHA-256").digest(ProtocolJson.encodeToString(rows).toByteArray())
        .joinToString("") { "%02x".format(it) }
}

// Without the reader marker Kotlin replays the catalogue from the start, whatever cursor it saved.
private fun LocalDatabase.kotlinCounters() = Counters(number("sequence") ?: 0,
    if (getMeta("catalogueReaderV6") == "true") number("catalogueCursor") else null, feedChecks("feed_state"))

private fun LocalDatabase.rustCounters() =
    Counters(number("nextSequence") ?: 0, number("libraryCursor"), feedChecks("feed_poll"))

private fun LocalDatabase.requireUnusedSequence(next: Long) {
    if (outbox().any { it.sequence >= next }) refuse("A queued edit already uses sequence $next or later")
}

private fun LocalDatabase.isStandaloneLibrary() = standalone ||
    (getMeta("starterViewsMade") != null && getMeta("registered") != "true" && getMeta("userCursor") == null)

private fun LocalDatabase.history(standalone: Boolean, through: Long = Long.MAX_VALUE) =
    query("SELECT count(*) AS n, COALESCE(max(seq), 0) AS last FROM local_operation WHERE seq <= ?", listOf(through)).single()
        .let { History(standalone, it["n"] as Long, it["last"] as Long) }

private fun LocalDatabase.looksPaired() =
    getMeta("registered") == "true" || getMeta("userCursor") != null || outbox().isNotEmpty()

/**
 * Bring-over must find each of Rust's edits once and in order, or it would send the server a
 * different Library from the one on this Device.
 */
private fun LocalDatabase.requireWholeHistory(lent: Handoff, history: History, next: Long) {
    if (getMeta(NativeProfileKey) != history.profile) refuse("Rust no longer knew this was a ${history.profile} Library")
    if (history(history.standalone, history.lastRow) != history) refuse("Older standalone edits changed while Rust had the Library")
    val added = query("SELECT id, operation FROM local_operation WHERE seq > ? ORDER BY seq", listOf(history.lastRow))
    if (!history.standalone) {
        if (added.isNotEmpty()) refuse("Rust made standalone edits in a paired Library")
        return
    }
    if (looksPaired()) refuse("Rust used a standalone Library as a paired one")
    val deviceId = lent.deviceId ?: getMeta("deviceId")
    var expected = lent.agreed.sequence
    var requested: Operation? = null
    for (row in added) {
        val edit = try { Operation.decode(row["operation"] as String) }
        catch (error: IllegalArgumentException) { throw PortableHandoffRefused("A standalone edit by Rust is unreadable", error) }
        if (edit.id != row["id"] || edit.deviceId != deviceId) refuse("A standalone edit by Rust isn't this Device's")
        // Marking a Podcast Played also records each Episode it marked, under the same sequence.
        val marked = edit.change as? Change.MarkPlayed
        val part = marked != null && requested?.change is Change.MarkSubscriptionPlayed &&
            edit.sequence == requested.sequence && edit.id == "${requested.id}:${marked.episodeId}"
        if (part) continue
        if (edit.sequence != expected) refuse("A standalone edit by Rust is missing or repeated")
        requested = edit
        expected++
    }
    if (expected != next) refuse("A standalone edit by Rust is missing")
}

/** Where the client that has the Library now keeps what the two clients name differently. */
internal enum class Writer(val sequence: String, val feedChecks: String, val feedError: String) {
    Kotlin("sequence", "feed_state", "last_error"),
    /** Rust keeps no error text. */
    Rust("nextSequence", "feed_poll", "NULL")
}

/** For reads. A Library with an unreadable record is read as Kotlin's, and refused when written. */
internal fun LocalDatabase.owner(): Writer =
    if (runCatching { handoff() }.getOrNull()?.owner == Owner.Rust) Writer.Rust else Writer.Kotlin

/** Lets this connection edit for as long as this loan lasts. */
internal fun LocalDatabase.joinLoan() {
    val lent = handoff()?.takeIf { it.owner == Owner.Rust } ?: refuse("This Library isn't lent to Rust")
    joinedLoan = lent.generation
}

/** Call inside the transaction of a write that uses a sequence or feed check, and use the names it returns. */
internal fun LocalDatabase.requireWriter(): Writer {
    val handoff = handoff()
    if (handoff?.owner == Owner.Rust && handoff.generation == joinedLoan) return Writer.Rust
    requireKotlinOwner()
    return Writer.Kotlin
}

/**
 * Call inside the transaction of a write that moves a cursor. Only Kotlin's own sync does.
 * This is what makes an interrupted handoff safe: Kotlin can't sync until the Library is returned.
 */
internal fun LocalDatabase.requireKotlinOwner() {
    val handoff = handoff() ?: return
    if (handoff.owner == Owner.Rust) refuse("This Library is lent to Rust. Take it back before changing it here")
    if ((number("nextSequence") ?: 0) != handoff.agreed.sequence || number("libraryCursor") != handoff.agreed.catalogueCursor)
        refuse("Rust changed this Library after it was taken back")
}

/**
 * Lends the Library to Rust, which refuses a file as Kotlin leaves it. Every Kotlin table, key and
 * migration record stays. Repeating the call changes nothing, however far Rust has got.
 *
 * Returns false, changing nothing, while [LocalDatabase.pendingSearchUpgrade] has work left:
 * Rust can't tell which Episodes a partly built index covers.
 */
internal fun LocalDatabase.prepareForPortableLibrary(): Boolean = transaction {
    if (!searchReady()) return@transaction false
    val previous = handoff()
    val kotlin = kotlinCounters()
    if (previous?.owner == Owner.Rust) {
        if (kotlin != previous.agreed) refuse("Kotlin changed this Library while it was lent to Rust")
        return@transaction true
    }
    val untouched = previous?.agreed ?: Counters(0, null, feedChecks("no such table"))
    if (rustCounters() != untouched) refuse("Rust changed this Library while Kotlin owned it")
    if (bringOverPending()) refuse("A bring-over is still running")
    // An older Rust build kept only part of these edits where a bring-over can find them.
    if (getMeta("playlistLogNext") != null) refuse("Rust made standalone edits that Kotlin can't bring over")
    val standalone = isStandaloneLibrary()
    if (standalone && looksPaired()) refuse("This Library is both standalone and paired")
    requireUnusedSequence(kotlin.sequence)

    // Rust drops these triggers by its own names, then installs its own versions.
    for (sql in AndroidPerfMigrations.episodeTriggers(false)) {
        val (android, portable) = AndroidPerfMigrations.portableTriggerNames.entries.single { it.key in sql }
        if (query("SELECT 1 FROM sqlite_schema WHERE type = 'trigger' AND name = ?", listOf(android)).isEmpty()) continue
        execute("DROP TRIGGER $android")
        execute(sql.replace(android, portable))
    }

    // Kotlin has run the same shared migrations. Without this record Rust loads every Episode's
    // notes into memory and rewrites each row to fold it again.
    execute("CREATE TABLE IF NOT EXISTS _podlist_migrations (scope TEXT NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (scope, id))")
    execute("INSERT OR IGNORE INTO _podlist_migrations SELECT scope, id, name FROM android_migration WHERE scope = 'shared'")

    setMeta("nextSequence", kotlin.sequence.toString())
    if (kotlin.catalogueCursor == null) forget("libraryCursor") else setMeta("libraryCursor", kotlin.catalogueCursor.toString())
    if (hasCompletedLibrarySync()) setMeta("librarySyncCompleted", "true") else forget("librarySyncCompleted")
    if (getMeta("deviceRegisteredAt") == null) getMeta("registeredAt")?.let { setMeta("deviceRegisteredAt", it) }
    // Before the first pull Kotlin rebuilds from an empty State. Rust would start from the
    // optimistic one, and count listening queued by either client twice.
    if (getMeta("confirmedState") == null && !standalone) setMeta("confirmedState", State.initial().encode())
    val history = history(standalone)
    setMeta(NativeProfileKey, history.profile)

    execute(CreateFeedPoll)
    execute("DELETE FROM feed_poll")
    execute("""INSERT INTO feed_poll (subscription_id, checked_at, failures, etag, last_modified)
        SELECT subscription_id, checked_at, failures, etag, last_modified FROM feed_state""")

    setMeta(HandoffKey, ProtocolJson.encodeToString(Handoff(Owner.Rust, kotlin, getMeta("deviceId"), number("userCursor"), history,
        generation = (previous?.generation ?: 0) + 1)))
    true
}

/**
 * Takes the Library back. From here Rust can't change it, open or not. Repeating the call changes nothing, so a
 * late retry can't put back values Kotlin has since moved past.
 *
 * A standalone Library is refused if `local_operation` doesn't hold every edit Rust made: bringing
 * it over to a server later would lose the others.
 */
internal fun LocalDatabase.returnFromPortableLibrary() {
    val returned = transaction {
        val lent = handoff()?.takeIf { it.owner == Owner.Rust } ?: return@transaction false
        if (kotlinCounters() != lent.agreed) refuse("Kotlin changed this Library while it was lent to Rust")
        val rust = rustCounters()
        if (lent.deviceId != null && getMeta("deviceId") != lent.deviceId) refuse("The Library now belongs to another Device")
        if (rust.sequence < lent.agreed.sequence) refuse("Rust's sequence moved backwards")
        // Either would replay changes this Library already holds. Sync refuses such a page too.
        if (lent.agreed.catalogueCursor != null && (rust.catalogueCursor ?: -1) < lent.agreed.catalogueCursor) refuse("Rust's catalogue cursor moved backwards")
        if (lent.userCursor != null && (number("userCursor") ?: -1) < lent.userCursor) refuse("The State cursor moved backwards")
        if (getMeta("playlistLogNext") != null || (lent.history == null && isStandaloneLibrary() && rust.sequence != lent.agreed.sequence))
            refuse("Rust made standalone edits that Kotlin can't bring over")
        lent.history?.let { requireWholeHistory(lent, it, rust.sequence) }
        if (getMeta("deferSearch") != null || (has("episode_search_pending") && query("SELECT 1 FROM episode_search_pending LIMIT 1").isNotEmpty()))
            refuse("Rust hasn't finished indexing Episodes")
        requireUnusedSequence(rust.sequence)

        setMeta("sequence", rust.sequence.toString())
        if (rust.catalogueCursor != null) {
            val completed = getMeta("librarySyncCompleted") == "true"
            setMeta("catalogueCursor", rust.catalogueCursor.toString())
            setMeta("catalogueReaderV6", "true")
            setMeta("catalogueInitialSyncPending", (!completed).toString())
            if (completed) setMeta("catalogueInitialSyncComplete", "true")
        }
        if (getMeta("registeredAt") == null) getMeta("deviceRegisteredAt")?.let { setMeta("registeredAt", it) }
        // Rust doesn't record what it tried to push. Merging a report the server already has into a
        // later one would count its listening twice, so treat the whole queue as sent.
        markOutboxPushAttempted()
        takeFeedChecks()
        forget(NativeProfileKey)

        setMeta(HandoffKey, ProtocolJson.encodeToString(Handoff(Owner.Kotlin, rust, getMeta("deviceId"), number("userCursor"),
            generation = lent.generation)))
        true
    }
    if (returned) notifyChanged()
}

/** Rust keeps no error text, so only a feed it didn't check again keeps the text Kotlin saved. */
private fun LocalDatabase.takeFeedChecks() {
    execute("""INSERT INTO sync_meta (key, value)
        SELECT 'feedRefreshed:' || p.subscription_id, CAST(p.checked_at AS TEXT)
        FROM feed_poll p LEFT JOIN feed_state f ON f.subscription_id = p.subscription_id
        WHERE p.failures = 0 AND p.checked_at IS NOT NULL AND p.checked_at IS NOT f.checked_at
        ON CONFLICT (key) DO UPDATE SET value = excluded.value""")
    execute("""INSERT INTO feed_state (subscription_id, checked_at, failures, etag, last_modified)
        SELECT subscription_id, checked_at, failures, etag, last_modified FROM feed_poll WHERE true
        ON CONFLICT (subscription_id) DO UPDATE SET checked_at = excluded.checked_at, failures = excluded.failures,
            etag = excluded.etag, last_modified = excluded.last_modified, last_error = NULL
        WHERE feed_state.checked_at IS NOT excluded.checked_at OR feed_state.failures IS NOT excluded.failures
            OR feed_state.etag IS NOT excluded.etag OR feed_state.last_modified IS NOT excluded.last_modified""")
}
