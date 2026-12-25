package app.podlist.data

import app.podlist.domain.*
import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.nio.file.Path
import java.util.concurrent.CancellationException
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlin.test.*
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.*
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Timeout
import org.junit.jupiter.api.io.TempDir
import uniffi.podlist_core_ffi.CoreEpisodeList
import uniffi.podlist_core_ffi.CoreFfiException
import uniffi.podlist_core_ffi.CoreReadFailure

private const val Installation = "android-installation"
private const val Clock = 1_790_000_000_000L

/** A server with an ordered log and a paged catalogue, which ignores repeated Operations. */
private class HomeServer(val count: Int = 0, val pageSize: Int = 50, private val notes: (Int) -> String = { "Notes on number$it" }) : AutoCloseable {
    val requests = CopyOnWriteArrayList<String>()
    val log = CopyOnWriteArrayList<Operation>()
    val repeated = CopyOnWriteArrayList<String>()
    val tokens = CopyOnWriteArrayList<String?>()
    /** Requests that begin with the key are answered with the status. */
    val failing = java.util.concurrent.ConcurrentHashMap<String, Int>()
    @Volatile var before: ((String) -> Unit)? = null
    @Volatile var protocol = 12
    @Volatile var pull: String? = null
    /** What it finds for any search, instead of looking in the titles. */
    @Volatile var found: List<Episode>? = null
    val podcast = Subscription("pod", "https://example.test/feed", "Café Science", null, null, null, 1, null, null, PlaybackSettingsOverride())
    val episodes = CopyOnWriteArrayList((0 until count).map(::episode))
    private val threads = Executors.newCachedThreadPool()
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
        executor = threads
        createContext("/") { exchange ->
            val request = "${exchange.requestMethod} ${exchange.requestURI}"
            val body = exchange.requestBody.readBytes().decodeToString()
            requests += request
            tokens += exchange.requestHeaders.getFirst("Authorization")
            before?.invoke(request)
            val status = failing.entries.firstOrNull { request.startsWith(it.key) }?.value ?: 200
            val reply = if (status == 200) reply(request, body).toByteArray() else ByteArray(0)
            exchange.sendResponseHeaders(status, if (reply.isEmpty()) -1 else reply.size.toLong())
            exchange.responseBody.use { it.write(reply) }
        }
        start()
    }
    val origin = "http://127.0.0.1:${server.address.port}"

    fun episode(i: Int) = Episode("ep-$i", "pod", "guid-$i", if (i % 10 == 3) "Quasar Ünïcode $i" else "Episode $i", notes(i),
        1_000_000L - i, 60.0 * (i % 90 + 1), "https://example.test/$i.mp3", null, emptyList(), null)

    private fun reply(request: String, body: String): String {
        val since = request.substringAfter("since=", "0").toIntOrNull() ?: 0
        return when {
            request == "GET /api/health" -> """{"status":"ok","protocolVersion":$protocol}"""
            request == "POST /api/devices" -> body
            request == "POST /api/sync/push" -> {
                for (operation in ProtocolJson.decodeFromJsonElement<List<Operation>>(Json.parseToJsonElement(body).jsonObject.getValue("operations")))
                    if (log.any { it.id == operation.id }) repeated += operation.id else log += operation
                """{"cursor":${log.size},"accepted":1}"""
            }
            request.startsWith("GET /api/sync/pull") -> pull ?: ProtocolJson.encodeToString(PullPage(log.size.toLong(), null, log.drop(since)))
            request.startsWith("GET /api/library/changes") -> {
                val end = minOf(episodes.size, since + pageSize)
                ProtocolJson.encodeToString(LibraryPage(end.toLong(), listOf(podcast), episodes.subList(minOf(since, end), end).toList(), end < episodes.size))
            }
            request == "POST /api/reads/filter" -> {
                val asked = Json.parseToJsonElement(body).jsonObject
                val text = (asked["filter"] as? JsonObject)?.get("text")?.jsonPrimitive?.contentOrNull
                val limit = asked["limit"]?.jsonPrimitive?.intOrNull ?: Int.MAX_VALUE
                val found = (found ?: episodes.filter { text == null || Mentions.fold(text) in Mentions.fold(it.title) }.sortedByDescending { it.published }).take(limit)
                val offset = asked.getValue("offset").jsonPrimitive.int
                val items = found.drop(offset).take(asked.getValue("pageSize").jsonPrimitive.int)
                """{"total":${found.size},"offset":$offset,"continuation":null,"cursors":{"state":${log.size},"library":${episodes.size}},"items":[${items.joinToString(transform = ::summary)}]}"""
            }
            request == "POST /api/reads/episodes" -> {
                val asked = Json.parseToJsonElement(body).jsonObject.getValue("ids").jsonArray.map { it.jsonPrimitive.content }
                "[${episodes.filter { it.id in asked }.joinToString(transform = ::summary)}]"
            }
            else -> error(request)
        }
    }

    private fun summary(it: Episode) = """{"id":"${it.id}","subscriptionId":"pod","title":"${it.title}","podcast":"${podcast.title}","published":${it.published},
        "duration":${it.duration},"artworkUrl":null,"played":false,"starred":false}"""

    fun truth(from: State = State.initial()) = StateRules.replay(from, log).state
    override fun close() { server.stop(0); threads.shutdownNow() }
}

/** The app's Library with Rust's real one behind it. Every file is disposable. */
@Timeout(90)
class PortableLibraryTest {
    @TempDir lateinit var directory: Path
    private val lookup = DeviceAuthorization.lookup
    @AfterEach fun restore() { DeviceAuthorization.lookup = lookup }

    private fun file(name: String) = directory.resolve("$name.sqlite").toString()

    /** As AppModel opens it. */
    private fun <T> phone(name: String, server: HomeServer? = null, keep: Boolean = true, block: LocalDatabase.() -> T): T =
        LocalDatabase(file(name), standalone = server == null).use { db ->
            db.ensureState()
            if (server == null) db.initializeStandalone()
            db.setMeta("deviceId", Installation)
            db.setMeta("registeredAt", "1234")
            PortableLibrary.attach(db, server?.origin, keep)
            db.block()
        }
    private fun LocalDatabase.client(server: HomeServer) = SyncClient(this, HttpTransport(server.origin))
    private fun LocalDatabase.sync(server: HomeServer, progress: (Int) -> Unit = {}) = client(server).sync(initialPage = progress)
    private fun LocalDatabase.episodes() = (query("SELECT count(*) AS n FROM episode").single()["n"] as Long).toInt()
    private fun LocalDatabase.waiting() = (query("SELECT count(*) AS n FROM episode_search_pending").single()["n"] as Long).toInt()
    private fun LocalDatabase.isLent() = owner() == Writer.Rust
    private fun search(text: String?) = View("search", "", ViewFilter(text = text), ViewSort.PublishedDesc, null)
    private fun report(position: Double, seconds: Double, at: Long) =
        Change.ReportPosition("commute", "ep-2", position, at, listOf(ListeningAmount("2026-09-21", "pod", seconds)))
    private fun LocalDatabase.assertSound() {
        // An Episode that still waits is missing from the index, which the last check counts as damage.
        portable?.let { assertTrue(it.index { true }) }
        assertEquals("ok", query("PRAGMA integrity_check").single().values.single())
        assertEquals(emptyList(), query("PRAGMA foreign_key_check"))
        execute("INSERT INTO episode_search(episode_search, rank) VALUES ('integrity-check', 1)")
    }

    /** What an earlier version of the app leaves behind: synced, then edited offline. */
    private fun populate(name: String, server: HomeServer) = LocalDatabase(file(name)).use { db ->
        db.ensureState()
        db.setMeta("deviceId", Installation)
        db.setMeta("registeredAt", "1234")
        db.setMeta("serverProtocolVersion", "12")
        db.record(Change.CreatePlaylist("commute", "Commute", false), Clock)
        db.record(Change.AddEntry("commute", "ep-2", Placement.Last), Clock + 1)
        db.sync(server)
        while (db.pendingSearchUpgrade()?.use { it.prepareIndexes { true } && it.indexNextBatch() } == true) Unit
        db.record(report(100.0, 10.0, Clock + 2), Clock + 2)
        db.record(Change.SetStar("ep-3", true), Clock + 3)
        db.setMeta("formDraft:add-podcast", "half-typed")
        db.execute("INSERT INTO download VALUES ('ep-2', 1, 42, $Clock)")
    }

    @Test fun `a populated Library upgrades without replaying anything and keeps its offline edits`() {
        HomeServer(200).use { server ->
            populate("populated", server)
            val before = LocalDatabase(file("populated")).use { it.loadState() }
            server.requests.clear()
            phone("populated", server) {
                assertTrue(isLent())
                assertEquals(before, loadState())
                assertTrue(hasCompletedLibrarySync())
                assertEquals(200, listPaged(search(null), Clock, 1000).rows.size)
                record(Change.SetStar("ep-4", true), Clock + 4)
                sync(server)
                assertContains(server.requests, "GET /api/sync/pull?since=2")
                assertContains(server.requests, "GET /api/library/changes?since=200")
                assertEquals(1, server.requests.count { "library/changes" in it })
                assertFalse("POST /api/devices" in server.requests)
                assertEquals((0L..4L).toList(), server.log.map { it.sequence })
                assertEquals(server.truth(), loadState())
                assertEquals(emptyList(), outbox())
                assertEquals("half-typed", getMeta("formDraft:add-podcast"))
                assertEquals(1, query("SELECT * FROM download").size)
                assertSound()
            }
        }
    }

    @Test fun `a fresh install imports, lists, searches and edits`() {
        HomeServer(230).use { server ->
            phone("fresh", server) {
                assertTrue(isLent())
                assertFalse(hasCompletedLibrarySync())
                var changes = 0
                onChanged = { changes++ }
                sync(server)
                assertTrue(changes > 0)
                assertTrue(hasCompletedLibrarySync())
                assertEquals(230, episodes())
                assertTrue(checkNotNull(portable).index { true })
                val page = listPaged(search("quasar"), Clock, 5)
                assertEquals(23, page.totalCount)
                assertEquals(listOf("ep-3", "ep-13", "ep-23", "ep-33", "ep-43"), page.rows.map { it["id"] })
                record(Change.CreatePlaylist("commute", "Commute", false), Clock)
                sync(server)
                assertEquals(listOf(0L), server.log.map { it.sequence })
                assertEquals(Installation, server.log.single().deviceId)
                assertSound()
            }
            server.requests.clear()
            phone("fresh", server) {
                sync(server)
                assertContains(server.requests, "GET /api/library/changes?since=230")
                assertEquals(1, server.requests.count { "library/changes" in it })
            }
        }
    }

    @Test fun `an interrupted import goes on from its last page after a restart, with edits made meanwhile`() {
        HomeServer(200).use { server ->
            server.failing["GET /api/library/changes?since=100"] = 503
            phone("interrupted", server) {
                assertEquals(503, assertFailsWith<HttpFailure> { sync(server) }.status)
                assertEquals(100, episodes())
                assertFalse(hasCompletedLibrarySync())
                // The server shows what isn't here yet. Out of its reach, this Device shows what is.
                val all = listPaged(search(null), Clock, 150)
                assertEquals(200, all.totalCount)
                assertEquals((0 until 150).map { "ep-$it" }, all.rows.map { it["id"] })
                assertEquals(listOf(1L, 0L), listOf(all.rows[99]["has_audio"], all.rows[100]["has_audio"]))
                assertEquals("Café Science", all.rows[149]["podcast"])
                server.failing["POST /api/reads"] = 503
                assertEquals(100, listPaged(search(null), Clock, 150).totalCount)
                assertEquals(10, listPaged(search("quasar"), Clock, 150).totalCount)
                record(Change.SetStar("ep-3", true), Clock)
            }
            server.failing.clear()
            server.requests.clear()
            phone("interrupted", server) {
                assertEquals(1, outbox().size)
                sync(server)
                assertEquals(listOf("GET /api/library/changes?since=100", "GET /api/library/changes?since=150"), server.requests.filter { "library/changes" in it })
                assertEquals(200, episodes())
                assertTrue(hasCompletedLibrarySync())
                assertEquals(listOf("ep-3"), loadState().episodeStates.values.filter { it.starred }.map { it.episodeId })
                assertEquals(1, server.log.size)
                checkNotNull(portable).index { true }
                assertEquals(20, listPaged(search("quasar"), Clock, 150).totalCount)
                assertSound()
            }
        }
    }

    @Test fun `an edit stops an index build, and waits for one that goes on past the limit for a lock`() {
        // The last build has to take longer than a lock may, which is five seconds. Machines differ in how much work that is.
        val longest = generateSequence(8_000) { it * 2 }.take(4).map(::longestWaitDuringBuild).firstOrNull { it > 5_000 }
        assertNotNull(longest, "No build went on for longer than a lock may take")
    }

    /** Edits while a sync builds an index over [size] bytes a term, and returns the longest wait in milliseconds. */
    private fun longestWaitDuringBuild(size: Int): Long {
        var longest = 0L
        HomeServer(150).use { server ->
            server.failing["GET /api/library/changes?since=100"] = 503
            phone("building-$size", server) {
                assertFailsWith<HttpFailure> { sync(server) }
                server.failing.clear()
                // The next sync builds what this lists.
                val slow = List(400) { "length(replace(title || hex(zeroblob($size)), '0', '11'))" }.joinToString(" + ")
                execute("INSERT INTO importing_index VALUES ('slow', ?)", listOf("CREATE INDEX slow ON episode ($slow)"))
                fun left() = query("SELECT name FROM importing_index WHERE name NOT IN (SELECT name FROM sqlite_schema)").map { it["name"] }
                assertTrue(left().size > 1, "The import has set no index aside")
                var failure: Throwable? = null
                val syncing = thread { failure = runCatching { sync(server) }.exceptionOrNull() }
                while (syncing.isAlive && episodes() < 150 || syncing.isAlive && left() != listOf<Any?>("slow")) Thread.sleep(5)
                Thread.sleep(100)
                val waits = mutableListOf<Long>()
                while (syncing.isAlive) {
                    val started = System.nanoTime()
                    record(Change.SetStar("ep-${waits.size % 150}", true), Clock + waits.size)
                    waits += (System.nanoTime() - started) / 1_000_000
                    Thread.sleep(20)
                }
                println("Kotlin edits during an index build waited $waits ms")
                assertNull(failure)
                assertTrue(waits.take(10).all { it < 1_000 }, "$waits")
                longest = waits.maxOrNull() ?: 0
                assertTrue(hasCompletedLibrarySync())
                assertEquals(minOf(waits.size, 150), loadState().episodeStates.values.count { it.starred })
            }
        }
        return longest
    }

    @Test fun `a first import can be stopped at once, and goes on from there`() {
        HomeServer(200).use { server ->
            phone("stopped", server) {
                val waiting = CountDownLatch(1)
                val answer = CountDownLatch(1)
                server.before = { if (it.endsWith("changes?since=100")) { waiting.countDown(); answer.await(30, TimeUnit.SECONDS) } }
                val pages = CopyOnWriteArrayList<Int>()
                var failure: Throwable? = null
                val syncing = thread { failure = runCatching { sync(server) { pages += it } }.exceptionOrNull() }
                assertTrue(waiting.await(30, TimeUnit.SECONDS))
                val started = System.nanoTime()
                checkNotNull(portable).stop()
                syncing.join()
                assertTrue(System.nanoTime() - started < 20_000_000_000, "It waited for the server")
                assertIs<CancellationException>(failure)
                answer.countDown()
                assertEquals(listOf(50, 100), pages.toList())
                assertEquals(100, episodes())
                // Import leaves indexing for later. Searches here must not miss what waits.
                assertEquals(100, waiting())
                assertEquals(10, evaluate(search("quasar"), Clock).size)
                server.before = null
                server.requests.clear()
                sync(server)
                assertFalse("GET /api/library/changes?since=0" in server.requests)
                assertEquals(20, evaluate(search("quasar"), Clock).size)
                assertTrue(checkNotNull(portable).index { true })
                assertEquals(20, evaluate(search("quasar"), Clock).size)
                assertSound()
            }
        }
    }

    @Test fun `edits made while a sync waits for the server are kept, and sent once`() {
        HomeServer(20).use { server ->
            populate("in-flight", server)
            phone("in-flight", server) {
                val waiting = CountDownLatch(1)
                val answer = CountDownLatch(1)
                server.before = { if (it.startsWith("GET /api/sync/pull")) { waiting.countDown(); answer.await(30, TimeUnit.SECONDS) } }
                val syncing = thread { sync(server) }
                assertTrue(waiting.await(30, TimeUnit.SECONDS))
                // Doesn't wait for the server, and isn't merged into the report already sent.
                record(report(130.0, 5.0, Clock + 10), Clock + 10)
                assertEquals(130.0, loadState().playlists.single { it.id == "commute" }.entries.single().position)
                answer.countDown()
                syncing.join()
                server.before = null
                assertEquals(130.0, loadState().playlists.single { it.id == "commute" }.entries.single().position)
                record(report(140.0, 5.0, Clock + 11), Clock + 11)
                sync(server)
                assertEquals(emptyList(), outbox())
                assertEquals(server.truth(), loadState())
                assertEquals(20.0, loadState().listeningLog!!.getValue("2026-09-21").getValue("pod"))
                assertEquals(server.log.size, server.log.map { it.sequence }.toSet().size)
            }
        }
    }

    @Test fun `a report whose answer was lost isn't merged into a later one, also after a restart`() {
        HomeServer(20).use { server ->
            populate("lost", server)
            server.failing["GET /api/sync/pull"] = 500
            phone("lost", server) {
                record(report(110.0, 10.0, Clock + 10), Clock + 10)
                assertFailsWith<HttpFailure> { sync(server) }
            }
            server.failing.clear()
            phone("lost", server) {
                record(report(120.0, 10.0, Clock + 11), Clock + 11)
                sync(server)
                assertTrue(server.repeated.isNotEmpty())
                assertEquals(30.0, loadState().listeningLog!!.getValue("2026-09-21").getValue("pod"))
                assertEquals(server.truth(), loadState())
            }
        }
    }

    @Test fun `edits still commit together or not at all, and a restored Playlist gets a free name`() {
        HomeServer(20).use { server ->
            populate("atomic", server)
            phone("atomic", server) {
                val before = loadState() to outbox()
                assertFailsWith<IllegalStateException> { transaction {
                    record(Change.CreatePlaylist("half", "Half", false), Clock + 20)
                    setMeta("formDraft:add-podcast", "lost")
                    error("The app was killed here")
                } }
                assertEquals(before, loadState() to outbox())
                assertEquals("half-typed", getMeta("formDraft:add-podcast"))
                reversibleEdit(listOf(Change.DeletePlaylist("commute"), Change.CreatePlaylist("other", "Commute", false)), Clock + 21)
                val restored = record(Change.RestorePlaylist("commute"), Clock + 22)
                assertEquals(setOf("Commute", "Commute 2"), loadState().playlists.filter { it.id != DefaultPlaylistId }.map { it.name }.toSet())
                sync(server)
                assertContains(server.log.map { it.id }, restored.id)
                assertEquals(server.truth(), loadState())
                assertEquals(server.log.indices.map { it.toLong() }, server.log.map { it.sequence })
            }
        }
    }

    @Test fun `only the connection that joined this loan may edit`() {
        HomeServer(20).use { server ->
            populate("joined", server)
            phone("joined", server) {
                LocalDatabase(path).use { other -> assertFailsWith<PortableHandoffRefused> { other.record(Change.SetStar("ep-5", true), Clock) } }
                assertFailsWith<PortableHandoffRefused> { commitPull(PullPage(99, null, emptyList()), emptyList()) }
                assertFailsWith<PortableHandoffRefused> { upsertLibrary(emptyList(), emptyList(), cursor = 99) }
                record(Change.SetStar("ep-5", true), Clock)
                val sequence = getMeta("nextSequence")
                returnFromPortableLibrary()
                assertEquals(sequence, getMeta("sequence"))
                assertEquals(sequence, record(Change.SetStar("ep-6", true), Clock).sequence.toString())
                assertTrue(prepareForPortableLibrary())
                // A later loan. This connection joined the one before.
                assertFailsWith<PortableHandoffRefused> { record(Change.SetStar("ep-7", true), Clock) }
            }
        }
    }

    @Test fun `switched off, a lent Library goes back to Kotlin once it is indexed`() {
        HomeServer(200).use { server ->
            phone("off", server, keep = false) { assertFalse(isLent()); assertNull(portable) }
            phone("off", server) {
                sync(server)
                assertTrue(checkNotNull(portable).index { true })
                // As an import leaves what it puts off.
                transaction {
                    execute("INSERT INTO sync_meta VALUES ('deferSearch', '1')")
                    execute("INSERT INTO episode (id, subscription_id, guid, title, title_folded, description, description_folded, published, audio_url) VALUES ('late', 'pod', 'late', 'Late Nebula', 'late nebula', '', '', 5, 'https://example.test/late.mp3')")
                    execute("DELETE FROM sync_meta WHERE key = 'deferSearch'")
                }
                assertEquals(1, waiting())
                // Kotlin's own searches must not trust an index that is behind.
                assertEquals(listOf("late"), evaluate(search("nebula"), Clock).map { it["id"] })
                record(Change.SetStar("ep-1", true), Clock)
            }
            phone("off", server, keep = false) {
                assertTrue(isLent(), "It still has Episodes to index")
                record(Change.SetStar("ep-2", true), Clock)
                sync(server)
                assertFalse(checkNotNull(portable).index { false })
                assertTrue(isLent())
                assertTrue(checkNotNull(portable).index { true })
                assertFalse(isLent())
                assertNull(portable)
                assertEquals(2, record(Change.SetStar("ep-3", true), Clock).sequence)
                server.requests.clear()
                sync(server)
                assertContains(server.requests, "GET /api/library/changes?since=200")
                assertEquals(server.truth(), loadState())
                assertEquals(listOf("late"), listPaged(search("nebula"), Clock, 10).rows.map { it["id"] })
                assertSound()
            }
        }
    }

    @Test fun `a Library Rust can't open stays with Kotlin`() {
        HomeServer(20).use { server ->
            populate("unopened", server)
            LocalDatabase(file("unopened")).use { it.execute("CREATE TABLE feed_poll (unexpected TEXT)") }
            LocalDatabase(file("unopened")).use { db ->
                assertFails { PortableLibrary.attach(db, server.origin, keep = true) }
                assertNull(db.portable)
                assertFalse(db.isLent())
                db.record(Change.SetStar("ep-5", true), Clock)
                db.sync(server)
                assertEquals(server.truth(), db.loadState())
            }
        }
    }

    @Test fun `an older Library waits until Kotlin has indexed it`() {
        HomeServer(1200, pageSize = 400).use { server ->
            LocalDatabase(file("older")).use { it.ensureState(); it.sync(server) }
            LocalDatabase(file("older")).use { db ->
                assertNull(PortableLibrary.attach(db, server.origin, keep = true))
                db.record(Change.SetStar("ep-5", true), Clock)
                db.sync(server)
                db.pendingSearchUpgrade()!!.use { upgrade -> upgrade.prepareIndexes { true }; while (upgrade.indexNextBatch()) Unit }
                assertNotNull(PortableLibrary.attach(db, server.origin, keep = true))
                db.sync(server)
                assertEquals(120, db.listPaged(search("quasar"), Clock, 10).totalCount)
            }
        }
    }

    @Test fun `pairing again is used at once`() {
        HomeServer(5).use { server ->
            var token: String? = "first"
            DeviceAuthorization.lookup = { if (it == server.origin) token else null }
            phone("paired", server) {
                sync(server)
                token = "second"
                server.tokens.clear()
                sync(server)
                assertEquals(setOf<String?>("Bearer second"), server.tokens.toSet())
            }
        }
    }

    @Test fun `each failure is the one Kotlin's own sync reports`() {
        val server = HomeServer(5)
        phone("failures", server) {
            sync(server)
            for (status in listOf(401, 403, 500)) {
                server.failing["GET /api/sync/pull"] = status
                assertEquals(status, assertFailsWith<HttpFailure> { sync(server) }.status)
            }
            server.failing.clear()
            server.pull = "not JSON"
            assertFailsWith<SyncResponseFailure> { sync(server) }
            server.pull = """{"cursor":3,"snapshot":null,"operations":[{"id":"future","deviceId":"other","sequence":1,"recordedAt":1,"change":{"_tag":"FutureOperation"}}]}"""
            val client = client(server)
            assertVersions("UpdateRequired", SyncProtocol.Version + 1, null, assertFailsWith<SyncCompatibilityFailure> { client.sync() })
            server.requests.clear()
            assertFailsWith<SyncCompatibilityFailure> { client.sync() }
            assertEquals(emptyList(), server.requests.toList(), "It asks again only after retry()")
            server.pull = null
            client.retry()
            client.sync()
            setMeta("serverProtocolVersion", "12")
            record(Change.SetAudioSettings(null, AudioChoices(TrimSilence.Balanced, true, monoAudio = false)), Clock)
            server.protocol = 1
            assertVersions("UnsupportedOperation", 12, 1, assertFailsWith<SyncCompatibilityFailure> { sync(server) })
            assertEquals(1, outbox().size)
            server.close()
            val offline = assertFailsWith<java.io.IOException> { sync(server) }
            assertFalse(offline is HttpFailure || offline is javax.net.ssl.SSLException)
        }
        // No fake server has a certificate, so this only pins the words.
        assertIs<javax.net.ssl.SSLException>(syncFailure(CoreReadFailure.Offline("Network error: io: invalid peer certificate: UnknownIssuer")))
        // The server went away in the middle of an answer. Its certificate was fine.
        assertFalse(syncFailure(CoreReadFailure.Offline("Network error: io: peer closed connection without sending TLS close_notify: " +
            "https://docs.rs/rustls/latest/rustls/manual/_03_howto/index.html#unexpected-eof")) is javax.net.ssl.SSLException)
    }

    private fun assertVersions(tag: String, minimum: Int?, server: Int?, failure: Exception) {
        assertIs<SyncCompatibilityFailure>(failure)
        assertEquals(Triple(tag, minimum, server), Triple(failure._tag, failure.minimumProtocolVersion, failure.serverProtocolVersion))
    }

    @Test fun `the side that is too old comes from the kind of failure and not from its text`() {
        // Each text names the other side.
        assertVersions("UnsupportedOperation", 12, 7, syncFailure(CoreReadFailure.ServerTooOld(12, 7, "Update PodList to keep syncing")))
        assertVersions("UnsupportedOperation", null, null, syncFailure(CoreReadFailure.ServerTooOld(null, null, "")))
        assertVersions("UpdateRequired", 13, null, syncFailure(CoreReadFailure.UpdateRequired(13, "Update the PodList server to keep syncing")))
        assertVersions("UpdateRequired", null, null, syncFailure(CoreReadFailure.UpdateRequired(null, "")))
        assertVersions("UnsupportedOperation", 12, 7, libraryFailure(CoreFfiException.ServerTooOld(12, 7, "")))
        assertVersions("UpdateRequired", null, null, libraryFailure(CoreFfiException.UpdateRequired(null, "")))
        // Shown as it is, without the "detail=" of the binding's own message.
        assertEquals("disk trouble", assertIs<PortableLibraryFailure>(libraryFailure(CoreFfiException.Message("disk trouble"))).message)
    }

    @Test fun `Rust lists Views in the order and with the columns of Kotlin's own query`() {
        HomeServer(300).use { server ->
            populate("parity", server)
            phone("parity", server) {
                recordAll((0 until 40).flatMap { listOf(Change.MarkPlayed("ep-${it * 7}", PlayedSource.User), Change.SetStar("ep-${it * 5}", true)) }, Clock)
                val filters = listOf(ViewFilter(), ViewFilter(text = "quasar"), ViewFilter(text = "QUASAR unicode"), ViewFilter(text = "number12"),
                    ViewFilter(text = "ca"), ViewFilter(text = "cafe"), ViewFilter(text = "100%"), ViewFilter(played = PlayedFilter.Unplayed, starred = true), ViewFilter(played = PlayedFilter.InProgress),
                    ViewFilter(minDuration = 600.0, maxDuration = 1800.0), ViewFilter(notInAnyPlaylist = true),
                    ViewFilter(podcasts = PodcastFilter(PodcastMode.entries[0], listOf("pod"))), ViewFilter(podcasts = PodcastFilter(PodcastMode.entries[1], listOf("pod"))))
                for (filter in filters) for (sort in ViewSort.entries) for (viewLimit in listOf(null, 70L)) for (limit in listOf(3, 64, 200)) {
                    val view = View("v", "View", filter, sort, viewLimit)
                    assertNotNull(readPage(view, Clock, limit), "$view")
                    assertEquals(evaluatePaged(view, Clock, limit), listPaged(view, Clock, limit), "$view $limit")
                }
            }
        }
    }

    /** What Kotlin's own queries answer for the same Library. */
    private fun <T> LocalDatabase.withoutRust(read: LocalDatabase.() -> T): T {
        val lent = portable
        portable = null
        try { return read() } finally { portable = lent }
    }

    @Test fun `every other list has Kotlin's rows in Kotlin's order`() {
        HomeServer(300).use { server ->
            populate("lists", server)
            phone("lists", server) {
                val failures = CopyOnWriteArrayList<Exception>()
                onListFailure = { failures += it }
                upsertLibrary(listOf(server.podcast.copy(id = "left", feedUrl = "https://example.test/left", title = "Left", unsubscribedAt = 5)),
                    (0 until 5).map { server.episode(it).copy(id = "left-$it", subscriptionId = "left", published = 2_000_000L + it) })
                recordAll((0 until 90).map { Change.AddEntry("commute", "ep-${it * 3}", Placement.Next) } + Change.SetStar("left-1", true) + Change.MarkPlayed("ep-1", PlayedSource.User), Clock)
                val views = listOf(View("all", "All", ViewFilter(), ViewSort.PublishedDesc, null), View("few", "Few", ViewFilter(played = PlayedFilter.Unplayed), ViewSort.DurationAsc, 7),
                    View("none", "None", ViewFilter(text = "no such words"), ViewSort.PublishedDesc, null))
                recordAll(views.map { Change.SaveView(it) }, Clock)
                val car = DatabaseCarSource(this) { Clock }
                fun everything() = buildList<Any?> {
                    for (view in views) {
                        add(countEpisodes(view, Clock))
                        add(listAll(view.copy(limit = 8), Clock))
                        for ((offset, limit) in listOf(0 to 50, 40 to 10, 5 to 2, 50 to 0)) add(car.viewEpisodes(view.id, offset, limit))
                    }
                    for ((offset, limit) in listOf(0 to 50, 40 to 10, 50 to 0)) add(car.playlistEpisodes("commute", offset, limit))
                    add(car.playlistEpisodes(DefaultPlaylistId, 0, 50))
                    add(listOf(car.playlistEpisodes("gone", 0, 50), car.viewEpisodes("gone", 0, 50)))
                    add(listOf(car.search("quasar"), car.search("ep"), car.search("no such words")))
                    // One is subscribed. The other shows what Unsubscribe retained, starred or not.
                    add(listOf(listPodcast("pod"), listPodcast("left"), listPodcast("gone")))
                    add(listOf(searchPaged("quasar", Clock, 5), searchPaged(null, Clock, 200), searchPaged("  ", Clock, 3).totalCount))
                }
                val rust = everything()
                assertEquals(emptyList(), failures.toList())
                assertEquals(withoutRust { everything() }, rust)
                assertEquals((4 downTo 0).map { "left-$it" }, listPodcast("left").map { it["id"] })
                // Listed by Rust itself, and still hidden everywhere else.
                val retained = checkNotNull(portable).list(CoreEpisodeList.RetainedPodcast("left"), Int.MAX_VALUE, ListRead(), local = true)
                assertEquals(podcastEpisodes("left").map { it["id"] }, retained.ids)
                assertEquals(listOf("left-1"), listPaged(View("l", "", ViewFilter(podcasts = PodcastFilter(PodcastMode.Include, listOf("left"))), ViewSort.PublishedDesc, null), Clock, 9).rows.map { it["id"] })
                assertEquals(301, searchPaged(null, Clock, 1).totalCount)
                assertEquals((0 until 8).map { "ep-$it" }, latestSubscribed(8, Clock)!!.map { it["id"] })
                assertNull(withoutRust { latestSubscribed(8, Clock) })
                assertEquals(emptyMap(), pendingEpisodes(listOf("ep-1", "ep-1", "gone"), ListRead()).described)
                assertFalse(server.requests.any { "/api/reads" in it }, "Everything is here already")
                // Another list may be waiting for this connection.
                assertFailsWith<IllegalStateException> { transaction { countEpisodes(views[0], Clock) } }

                // An Entry that isn't here yet shows as pending in the car, in its place.
                recordAll(listOf(Change.AddEntry("commute", "later", Placement.Last), Change.MoveEntry("commute", "later", null)), Clock)
                val pending = { listOf(0 to 3, 0 to 1, 1 to 2, 40 to 10).map { (offset, limit) -> car.playlistEpisodes("commute", offset, limit) } }
                assertEquals(CarEpisode("later", null, null, null), pending()[0]!!.first())
                assertEquals(withoutRust { pending() }, pending())
                assertEquals(pending()[0]!!.map { it.id }, readEntries("commute", 3)!!.ids)
                assertFalse(server.requests.any { "/api/reads" in it }, "The car never asks")
                assertEquals(emptyList(), failures.toList())
            }
        }
    }

    @Test fun `Podcasts, Playlists and counts reach past the first import, and the car doesn't`() {
        HomeServer(400).use { server ->
            server.failing["GET /api/library/changes?since=50"] = 503
            phone("reach", server) {
                assertFails { sync(server) }
                val all = View("all", "All", ViewFilter(), ViewSort.PublishedDesc, null)
                record(Change.SaveView(all), Clock)
                assertEquals(400, countEpisodes(all, Clock))
                assertEquals(8, listAll(all.copy(limit = 8), Clock).size)
                val podcast = listPodcast("pod")
                assertEquals((0 until 400).map { "ep-$it" }, podcast.map { it["id"] })
                assertEquals(400, podcast.map { it["guid"] }.toSet().size)
                assertEquals(listOf<Any?>("guid-49", "Notes on number49", 0L), listOf(podcast[49]["guid"], podcast[49]["description"], podcast[50]["has_audio"]))
                assertEquals(listOf(false, true), listOf(podcast[49].isWaitingForImport, podcast[50].isWaitingForImport))
                // The feed describes those too, so they aren't listed twice.
                val feed = listOf(mapOf("guid" to "guid-0"), mapOf("guid" to "guid-60"))
                assertEquals(51, mergePodcastEpisodeRows(podcast, feed).size)

                server.requests.clear()
                val car = DatabaseCarSource(this) { Clock }
                recordAll(listOf("ep-2", "ep-300", "nowhere").map { Change.AddEntry(DefaultPlaylistId, it, Placement.Last) } + Change.SetStar("ep-300", true), Clock)
                assertEquals(50, car.viewEpisodes("all", 0, 50)!!.size)
                assertEquals(listOf("Episode 2", null, null), car.playlistEpisodes(DefaultPlaylistId, 0, 50)!!.map { it.title })
                assertEquals(listOf("ep-2", "ep-300", "nowhere"), readEntries(DefaultPlaylistId, 50)!!.ids)
                assertEquals(listOf("ep-3"), car.search("quasar unicode 3").map { it.id }.filter { it == "ep-3" })

                val ids = listOf("ep-2", "ep-300", "nowhere")
                assertEquals(emptyList(), pendingRows(ids, pendingEpisodes(ids, null)))
                assertFalse(server.requests.any { "/api/reads" in it }, "No one asked for it")
                var asked = 0
                val row = pendingRows(ids, pendingEpisodes(ids, ListRead()) { asked++ }).single { it["id"] != "ep-2" }
                assertEquals(listOf("ep-300", "Episode 300", 0L, 1L, null), listOf("id", "title", "has_audio", "starred", "played_at").map { row[it] })
                // An edit made since the server answered, and an Episode nobody knows, don't ask it again.
                record(Change.MarkPlayed("ep-300", PlayedSource.User), Clock + 5)
                assertEquals(Clock + 5, pendingRows(ids, pendingEpisodes(ids, ListRead()) { asked++ }).single { it["id"] == "ep-300" }["played_at"])
                assertEquals(1, asked)
                assertEquals(listOf("POST /api/reads/episodes"), server.requests.filter { "/api/reads" in it })

                // A list the server refuses is read here, and doesn't stop the next one from asking.
                server.failing["POST /api/reads/filter"] = 400
                assertEquals(50, countEpisodes(all, Clock))
                server.failing.remove("POST /api/reads/filter")
                assertEquals(400, countEpisodes(all, Clock))
                server.failing["POST /api/reads"] = 503
                assertEquals(50, listPodcast("pod").size)
                server.requests.clear()
                assertEquals(50, countEpisodes(all, Clock))
                assertEquals("ep-300", pendingRows(listOf("ep-300", "ep-301"), pendingEpisodes(listOf("ep-300", "ep-301"), ListRead())).single()["id"])
                assertEquals(emptyList(), server.requests.filter { "/api/reads" in it }, "It was out of reach a moment ago")
            }
        }
    }

    @Test fun `after Unsubscribe a Podcast page lists what is here, without the server`() {
        HomeServer(400).use { server ->
            server.failing["GET /api/library/changes?since=50"] = 503
            phone("left", server) {
                assertFails { sync(server) }
                val failures = CopyOnWriteArrayList<Exception>()
                onListFailure = { failures += it }
                upsertLibrary(listOf(server.podcast.copy(unsubscribedAt = 5)), emptyList())
                server.requests.clear()
                // The first import isn't finished, so a View would ask the server.
                assertTrue(browsesDuringImport())
                assertEquals((0 until 50).map { "ep-$it" }, listPodcast("pod").map { it["id"] })
                assertEquals(withoutRust { listPodcast("pod") }, listPodcast("pod"))
                assertEquals(emptyList(), server.requests.filter { "/api/reads" in it })
                assertEquals(emptyList(), failures.toList())
            }
        }
    }

    @Test fun `without a server the car's Playlist still shows an Entry that isn't here`() = phone("carAlone") {
        assertTrue(isLent())
        upsertLibrary(listOf(HomeServer(1).use { it.podcast }), HomeServer(1).use { it.episodes.toList() })
        recordAll(listOf("nowhere", "ep-0").map { Change.AddEntry(DefaultPlaylistId, it, Placement.Last) }, Clock)
        // Rust leaves it out here, so this is Kotlin's query.
        assertNull(readEntries(DefaultPlaylistId, 50))
        val car = DatabaseCarSource(this) { Clock }
        assertEquals(listOf("nowhere" to null, "ep-0" to "Episode 0"), car.playlistEpisodes(DefaultPlaylistId, 0, 50)!!.map { it.id to it.title })
    }

    private val filler = (1..11).map { "filler$it" }

    @Test fun `a long search shows its first matches before the whole order is known`() {
        val count = 20_500
        // The last word is only in Episodes older than those a preview looks at, behind notes that take time to read.
        HomeServer(count, pageSize = 5_000) { i -> "x".repeat(500) + filler.joinToString(" ") + if (i >= 20_000) " zebra" else "" }.use { server ->
            phone("long", server) {
                sync(server)
                // The import indexed most of them. This is about a Library that has no index yet.
                execute("INSERT INTO episode_search(episode_search) VALUES ('delete-all')")
                execute("INSERT OR IGNORE INTO episode_search_pending SELECT rowid FROM episode")
                assertEquals(count, waiting())
                val failures = CopyOnWriteArrayList<Exception>()
                onListFailure = { failures += it }

                val seen = mutableListOf<LocalDatabase.PagedRows>()
                val done = searchPaged("filler3", Clock, 200) { seen += it }
                val first = seen.single()
                assertTrue(first.partial && !done.partial)
                assertEquals(192, first.rows.size)
                assertEquals(done.rows.take(192), first.rows)
                assertEquals(listOf(200, count), listOf(done.rows.size, done.totalCount))
                seen.clear()
                // A View doesn't wait for its order, so it is complete at once.
                val view = listPaged(View("v", "", ViewFilter(minDuration = 0.0), ViewSort.PublishedAsc, null), Clock, 200) { seen += it }
                assertEquals(listOf(200, count, false), listOf(view.rows.size, view.totalCount, view.partial))
                assertTrue(seen.isEmpty())
                // By length it does until that has an index. Its first rows come with its count.
                assertEquals(200, listPaged(View("v", "", ViewFilter(minDuration = 0.0), ViewSort.DurationAsc, null), Clock, 200) { seen += it }.rows.size)
                assertEquals(listOf(64, count, true), seen.single().let { listOf(it.rows.size, it.totalCount, it.partial) })

                // Nothing recent matches, so the server helps while this Device reads every note.
                val slow = (filler + "zebra").joinToString(" ")
                server.requests.clear()
                assertEquals(500, searchPaged(slow, Clock, 200).totalCount)
                assertFalse(server.requests.any { "/api/reads" in it }, "No one would see it")
                server.found = server.episodes.subList(20_000, count).toList()
                var helped = 0
                repeat(10) {
                    if (helped > 0) return@repeat
                    seen.clear()
                    val all = searchPaged(slow, Clock, 200) { seen += it }
                    assertEquals(listOf(500, 200), listOf(all.totalCount, all.rows.size))
                    seen.singleOrNull()?.let { helped++; assertTrue(it.partial); assertEquals(all.rows.take(it.rows.size), it.rows) }
                }
                assertEquals(1, helped)

                // Its answer is only a shortcut. Without it the search ends as soon as it would have.
                val answer = CountDownLatch(1)
                server.before = { if (it.startsWith("POST /api/reads")) answer.await(30, TimeUnit.SECONDS) }
                checkNotNull(portable).serverListMillis = 60_000
                val started = System.nanoTime()
                assertEquals(500, searchPaged(slow, Clock, 200) { fail("The server hasn't answered") }.totalCount)
                assertTrue(System.nanoTime() - started < 20_000_000_000, "It waited for the server")
                answer.countDown()

                // Someone who leaves with the first rows on screen doesn't wait for the rest.
                val read = ListRead()
                assertFailsWith<CancellationException> { searchPaged("filler3", Clock, 200, read) { read.cancel() } }
                assertEquals(count, searchPaged("filler3", Clock, 1).totalCount)
                assertEquals(emptyList(), failures.toList())
            }
        }
    }

    @Test fun `a list that is no longer needed stops waiting for the server`() {
        HomeServer(100).use { server ->
            server.failing["GET /api/library/changes?since=50"] = 503
            phone("cancelled", server) {
                assertFails { sync(server) }
                checkNotNull(portable).serverListMillis = 60_000
                val waiting = CountDownLatch(1)
                val answer = CountDownLatch(1)
                server.before = { if (it.startsWith("POST /api/reads")) { waiting.countDown(); answer.await(30, TimeUnit.SECONDS) } }
                val read = ListRead()
                var failure: Throwable? = null
                val reader = thread { failure = runCatching { listPaged(search(null), Clock, 100, read) }.exceptionOrNull() }
                assertTrue(waiting.await(30, TimeUnit.SECONDS))
                val started = System.nanoTime()
                read.cancel()
                reader.join()
                assertTrue(System.nanoTime() - started < 20_000_000_000, "It waited for the server")
                assertIs<CancellationException>(failure)
                checkNotNull(portable).serverListMillis = 200
                // The next one gives up on a server this slow, and shows what is here.
                assertEquals(50, listPaged(search(null), Clock, 100).totalCount)
                answer.countDown()
            }
        }
    }

    @Test fun `a list outlives Rust's side of the Library`() {
        HomeServer(100).use { server ->
            server.failing["GET /api/library/changes?since=50"] = 503
            var token = "first"
            DeviceAuthorization.lookup = { token }
            phone("outlived", server) {
                assertFails { sync(server) }
                checkNotNull(portable).serverListMillis = 60_000
                for (interrupt in listOf<(PortableLibrary) -> Unit>({ token = "second"; assertFails { sync(server) } }, { it.close() })) {
                    val waiting = CountDownLatch(1)
                    val answer = CountDownLatch(1)
                    server.before = { if (it.startsWith("POST /api/reads")) { waiting.countDown(); answer.await(30, TimeUnit.SECONDS) } }
                    var rows: Result<LocalDatabase.PagedRows>? = null
                    val reader = thread { rows = runCatching { listPaged(search(null), Clock, 100) } }
                    assertTrue(waiting.await(30, TimeUnit.SECONDS))
                    interrupt(checkNotNull(portable))
                    answer.countDown()
                    reader.join()
                    assertTrue(rows!!.getOrThrow().rows.size >= 50)
                }
                // Closed for good, so Kotlin answers.
                assertEquals(50, listPaged(search(null), Clock, 100).totalCount)
            }
        }
    }

    @Test fun `an edit doesn't wait for the index`() {
        HomeServer(1_500, pageSize = 1_500).use { server ->
            phone("contention", server) {
                sync(server)
                // Index it all again, as after an import that put it off.
                transaction {
                    execute("INSERT INTO sync_meta VALUES ('deferSearch', '1')")
                    // Long show notes, so that each write takes a while.
                    for (i in 0 until 1_500) execute("UPDATE episode SET description_folded = ? WHERE id = 'ep-$i'",
                        listOf((0 until 1_200).joinToString(" ") { "word${(it * 7919 + i * 104729) % 100_003}" }))
                    execute("INSERT OR IGNORE INTO episode_search_pending SELECT rowid FROM episode")
                    execute("INSERT INTO episode_search(episode_search) VALUES ('delete-all')")
                    execute("DELETE FROM sync_meta WHERE key = 'deferSearch'")
                }
                val indexing = thread { checkNotNull(portable).index { true } }
                val waits = mutableListOf<Long>()
                var i = 0
                while (indexing.isAlive) {
                    val started = System.nanoTime()
                    record(Change.SetStar("ep-${i % 100}", i % 2 == 0), Clock + i++)
                    waits += (System.nanoTime() - started) / 1_000_000
                    Thread.sleep(5)
                }
                indexing.join()
                assertTrue(waits.size > 5, "Indexed before anything was edited: $waits")
                // SQLite gives up after 5 seconds, and the edit would be lost.
                assertTrue(waits.max() < 2_500, "$waits")
                assertEquals(0, waiting())
                assertSound()
            }
        }
    }

    @Test fun `a standalone Library polls feeds and keeps its whole history while lent`() {
        val feed = """<rss version="2.0"><channel><title>Orbit</title><item><guid>one</guid><title>Pulsar One</title><pubDate>Mon, 21 Sep 2026 10:00:00 GMT</pubDate><enclosure url="https://example.test/one.mp3" type="audio/mpeg"/></item></channel></rss>"""
        var clock = Clock
        var status = 200
        val publisher = PublisherTransport { _, _ -> PublisherResponse(status, if (status == 200) feed else "", etag = "v1") }
        phone("alone") {
            assertTrue(isLent())
            val library = DeviceLibrary(this, publisher, { clock })
            val sub = library.subscribe("https://example.test/orbit")
            assertEquals(listOf("Pulsar One"), listPaged(search("pulsar"), Clock, 10).rows.map { it["title"] })
            clock += 2 * DeviceLibrary.PollMillis
            status = 503
            assertEquals(1, library.refreshAllFeeds().failed)
            assertEquals(1L, subscriptionRows().single()["refresh_failures"])
            val episode = query("SELECT id FROM episode").single()["id"] as String
            record(Change.SetStar(episode, true), clock)
            record(Change.MarkSubscriptionPlayed(sub.id), clock)
            record(Change.CreatePlaylist("commute", "Commute", false), clock)
        }
        phone("alone", keep = false) {
            assertFalse(isLent())
            assertEquals(listOf(0L, 1L, 1L, 2L), query("SELECT operation FROM local_operation ORDER BY seq").map { Operation.decode(it["operation"] as String).sequence })
            assertEquals("v1", query("SELECT * FROM feed_state").single()["etag"])
            assertEquals(1L, query("SELECT * FROM feed_state").single()["failures"])
            assertEquals(3, record(Change.SetTrashDays(9), clock).sequence)
            assertSound()
        }
    }

    @Test fun `a standalone Library is brought over between two lent ones`() {
        HomeServer(12).use { server ->
            phone("source") {
                val library = this
                upsertLibrary(listOf(server.podcast.copy(id = "mine")), server.episodes.map { it.copy(id = "my-${it.id}", subscriptionId = "mine") })
                record(Change.CreatePlaylist("commute", "Commute", false), Clock)
                record(Change.AddEntry("commute", "my-ep-2", Placement.Last), Clock + 1)
                record(Change.MarkSubscriptionPlayed("mine"), Clock + 2)
                phone("target", server) {
                    sync(server)
                    record(Change.SetStar("ep-1", true), Clock)
                    val http = HttpTransport(server.origin)
                    val transport = SyncTransport { method, path, body ->
                        if (path == "/api/subscriptions") ProtocolJson.encodeToString(server.podcast) else http.request(method, path, body)
                    }
                    val files = AudioFiles(directory.resolve("audio").toFile())
                    server.failing["GET /api/sync/pull"] = 503
                    val transfer = BringOver(library, this, transport, files, files)
                    transfer.begin()
                    assertFailsWith<HttpFailure> { transfer.resume() }
                }
                server.failing.clear()
                // The app is opened again with the bring-over unfinished.
                phone("target", server) {
                    val http = HttpTransport(server.origin)
                    val files = AudioFiles(directory.resolve("audio").toFile())
                    assertTrue(isLent())
                    val transfer = BringOver(library, this, { method, path, body ->
                        if (path == "/api/subscriptions") ProtocolJson.encodeToString(server.podcast) else http.request(method, path, body)
                    }, files, files)
                    assertTrue(transfer.resume().complete)
                    assertEquals(emptyList(), outbox())
                    assertEquals(server.truth(), loadState())
                    assertEquals(12, loadState().episodeStates.values.count { it.played != null })
                    assertEquals(listOf("ep-2"), loadState().playlists.single { it.id == "commute" }.entries.map { it.episodeId })
                    assertSound()
                }
            }
        }
    }
}
