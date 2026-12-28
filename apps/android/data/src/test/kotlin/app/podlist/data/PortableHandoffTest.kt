package app.podlist.data

import app.podlist.data.SearchUpgradeBenchmark.createPreviousLibrary
import app.podlist.data.SearchUpgradeBenchmark.find
import app.podlist.domain.*
import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.nio.file.Path
import java.security.MessageDigest
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.*
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.*
import org.junit.jupiter.api.io.TempDir
import uniffi.podlist_core_ffi.CoreEdit
import uniffi.podlist_core_ffi.CoreFfiException
import uniffi.podlist_core_ffi.CoreLibrary
import uniffi.podlist_core_ffi.CoreSecretsStore

private object NoSecrets : CoreSecretsStore {
    override fun read(account: String): String? = null
    override fun write(account: String, secret: String) = error("No credential is expected")
    override fun delete(account: String) = Unit
}

/** Opens Libraries written by Kotlin with the real Rust library. Every file is disposable. */
class PortableHandoffTest {
    @TempDir lateinit var directory: Path

    private val device = "android-installation"
    private val now = 1_790_000_000_000L

    private fun rust(path: Path) = CoreLibrary.open(path.toString(), NoSecrets)
    private fun <T> kotlin(path: Path, block: LocalDatabase.() -> T) = LocalDatabase(path.toString()).use(block)
    private fun CoreLibrary.state() = State.decode(loadStateJson())
    private fun CoreLibrary.search(text: String) = queryViewIds(
        """{"filter":${ProtocolJson.encodeToString(ViewFilter(text = text))},"sort":"publishedDesc","limit":null}""", now, true)

    private fun subscription(id: String, title: String) = Subscription(id, "https://example.test/$id.xml", title, "Author",
        "About $title", Artwork("https://example.test/$id.png"), 10, null, 45.0, PlaybackSettingsOverride(speed = 1.4),
        WebsiteUrl.Published("https://example.test/$id"))

    private fun episode(id: String, podcast: String, title: String, published: Long) = Episode(id, podcast, "guid-$id", title,
        "<p>Notes on $title with 100% café_talk</p>", published, 1800.0, "https://example.test/$id.mp3", null,
        listOf(Chapter(0.0, "Start", null, null), Chapter(60.5, "Middle", null, "https://example.test/c")), 7,
        WebsiteUrl.Published("https://example.test/$id"))

    /** A synced Library that went offline, including one Operation whose push was never answered. */
    private fun populate(path: Path) = kotlin(path) {
        setMeta("deviceId", device)
        setMeta("registeredAt", "1234")
        setMeta("registered", "true")
        setMeta("serverProtocolVersion", "12")
        ensureState()
        upsertLibrary(
            listOf(subscription("science", "Café Science"), subscription("history", "ПОДКАСТ History")),
            (1..40).map { episode("e$it", if (it % 2 == 0) "science" else "history", if (it == 7) "Quasar Ünïcode" else "Episode $it", it * 1000L) },
            cursor = 97, initialSyncPending = false)
        val confirmed = StateRules.replay(State.initial(PlaybackSettings(1.2, 5.0, 0.0, true)), listOf(
            Change.CreatePlaylist("commute", "Commute", false),
            Change.AddEntry("commute", "e1", Placement.Last), Change.AddEntry("commute", "e2", Placement.Last),
            Change.AddEntry("commute", "e3", Placement.Last), Change.AddEntry(DefaultPlaylistId, "e4", Placement.Last),
            Change.SetCursor("commute", "e2"), Change.ReportPosition("commute", "e2", 612.25, now - 900),
            Change.CreatePlaylist("old", "Old", true), Change.DeletePlaylist("old"), Change.SetTrashDays(14),
            Change.SetActivePlaylist("commute"), Change.MarkPlayed("e9", PlayedSource.Playback("commute")),
            Change.SetDownloadRule(DownloadRule("science", device, DownloadMode.AllNew, 5, 500)),
            Change.SetDownloadRule(DownloadRule("history", device, DownloadMode.OnEntry, null)),
            Change.SetFeedRefreshInterval(60),
        ).mapIndexed { i, change -> Operation("confirmed-$i", "another-device", i.toLong(), now - 1000 + i, change) }).state
        commitPull(PullPage(41, confirmed, emptyList()), emptyList())
        for ((i, change) in listOf(
            Change.ReportPosition("commute", "e2", 700.5, now, listOf(ListeningAmount("2026-09-21", "science", 88.0))),
            Change.AddEntry("commute", "e7", Placement.Next),
            Change.MoveEntry("commute", "e1", "e3"),
            Change.SetStar("e7", true),
            Change.RecordListening(listOf(ListeningAmount("2026-09-21", "history", 30.0))),
            Change.MarkPlayed("e5", PlayedSource.User),
            Change.SaveView(View("v", "Unplayed cafés", ViewFilter(text = "cafe", played = PlayedFilter.Unplayed), ViewSort.PublishedDesc, 20)),
            Change.SetAudioSettings("science", AudioChoices(TrimSilence.Balanced, true, monoAudio = false)),
            Change.SetSubscriptionOverrides("history", PlaybackSettingsOverride(speed = 2.0), 30.0),
        ).withIndex()) {
            record(change, now + i, "offline-$i")
            if (i == 0) markOutboxPushAttempted("offline-0")
        }
        for ((id, manual, bytes) in listOf(Triple("e2", 1, 5_000_000_000L), Triple("e7", 0, 42L)))
            execute("INSERT INTO download VALUES (?, ?, ?, ?)", listOf(id, manual, bytes, now))
        execute("UPDATE episode SET chapters_url = 'https://example.test/ch.json', chapters_fetched_at = 55 WHERE id = 'e2'")
        execute("INSERT INTO feed_state VALUES ('science', 'etag-1', 'yesterday', 77, 3, 'Timed out')")
        execute("INSERT INTO local_operation (id, operation) VALUES (?, ?)",
            listOf("local-1", Operation("local-1", device, 0, 1, Change.SetStar("e1", true)).encode()))
        setMeta("measuredDuration:e2", "kept")
        setMeta("formDraft:add-podcast", "half-typed")
    }

    /** Every row Kotlin stores, by table. FTS5 shadow tables are checked by integrity-check instead. */
    private fun LocalDatabase.contents(like: Map<String, List<Row>>? = null): Map<String, List<Row>> {
        val tables = like?.keys ?: query("SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE '%\\_search%' ESCAPE '\\' AND name NOT LIKE 'sqlite%'")
            .map { it["name"] as String }
        return tables.associateWith { table ->
            val columns = like?.get(table)?.firstOrNull()?.keys ?: query("SELECT * FROM $table LIMIT 1").firstOrNull()?.keys
            if (columns == null) query("SELECT * FROM $table")
            else query("SELECT ${columns.joinToString()} FROM $table").sortedBy { it.values.joinToString("|") }
        }
    }

    private fun assertKept(before: Map<String, List<Row>>, after: Map<String, List<Row>>) {
        for ((table, rows) in before) {
            if (table == "sync_meta") assertEquals(emptyList(), rows - after.getValue(table).toSet(), "sync_meta")
            else assertEquals(rows, after.getValue(table), table)
        }
    }

    private fun LocalDatabase.assertSound() {
        assertEquals("ok", query("PRAGMA integrity_check").single().values.single())
        assertEquals(emptyList(), query("PRAGMA foreign_key_check"))
        execute("INSERT INTO episode_search(episode_search, rank) VALUES ('integrity-check', 1)")
        execute("INSERT INTO subscription_search(subscription_search, rank) VALUES ('integrity-check', 1)")
        // One insert, delete and update trigger each: two sets would index every Episode twice.
        // Rust's episode_search_waiting_ triggers only count changes; they don't index anything.
        assertEquals(3L, query("""SELECT count(*) AS n FROM sqlite_schema WHERE type = 'trigger'
            AND name LIKE 'episode_search_%' AND name NOT LIKE 'episode_search_waiting_%'""").single()["n"])
    }

    private fun beside(path: Path, suffix: String) = path.resolveSibling("${path.fileName}$suffix").toFile()

    /** The database and its log, byte for byte. An empty log holds nothing, so it counts as none. */
    private fun bytes(path: Path) = listOf("", "-wal").map { suffix ->
        beside(path, suffix).takeIf { it.length() > 0 }?.let { file ->
            MessageDigest.getInstance("SHA-256").digest(file.readBytes()).joinToString("") { "%02x".format(it) }
        }
    }

    private fun assertRefusedUntouched(path: Path, reason: String) {
        val before = bytes(path)
        // The second attempt also meets whatever the first one left behind.
        repeat(2) {
            assertContains(assertFailsWith<CoreFfiException> { rust(path) }.toString(), reason)
            assertEquals(before, bytes(path), reason)
        }
    }

    @Test fun `a Library that isn't lent is refused byte for byte`() {
        for ((name, reason) in listOf("unprepared" to "hasn't prepared", "returned" to "taken it back")) {
            val path = directory.resolve("$name.sqlite").also(::populate)
            if (name == "returned") kotlin(path) { assertTrue(prepareForPortableLibrary()) }
            // So that this one also has Rust's tables.
            if (name == "returned") rust(path).use { it.edit(Change.SetStar("e8", true), now + 40) }
            val crashed = directory.resolve("$name-crashed.sqlite")
            val before = kotlin(path) {
                returnFromPortableLibrary()
                setMeta("formDraft:add-podcast", "in the log")
                assertRefusedUntouched(path, reason)
                assertNotNull(bytes(path)[1], "Kotlin's log should still hold its last writes")
                for (suffix in listOf("", "-wal")) beside(path, suffix).copyTo(beside(crashed, suffix))
                contents()
            }
            // Nobody else has these open, so Rust is the last to close them.
            assertRefusedUntouched(crashed, reason)
            assertRefusedUntouched(path, reason)
            val backup = directory.resolve("$name-backup.sqlite")
            path.toFile().copyTo(backup.toFile())
            RustSqliteDriver.open(backup.toString()).use { c -> c.prepare("PRAGMA journal_mode = DELETE").use { it.step(); assertEquals("delete", it.getText(0)) } }
            assertRefusedUntouched(backup, reason)
            assertFalse(beside(backup, "-wal").exists(), "Rust changed the backup's journal mode")

            for (copy in listOf(path, crashed, backup)) kotlin(copy) {
                assertEquals(before, contents())
                assertSound()
                assertEquals(listOf("e7"), find("quasar"))
                val next = outbox().size
                assertEquals(next.toLong(), record(Change.SetStar("e9", true), now + 50).sequence)
                assertTrue(prepareForPortableLibrary())
                // A backup of a lent Library is as good as the original.
                rust(copy).use { assertEquals(true, it.state().episodeStates["e9"]?.starred) }
            }
        }
    }

    @Test fun `a prepared Library opens in Rust with everything intact`() {
        val path = directory.resolve("prepared.sqlite")
        populate(path)
        lateinit var before: Map<String, List<Row>>
        lateinit var state: State
        lateinit var searches: Map<String, List<Any?>>
        val words = listOf("quasar", "unicode", "CAFÉ", "подкаст", "100%", "é_t", "qu", "episode 1", "missing")
        kotlin(path) {
            before = contents()
            state = loadState()
            searches = words.associateWith { find(it) }
            assertTrue(prepareForPortableLibrary())
            assertKept(before, contents(before))
        }
        // The second open must be as uneventful as every later app launch.
        repeat(2) {
            rust(path).use { library ->
                assertEquals(state, library.state())
                assertEquals("41", library.getMeta("userCursor"))
                assertEquals("97", library.getMeta("libraryCursor"))
                assertEquals("9", library.getMeta("nextSequence"))
                assertEquals("1234", library.getMeta("deviceRegisteredAt"))
                assertEquals("half-typed", library.getMeta("formDraft:add-podcast"))
                assertEquals(searches, words.associateWith { library.search(it) })
                val downloads = Json.parseToJsonElement(library.listDownloadsJson()).jsonArray.map { it.jsonObject }
                assertEquals(setOf(Triple("e2", true, 5_000_000_000L), Triple("e7", false, 42L)), downloads.map {
                    Triple(it.getValue("episodeId").jsonPrimitive.content, it.getValue("manual").jsonPrimitive.boolean, it.getValue("bytes").jsonPrimitive.long)
                }.toSet())
                val entries = state.playlists.single { it.id == "commute" }.entries
                val rows = Json.parseToJsonElement(library.summariesByIdsJson(entries.map { it.episodeId }, "commute")).jsonArray.map { it.jsonObject }
                assertEquals(entries.map { it.episodeId to it.position },
                    rows.map { it.getValue("id").jsonPrimitive.content to it.getValue("entryPosition").jsonPrimitive.double })
                assertEquals("e2", rows.single { it.getValue("isCursor").jsonPrimitive.boolean }.getValue("id").jsonPrimitive.content)
                assertContains(assertNotNull(library.episodeDetailJson("e2")), "Middle")
            }
        }
        kotlin(path) {
            assertKept(before, contents(before))
            assertSound()
        }
    }

    /** Answers both clients alike, returning what was pushed plus another Device's change. */
    private class Loopback : AutoCloseable {
        val requests = CopyOnWriteArrayList<String>()
        val pushed = CopyOnWriteArrayList<Operation>()
        var catalogue = LibraryPage(98, emptyList(), emptyList(), false)
        private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
            createContext("/") { exchange ->
                val request = "${exchange.requestMethod} ${exchange.requestURI}"
                requests += request
                val body = exchange.requestBody.readBytes().decodeToString()
                val reply = when {
                    request == "GET /api/health" -> """{"status":"ok","protocolVersion":12}"""
                    request == "POST /api/sync/push" -> {
                        pushed += Json.parseToJsonElement(body).jsonObject.getValue("operations").jsonArray.map { ProtocolJson.decodeFromJsonElement<Operation>(it) }
                        """{"cursor":60,"accepted":${pushed.size}}"""
                    }
                    request.startsWith("GET /api/sync/pull") -> ProtocolJson.encodeToString(PullPage(60, null,
                        pushed + Operation("remote", "another-device", 99, 1_790_000_000_500, Change.SetStar("e3", true))))
                    request.startsWith("GET /api/library/changes") -> ProtocolJson.encodeToString(catalogue)
                    else -> null
                }?.toByteArray()
                exchange.sendResponseHeaders(if (reply == null) 404 else 200, reply?.size?.toLong() ?: -1)
                exchange.responseBody.use { if (reply != null) it.write(reply) }
            }
            start()
        }
        val origin = "http://127.0.0.1:${server.address.port}"
        override fun close() = server.stop(0)
    }

    private fun CoreLibrary.sync(server: Loopback) =
        syncServerAs(server.origin, "PodList Android", "android", "PodList Android test", true)

    @Test fun `Rust sends the offline queue unchanged and resumes both cursors as Kotlin would`() {
        val path = directory.resolve("rust-sync.sqlite").also(::populate)
        val twin = directory.resolve("kotlin-sync.sqlite").also(::populate)
        val page = LibraryPage(98, emptyList(), listOf(
            episode("e7", "science", "Renamed Pulsar", 7000), episode("e41", "science", "Brand new", 41_000)), false)
        val queued = kotlin(path) { outbox().also { assertTrue(prepareForPortableLibrary()) } }
        val edit = Change.SetCursor("commute", "e3")

        val synced = Loopback().use { server ->
            server.catalogue = page
            rust(path).use { library ->
                library.recordEditJson(device, ProtocolJson.encodeToString<Change>(edit), now + 100, false)
                library.sync(server)
                assertEquals(queued, server.pushed.dropLast(1))
                // A reused sequence would clash with an edit the server may already hold.
                assertEquals(Triple(device, 9L, edit as Change), server.pushed.last().let { Triple(it.deviceId, it.sequence, it.change) })
                assertContains(server.requests, "GET /api/sync/pull?since=41")
                assertContains(server.requests, "GET /api/library/changes?since=97")
                assertFalse("POST /api/devices" in server.requests)
                assertEquals("60", library.getMeta("userCursor"))
                assertEquals("98", library.getMeta("libraryCursor"))
                assertEquals(listOf("e7"), library.search("pulsar"))
                assertEquals(emptyList(), library.search("quasar"))
                library.state()
            }
        }
        val expected = Loopback().use { server ->
            server.catalogue = page
            kotlin(twin) {
                record(edit, now + 100)
                SyncClient(this, HttpTransport(server.origin)).sync()
                loadState()
            }
        }
        assertEquals(expected, synced)
        assertEquals(700.5, synced.playlists.single { it.id == "commute" }.entries.single { it.episodeId == "e2" }.position)
        kotlin(path) {
            assertEquals(emptyList(), outbox())
            assertEquals(synced, loadState())
            assertEquals(2, query("SELECT * FROM download").size)
            assertSound()
        }
    }

    @Test fun `listening queued before the first pull is counted once`() {
        val path = directory.resolve("never-synced.sqlite")
        kotlin(path) {
            setMeta("deviceId", device)
            setMeta("registered", "true")
            setMeta("serverProtocolVersion", "12")
            ensureState()
            record(Change.RecordListening(listOf(ListeningAmount("2026-09-21", "science", 30.0))), now, "first")
            assertTrue(prepareForPortableLibrary())
        }
        Loopback().use { server ->
            // An empty Library also takes the Rust migrations that a populated one skips.
            server.catalogue = LibraryPage(5, listOf(subscription("science", "Science")), listOf(episode("e1", "science", "First light", 1)), false)
            rust(path).use { library ->
                library.sync(server)
                assertContains(server.requests, "GET /api/library/changes?since=0")
                assertEquals(listOf("e1"), library.search("first light"))
                assertEquals(30.0, library.state().listeningLog?.get("2026-09-21")?.get("science"))
            }
        }
        kotlin(path) { assertSound() }
    }

    @Test fun `a partly indexed older Library waits, then upgrades`() {
        val path = directory.resolve("older.sqlite")
        createPreviousLibrary(path, 1100)
        kotlin(path) {
            assertFalse(prepareForPortableLibrary())
            assertEquals(emptyList(), query("SELECT 1 FROM sqlite_schema WHERE name = '_podlist_migrations'"))
            checkNotNull(pendingSearchUpgrade()).use { assertTrue(it.prepareIndexes { true }); assertTrue(it.indexNextBatch()) }
            assertFalse(prepareForPortableLibrary())
            checkNotNull(pendingSearchUpgrade()).use { while (it.indexNextBatch()) { /* finish */ } }
            assertTrue(prepareForPortableLibrary())
        }
        rust(path).use { library ->
            assertEquals(listOf("ep-1100"), library.search("quasar"))
            assertEquals(1100, library.search("field notes").size)
        }
        kotlin(path) { assertSound() }
    }

    @Test fun `Kotlin can keep a prepared Library, before and after Rust opens it`() {
        val path = directory.resolve("fallback.sqlite")
        populate(path)
        kotlin(path) { assertTrue(prepareForPortableLibrary()) }
        for (round in 1..2) {
            kotlin(path) {
                returnFromPortableLibrary()
                // A first sync normally swaps the triggers to index later. These must be left alone.
                deferEpisodeSearchForBulkSync()
                assertTrue(searchReady())
                upsertLibrary(emptyList(), listOf(episode("new-$round", "science", "Nebula $round", 50_000L + round)))
                execute("DELETE FROM episode WHERE id = 'e${30 + round}'")
                assertEquals(listOf("new-$round"), find("nebula $round"))
                record(Change.SetStar("new-$round", true), now + 200 + round)
                assertEquals(9 + round, outbox().size)
                assertTrue(prepareForPortableLibrary())
                assertSound()
            }
            rust(path).use { library ->
                assertEquals(listOf("new-$round"), library.search("nebula $round"))
                assertEquals("${9 + round}", library.getMeta("nextSequence"))
            }
        }
    }

    @Test fun `a refused open does not prevent the later upgrade`() {
        val path = directory.resolve("retried.sqlite")
        populate(path)
        assertFailsWith<CoreFfiException> { rust(path) }
        val state = kotlin(path) { assertTrue(prepareForPortableLibrary()); loadState() }
        rust(path).use { assertEquals(state, it.state()) }
        kotlin(path) { assertSound() }
    }

    @Test fun `Rust and Kotlin still name the shared migrations alike`() {
        val path = directory.resolve("fresh.sqlite")
        rust(path).close()
        RustSqliteDriver.open(path.toString()).use { connection ->
            connection.prepare("SELECT group_concat(id || ' ' || name) FROM (SELECT * FROM _podlist_migrations WHERE scope = 'shared' ORDER BY id)").use {
                it.step()
                assertEquals(SharedSchema.migrations.joinToString(",") { m -> "${m.id} ${m.name}" }, it.getText(0))
            }
        }
    }

    private fun alone(path: Path) = LocalDatabase(path.toString(), standalone = true)
    private fun <T> alone(path: Path, block: LocalDatabase.() -> T) = alone(path).use(block)
    private fun LocalDatabase.history() = query("SELECT operation FROM local_operation ORDER BY seq").map { Operation.decode(it["operation"] as String) }

    /** A standalone Library with a few edits of its own, as the app leaves it. */
    private fun populateStandalone(path: Path) = alone(path) {
        setMeta("deviceId", device)
        setMeta("registeredAt", "1234")
        ensureState()
        initializeStandalone()
        upsertLibrary(listOf(subscription("science", "Science"), subscription("history", "History")),
            (1..12).map { episode("e$it", if (it % 2 == 0) "science" else "history", "Episode $it", it * 1000L) })
        record(Change.CreatePlaylist("commute", "Commute", false), now, "local-create")
        record(Change.AddEntry("commute", "e1", Placement.Last), now + 1, "local-add-1")
        record(Change.AddEntry("commute", "e2", Placement.Last), now + 2, "local-add-2")
        record(report(321.5, now + 3, 30.0), now + 3, "local-position")
        record(Change.MarkPlayed("e4", PlayedSource.User), now + 4, "local-played")
        execute("INSERT INTO download VALUES ('e2', 1, 42, $now)")
    }

    /** What a person might do between two launches. Order matters to nearly all of it. */
    private fun edits(round: Int): List<Change> = listOf(
        report(400.0 * round, now + 100L * round, 7.0),
        Change.AddEntry("commute", "e${4 + round}", Placement.Next),
        Change.MoveEntry("commute", "e1", "e${4 + round}"),
        Change.SetStar("e$round", true),
        Change.RecordListening(listOf(ListeningAmount("2026-09-21", "history", 5.0))),
        if (round == 1) Change.MarkPlayed("e5", PlayedSource.Playback("commute"))
        else Change.FinishEntry("e${4 + round}", "commute"),
        Change.MarkSubscriptionPlayed(if (round % 2 == 0) "science" else "history"),
        Change.MarkUnplayed("e${6 + round}"),
        Change.SetSubscriptionOverrides("science", PlaybackSettingsOverride(speed = 1.0 + round / 4.0), 10.0 * round),
        Change.SaveView(View("v", "Round $round", ViewFilter(played = PlayedFilter.Unplayed), ViewSort.PublishedDesc, 20)),
        Change.CreatePlaylist("spare-$round", "Spare $round", true),
        Change.DeletePlaylist("spare-$round"),
        Change.SetDownloadRule(DownloadRule("science", device, DownloadMode.AllNew, round.toLong(), 500)),
        Change.Rewind("commute", now + 100L * round),
    )

    /** Subscribes, imports metadata and ignores repeated Operation ids, as the real server does. */
    private class BringOverServer : SyncTransport {
        val received = mutableListOf<Operation>()
        var repeated = 0
        var state = State.initial()
        var losePush = true
        private val subscriptions = mutableListOf<Subscription>()
        private val episodes = mutableListOf<Episode>()
        override fun request(method: String, path: String, body: String?): String {
            fun field(name: String) = ProtocolJson.parseToJsonElement(body!!).jsonObject.getValue(name)
            return when {
                path == "/api/health" -> """{"status":"ok","protocolVersion":14}"""
                path == "/api/devices" -> body!!
                path == "/api/subscriptions" -> {
                    val feed = field("feedUrl").jsonPrimitive.content
                    val found = subscriptions.find { it.feedUrl == feed } ?: Subscription("server-${feed.substringAfterLast('/')}", feed, "Podcast",
                        null, null, null, 100, null, null, PlaybackSettingsOverride()).also { subscriptions += it }
                    ProtocolJson.encodeToString(found)
                }
                path == "/api/subscriptions/bring-over" -> {
                    for (item in field("episodes").jsonArray.map { it.jsonObject }) {
                        val sub = subscriptions.single { it.feedUrl == item.getValue("feedUrl").jsonPrimitive.content }
                        episodes += ProtocolJson.decodeFromJsonElement<Episode>(JsonObject((item - "feedUrl") +
                            mapOf("id" to JsonPrimitive("server-${item.getValue("guid").jsonPrimitive.content}"), "subscriptionId" to JsonPrimitive(sub.id))))
                    }
                    ""
                }
                path == "/api/sync/push" -> {
                    for (operation in ProtocolJson.decodeFromJsonElement<List<Operation>>(field("operations"))) {
                        if (received.any { it.id == operation.id }) { repeated++; continue }
                        received += operation
                        state = StateRules.apply(state, operation.change, operation.recordedAt)
                    }
                    if (losePush) { losePush = false; throw java.io.IOException("The answer was lost") }
                    """{"cursor":${received.size},"accepted":1}"""
                }
                path.startsWith("/api/sync/pull") -> ProtocolJson.encodeToString(PullPage(received.size.toLong(), null, received.drop(path.substringAfter("since=").toInt())))
                path.startsWith("/api/library/changes") -> ProtocolJson.encodeToString(LibraryPage(10L + episodes.size, subscriptions, episodes, false))
                else -> error("$method $path")
            }
        }
    }

    private fun bringOver(path: Path, name: String): BringOverServer {
        val server = BringOverServer()
        val files = directory.resolve("$name-files").toFile()
        val sourceFiles = AudioFiles(files.resolve("source"))
        sourceFiles.save("e2", listOf("audio")) { _, output -> output.write(ByteArray(42)); 42 }
        fun run() = alone(path).use { source -> kotlin(directory.resolve("$name-target.sqlite")) {
            ensureState()
            BringOver(source, this, server, sourceFiles, AudioFiles(files.resolve("target"))).run { begin(); resume() }
        } }
        assertFailsWith<java.io.IOException> { run() }
        assertTrue(run().complete)
        assertTrue(run().complete)
        assertTrue(server.repeated > 0, "The lost answer should have made it send again")
        kotlin(directory.resolve("$name-target.sqlite")) {
            assertEquals(server.state, loadState())
            assertEquals(emptyList(), outbox())
        }
        return server
    }

    @Test fun `standalone edits by Rust reach a server once, as if Kotlin had made them all`() {
        val path = directory.resolve("standalone.sqlite").also(::populateStandalone)
        val twin = directory.resolve("standalone-twin.sqlite").also(::populateStandalone)
        for (round in 1..3) {
            alone(path) { assertTrue(prepareForPortableLibrary()) }
            val before = alone(path) { query("SELECT * FROM local_operation ORDER BY seq") }
            // Rust starts again for each edit, as if the app had been closed in between.
            for ((i, change) in edits(round).withIndex()) rust(path).use { it.edit(change, now + 100L * round + i, standalone = true) }
            alone(path) {
                assertEquals(before, query("SELECT * FROM local_operation ORDER BY seq").take(before.size))
                returnFromPortableLibrary()
                assertNull(getMeta("nativeProfile"))
                assertNull(getMeta("playlistLogNext"))
                assertEquals(emptyList(), outbox())
                assertSound()
                record(Change.SetStar("e${9 + round}", true), now + 100L * round + 50)
            }
            alone(twin) {
                for ((i, change) in edits(round).withIndex()) record(change, now + 100L * round + i)
                record(Change.SetStar("e${9 + round}", true), now + 100L * round + 50)
            }
        }
        val history = alone(path) { history() }
        val expected = alone(twin) { history() }
        fun plain(operations: List<Operation>) = operations.map { it.copy(id = "part:" + it.id.substringAfter(':', "")) }
        assertEquals(plain(expected), plain(history))
        assertEquals(history.size, history.map { it.id }.toSet().size)
        assertTrue(history.count { it.change is Change.MarkPlayed } > 4, "Marking a Podcast Played should name its Episodes")
        val returned = alone(path) { loadState() }
        assertEquals(alone(twin) { loadState() }, returned)
        assertEquals(true, returned.playlists.single { it.id == "commute" }.rewindHistory)
        fun settings(from: Path) = alone(from) { query("SELECT id, playback_settings, played_threshold FROM subscription ORDER BY id") }
            .map { row -> Triple(row["id"], ProtocolJson.decodeFromString<PlaybackSettingsOverride>(row["playback_settings"] as String), row["played_threshold"]) }
        assertEquals(settings(twin), settings(path))

        val server = bringOver(path, "rust")
        val sent = history.filterNot { it.change is Change.MarkSubscriptionPlayed }.map { it.id }
        assertEquals(sent, server.received.map { it.id }.filter { it in sent })
        assertEquals(sent.size + 3, server.received.size, "Only the three starter Views are added")
        assertEquals(bringOver(twin, "kotlin").state, server.state)
        assertEquals(30.0 + 3 * 7, server.state.listeningLog!!.getValue("2026-09-21").getValue("server-science.xml"))
    }

    @Test fun `a failed standalone edit is absent from the history that returns`() {
        val path = directory.resolve("standalone-failed.sqlite").also(::populateStandalone)
        alone(path) { assertTrue(prepareForPortableLibrary()) }
        val bulk = Change.MarkSubscriptionPlayed("science")
        rust(path).use { it.edit(Change.SetStar("e1", true), now + 100, standalone = true) }
        val before = alone(path) { contents() }
        for (event in listOf("INSERT ON local_operation WHEN new.id LIKE '%:e8'", "INSERT ON episode_state", "UPDATE ON sync_meta WHEN new.key = 'nextSequence'")) {
            alone(path) { execute("CREATE TRIGGER broken BEFORE $event BEGIN SELECT RAISE(ABORT, 'disk trouble'); END") }
            rust(path).use { assertContains(assertFailsWith<CoreFfiException> { it.edit(bulk, now + 101, standalone = true) }.toString(), "disk trouble") }
            alone(path) { assertEquals(before, contents(), event); execute("DROP TRIGGER broken") }
        }
        rust(path).use { it.edit(bulk, now + 102, standalone = true) }
        alone(path) {
            returnFromPortableLibrary()
            val added = history().drop(5)
            // One star, then the request and the five Episodes that weren't already Played.
            assertEquals(listOf(5L) + List(6) { 6L }, added.map { it.sequence })
            assertEquals(7L, record(Change.SetStar("e3", true), now + 103).sequence)
        }
    }

    @Test fun `a standalone history with a gap or a stranger in it is refused unchanged`() {
        val insert = "INSERT INTO local_operation (id, operation) VALUES (?, ?)"
        fun LocalDatabase.add(sequence: Long, by: String = device) =
            Operation("extra", by, sequence, now, Change.SetStar("e2", true)).let { execute(insert, listOf(it.id, it.encode())) }
        val cases = mapOf<String, Pair<String, LocalDatabase.() -> Unit>>(
            "lost" to ("is missing" to { execute("DELETE FROM local_operation WHERE seq = (SELECT max(seq) FROM local_operation)") }),
            "skipped" to ("missing or repeated" to { execute("DELETE FROM local_operation WHERE seq = (SELECT max(seq) - 1 FROM local_operation)") }),
            "repeated" to ("missing or repeated" to { add(6) }),
            "uncounted" to ("is missing" to { add(7) }),
            "stranger" to ("this Device's" to { add(7, "someone-else"); setMeta("nextSequence", "8") }),
            "garbled" to ("unreadable" to { execute(insert, listOf("extra", "{")) }),
            "older" to ("Older standalone edits" to { execute("DELETE FROM local_operation WHERE id = 'local-played'") }),
            "synced" to ("as a paired one" to { setMeta("userCursor", "5") }),
            "queued" to ("as a paired one" to { execute("INSERT INTO outbox (id, operation) VALUES ('q', ?)", listOf(Operation("q", device, 6, now, Change.SetStar("e2", true)).encode())) }),
            "forgotten" to ("no longer knew" to { execute("DELETE FROM sync_meta WHERE key = 'nativeProfile'") }),
        )
        for ((name, case) in cases) {
            val path = directory.resolve("standalone-$name.sqlite").also(::populateStandalone)
            alone(path) { assertTrue(prepareForPortableLibrary()) }
            rust(path).use { library -> repeat(2) { library.edit(Change.SetStar("e${it + 1}", true), now + 100 + it, standalone = true) } }
            alone(path) {
                case.second(this)
                val before = contents()
                assertContains(refused { returnFromPortableLibrary() }, case.first, message = name)
                assertEquals(before, contents(), name)
                refused { record(Change.SetStar("e9", true), now + 200) }
            }
        }
    }

    @Test fun `standalone edits by an older Rust build stay refused`() {
        // It didn't know the key, so it kept only its own log and left `local_operation` alone.
        fun olderRust(path: Path) = kotlin(path) {
            execute("CREATE TABLE standalone_playlist_log (seq INTEGER PRIMARY KEY, operation TEXT NOT NULL)")
            execute("UPDATE episode_state SET starred = 1 WHERE episode_id = 'e4'")
            for (key in listOf("nextSequence", "playlistLogNext")) setMeta(key, "6")
        }
        val path = directory.resolve("standalone-older.sqlite").also(::populateStandalone)
        alone(path) { assertTrue(prepareForPortableLibrary()) }
        olderRust(path)
        // A newer Rust doesn't add to a history that already has a gap.
        rust(path).use { assertContains(assertFailsWith<CoreFfiException> { it.edit(Change.SetStar("e2", true), now + 101, standalone = true) }.toString(), "brought over") }
        alone(path) {
            val before = contents()
            assertContains(refused { returnFromPortableLibrary() }, "standalone edits")
            assertEquals(before, contents())
        }
        // Kotlin may also have lent it before there was a history to check.
        val early = directory.resolve("standalone-early.sqlite").also(::populateStandalone)
        fun LocalDatabase.lentEarly() {
            assertTrue(prepareForPortableLibrary())
            setMeta("portableHandoff", JsonObject(Json.parseToJsonElement(getMeta("portableHandoff")!!).jsonObject - "history").toString())
            execute("DELETE FROM sync_meta WHERE key = 'nativeProfile'")
        }
        alone(early) { lentEarly(); assertTrue(prepareForPortableLibrary()); returnFromPortableLibrary(); lentEarly(); setMeta("nextSequence", "6")
            assertContains(refused { returnFromPortableLibrary() }, "standalone edits") }
    }

    /** Keeps an ordered log and ignores repeated ids, as the real server does. */
    private class PairedServer(private var stateCursor: Long = 41, var catalogueCursor: Long = 97) : AutoCloseable {
        val requests = CopyOnWriteArrayList<String>()
        val pushes = CopyOnWriteArrayList<List<Operation>>()
        val log = CopyOnWriteArrayList<Pair<Long, Operation>>()
        val pages = CopyOnWriteArrayList<LibraryPage>()
        @Volatile var failing: String? = null
        /** Runs before each answer, with the request it is for. */
        @Volatile var before: ((String) -> Unit)? = null
        private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
            createContext("/") { exchange ->
                val request = "${exchange.requestMethod} ${exchange.requestURI}"
                requests += request
                val body = exchange.requestBody.readBytes().decodeToString()
                before?.invoke(request)
                val since = exchange.requestURI.query?.substringAfter("since=")?.toLong() ?: 0
                val reply = when {
                    failing?.let { request.startsWith(it) } == true -> null
                    request == "GET /api/health" -> """{"status":"ok","protocolVersion":12}"""
                    request == "POST /api/devices" -> body
                    request == "POST /api/sync/push" -> {
                        val sent = Json.parseToJsonElement(body).jsonObject.getValue("operations").jsonArray.map { ProtocolJson.decodeFromJsonElement<Operation>(it) }
                        pushes += sent
                        """{"cursor":$stateCursor,"accepted":${sent.count { accept(it) }}}"""
                    }
                    request.startsWith("GET /api/sync/pull") ->
                        ProtocolJson.encodeToString(PullPage(stateCursor, null, log.filter { it.first > since }.map { it.second }))
                    request.startsWith("GET /api/library/changes") -> ProtocolJson.encodeToString(
                        pages.firstOrNull { it.cursor > since } ?: LibraryPage(maxOf(since, catalogueCursor), emptyList(), emptyList(), false))
                    else -> null
                }?.toByteArray()
                exchange.sendResponseHeaders(if (reply == null) 500 else 200, reply?.size?.toLong() ?: -1)
                exchange.responseBody.use { if (reply != null) it.write(reply) }
            }
            start()
        }
        val origin = "http://127.0.0.1:${server.address.port}"
        fun accept(operation: Operation): Boolean {
            if (log.any { it.second.id == operation.id }) return false
            log += ++stateCursor to operation
            return true
        }
        override fun close() = server.stop(0)
    }

    private fun CoreLibrary.sync(server: PairedServer) =
        syncServerAs(server.origin, "PodList Android", "android", "PodList Android test", true)
    private fun LocalDatabase.sync(server: PairedServer) = SyncClient(this, HttpTransport(server.origin)).sync()
    private fun CoreLibrary.edit(change: Change, at: Long, standalone: Boolean = false) =
        recordEditJson(device, ProtocolJson.encodeToString<Change>(change), at, standalone)
    private fun report(position: Double, at: Long, seconds: Double) =
        Change.ReportPosition("commute", "e2", position, at, listOf(ListeningAmount("2026-09-21", "science", seconds)))
    private fun refused(block: () -> Unit) = assertNotNull(assertFailsWith<PortableHandoffRefused> { block() }.message)

    @Test fun `Kotlin edits and syncs after Rust without reusing a sequence or replaying anything`() {
        val path = directory.resolve("round-trip.sqlite").also(::populate)
        PairedServer().use { server ->
            val base = kotlin(path) { assertNotNull(confirmedState()) }
            kotlin(path) { assertTrue(prepareForPortableLibrary()) }
            var at = now + 100
            for (round in 1..2) {
                rust(path).use { library ->
                    library.edit(report(800.0 * round, ++at, 7.0), at)
                    server.accept(Operation("remote-$round", "another-device", round.toLong(), ++at, Change.SetStar("e${10 + round}", true)))
                    server.catalogueCursor += 1
                    server.pages += LibraryPage(server.catalogueCursor, emptyList(), listOf(episode("new-$round", "science", "Nebula $round", 60_000L + round)), false)
                    library.sync(server)
                    // Left queued for Kotlin to send.
                    library.edit(report(800.0 * round + 5, ++at, 5.0), at)
                }
                kotlin(path) {
                    returnFromPortableLibrary()
                    val cursors = "GET /api/sync/pull?since=${getMeta("userCursor")}" to "GET /api/library/changes?since=${server.catalogueCursor}"
                    val next = 4L * round + 7
                    assertEquals("$next", getMeta("sequence"))
                    assertEquals(next, record(report(800.0 * round + 9, ++at, 3.0), at).sequence)
                    server.requests.clear()
                    sync(server)
                    assertContains(server.requests, cursors.first)
                    assertContains(server.requests, cursors.second)
                    assertFalse("POST /api/devices" in server.requests)
                    assertEquals(1, server.requests.count { "/api/library/changes" in it })
                    assertEquals(listOf("new-$round"), find("nebula $round"))
                    assertEquals("half-typed", getMeta("formDraft:add-podcast"))
                    assertEquals("kept", getMeta("measuredDuration:e2"))
                    assertEquals(2, query("SELECT * FROM download").size)
                    assertSound()
                    // An edit Rust hasn't seen, so the next loan must carry a newer sequence.
                    record(Change.SetStar("e${20 + round}", true), ++at)
                    sync(server)
                    assertTrue(prepareForPortableLibrary())
                    assertEquals(getMeta("sequence"), getMeta("nextSequence"))
                }
            }
            val own = server.log.map { it.second }.filter { it.deviceId == device }
            assertEquals((0L until own.size).toList(), own.map { it.sequence })
            val truth = StateRules.replay(base, server.log.map { it.second }).state
            // 88 seconds offline, then 7 + 5 + 3 in each round.
            assertEquals(88.0 + 2 * 15, truth.listeningLog!!.getValue("2026-09-21").getValue("science"))
            kotlin(path) {
                assertEquals(truth, loadState())
                assertEquals(truth, confirmedState())
                assertEquals(emptyList(), outbox())
            }
            rust(path).use { assertEquals(truth, it.state()) }
        }
    }

    @Test fun `a report Rust sent without an answer isn't merged into a later one`() {
        val path = directory.resolve("unanswered.sqlite").also(::populate)
        PairedServer().use { server ->
            kotlin(path) { sync(server); assertTrue(prepareForPortableLibrary()) }
            val before = kotlin(path) { loadState().listeningLog!!.getValue("2026-09-21").getValue("science") }
            server.failing = "GET /api/sync/pull"
            rust(path).use { library ->
                library.edit(report(710.0, now + 100, 10.0), now + 100)
                library.edit(report(720.0, now + 110, 20.0), now + 110)
                assertFailsWith<CoreFfiException> { library.sync(server) }
            }
            val sent = server.pushes.last()
            assertEquals(2, sent.size)
            server.failing = null
            kotlin(path) {
                returnFromPortableLibrary()
                record(report(730.0, now + 120, 40.0), now + 120)
                sync(server)
                assertEquals(sent, server.pushes.last().take(2))
                assertEquals(before + 70, loadState().listeningLog!!.getValue("2026-09-21").getValue("science"))
                assertEquals(emptyList(), outbox())
            }
        }
    }

    @Test fun `edits Rust makes before the first pull are counted once`() {
        val path = directory.resolve("new-pairing.sqlite")
        PairedServer(stateCursor = 0, catalogueCursor = 0).use { server ->
            kotlin(path) { setMeta("deviceId", device); ensureState(); assertTrue(prepareForPortableLibrary()) }
            rust(path).use { library ->
                library.setMeta("serverProtocolVersion", "12")
                library.edit(Change.RecordListening(listOf(ListeningAmount("2026-09-21", "science", 30.0))), now)
                library.sync(server)
            }
            kotlin(path) {
                returnFromPortableLibrary()
                assertEquals(getMeta("deviceRegisteredAt"), assertNotNull(getMeta("registeredAt")))
                record(Change.RecordListening(listOf(ListeningAmount("2026-09-21", "science", 12.0))), now + 1)
                sync(server)
                assertEquals(42.0, loadState().listeningLog!!.getValue("2026-09-21").getValue("science"))
                assertEquals(1, server.requests.count { it == "POST /api/devices" })
            }
        }
    }

    @Test fun `Kotlin finishes a first catalogue download that Rust started`() {
        val path = directory.resolve("interrupted.sqlite")
        PairedServer(catalogueCursor = 20).use { server ->
            server.pages += LibraryPage(10, listOf(subscription("science", "Science")), listOf(episode("e1", "science", "First light", 1)), true)
            server.pages += LibraryPage(20, emptyList(), listOf(episode("e2", "science", "Second light", 2)), false)
            kotlin(path) { ensureState(); assertTrue(prepareForPortableLibrary()) }
            server.failing = "GET /api/library/changes?since=10"
            rust(path).use { library -> assertFailsWith<CoreFfiException> { library.sync(server) } }
            server.failing = null
            kotlin(path) {
                returnFromPortableLibrary()
                assertFalse(hasCompletedLibrarySync())
                server.requests.clear()
                sync(server)
                assertEquals(listOf("GET /api/library/changes?since=10"), server.requests.filter { "library" in it })
                assertTrue(hasCompletedLibrarySync())
                assertEquals(listOf("e2", "e1"), find("light"))
                assertSound()
            }
        }
    }

    @Test fun `feed validators and backoff survive both ways`() {
        val path = directory.resolve("feeds.sqlite").also(::populate)
        val asked = CopyOnWriteArrayList<Triple<String, String?, String?>>()
        val publisher = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        publisher.createContext("/") { exchange ->
            val feed = exchange.requestURI.path.trim('/')
            asked += Triple(feed, exchange.requestHeaders.getFirst("If-None-Match"), exchange.requestHeaders.getFirst("If-Modified-Since"))
            val body = if (feed != "changed") null else
                "<rss version=\"2.0\"><channel><title>Changed</title><item><guid>c1</guid><title>Fresh</title><enclosure url=\"https://example.test/c1.mp3\" type=\"audio/mpeg\"/></item></channel></rss>".toByteArray()
            if (feed == "changed") exchange.responseHeaders.add("ETag", "changed-2")
            exchange.sendResponseHeaders(mapOf("changed" to 200, "same" to 304).getOrDefault(feed, 503), body?.size?.toLong() ?: -1)
            exchange.responseBody.use { if (body != null) it.write(body) }
        }
        publisher.start()
        try {
            val origin = "http://127.0.0.1:${publisher.address.port}"
            val recent = System.currentTimeMillis() - 45 * 60_000
            kotlin(path) {
                execute("DELETE FROM feed_state")
                // The populated feeds have no loopback publisher.
                execute("UPDATE subscription SET unsubscribed_at = 1")
                upsertLibrary(listOf("changed", "same", "broken", "waiting").map { subscription(it, it).copy(feedUrl = "$origin/$it") }, emptyList())
                for ((id, failures, at) in listOf(Triple("changed", 0, 77L), Triple("same", 0, 77L), Triple("broken", 2, 77L), Triple("waiting", 3, recent)))
                    execute("INSERT INTO feed_state VALUES (?, ?, 'yesterday', ?, ?, ?)", listOf(id, "$id-1", at, failures, if (failures > 0) "Timed out" else null))
                setMeta("feedRefreshed:waiting", "55")
                assertTrue(prepareForPortableLibrary())
            }
            // Rust answers from what Kotlin saved: two failures wait an hour, three wait two.
            rust(path).use { assertEquals(2uL, it.refreshDueStandaloneFeeds()) }
            assertEquals(setOf<Triple<String, String?, String?>>(Triple("changed", "changed-1", "yesterday"), Triple("same", "same-1", "yesterday"),
                Triple("broken", "broken-1", "yesterday")), asked.toSet())

            kotlin(path) {
                returnFromPortableLibrary()
                val rows = query("SELECT * FROM feed_state").associateBy { it["subscription_id"] }
                fun check(id: String) = rows.getValue(id).let { listOf(it["etag"], it["last_modified"], it["failures"], it["last_error"]) }
                assertEquals(listOf<Any?>("changed-2", null, 0L, null), check("changed"))
                assertEquals(listOf<Any?>("same-1", "yesterday", 0L, null), check("same"))
                assertEquals(listOf<Any?>("broken-1", "yesterday", 3L, null), check("broken"))
                assertEquals(listOf<Any?>("waiting-1", "yesterday", 3L, "Timed out"), check("waiting"))
                assertEquals(recent, rows.getValue("waiting")["checked_at"])
                assertEquals("${rows.getValue("same")["checked_at"]}", getMeta("feedRefreshed:same"))
                assertEquals("55", getMeta("feedRefreshed:waiting"))
                assertNull(getMeta("feedRefreshed:broken"))
                assertEquals(1, find("fresh").size)

                // Kotlin waits as Rust would, then checks again with Rust's validators.
                asked.clear()
                val checked = rows.getValue("changed")["checked_at"] as Long
                assertEquals(4, DeviceLibrary(this, now = { checked }).refreshAllFeeds().skipped.size)
                assertEquals(emptyList(), asked.toList())
                val later = checked + 90 * 60_000
                val summary = DeviceLibrary(this, now = { later }).refreshAllFeeds()
                assertEquals(listOf("broken"), summary.skipped.map { it.subscriptionId })
                assertContains(asked, Triple("changed", "changed-2", null))
                assertContains(asked, Triple("same", "same-1", "yesterday"))

                // Kotlin's newer checks replace the ones Rust last saved.
                assertTrue(prepareForPortableLibrary())
                val columns = "subscription_id, checked_at, failures, etag, last_modified"
                assertEquals(query("SELECT $columns FROM feed_state ORDER BY 1"), query("SELECT $columns FROM feed_poll ORDER BY 1"))
                assertEquals(later, query("SELECT checked_at FROM feed_poll WHERE subscription_id = 'same'").single()["checked_at"])
                assertEquals(4L, query("SELECT failures FROM feed_poll WHERE subscription_id = 'waiting'").single()["failures"])
            }
        } finally { publisher.stop(0) }
    }

    @Test fun `repeated calls never put back older values`() {
        val path = directory.resolve("repeated.sqlite").also(::populate)
        kotlin(path) { returnFromPortableLibrary(); assertNull(getMeta("portableHandoff")); assertTrue(prepareForPortableLibrary()) }
        rust(path).use { it.edit(Change.SetStar("e8", true), now + 100); it.setMeta("libraryCursor", "150") }
        kotlin(path) {
            val lent = contents()
            assertTrue(prepareForPortableLibrary())
            assertEquals(lent, contents())
            returnFromPortableLibrary()
            record(Change.SetStar("e9", true), now + 101)
            upsertLibrary(emptyList(), emptyList(), cursor = 170)
            execute("UPDATE feed_state SET checked_at = 99, etag = 'etag-2'")
            val moved = contents()
            returnFromPortableLibrary()
            assertEquals(moved, contents())
            assertTrue(prepareForPortableLibrary())
            assertEquals(listOf<Any?>(99L, "etag-2"), query("SELECT checked_at, etag FROM feed_poll").single().values.toList())
            returnFromPortableLibrary()

            // Kotlin now means to replay the catalogue. The highest cursor seen would skip that.
            execute("DELETE FROM sync_meta WHERE key = 'catalogueReaderV6'")
            assertTrue(prepareForPortableLibrary())
        }
        rust(path).use {
            assertEquals("11", it.getMeta("nextSequence"))
            assertNull(it.getMeta("libraryCursor"))
        }
    }

    @Test fun `a handoff that fails partway changes nothing and can be retried`() {
        val path = directory.resolve("failed.sqlite").also(::populate)
        fun LocalDatabase.breaking(event: String, block: () -> Unit) {
            execute("CREATE TRIGGER broken BEFORE $event BEGIN SELECT RAISE(ABORT, 'disk trouble'); END")
            val before = contents()
            val schema = query("SELECT name, sql FROM sqlite_schema ORDER BY name")
            assertContains(assertFailsWith<PodListSqliteException> { block() }.message!!, "disk trouble")
            assertEquals(before, contents())
            assertEquals(schema, query("SELECT name, sql FROM sqlite_schema ORDER BY name"))
            execute("DROP TRIGGER broken")
        }
        // Both write the ownership record last.
        val last = listOf("INSERT", "UPDATE").map { "$it ON sync_meta WHEN new.key = 'portableHandoff'" }
        kotlin(path) {
            breaking(last[0]) { prepareForPortableLibrary() }
            assertEquals(9L, record(Change.SetStar("e8", true), now + 50).sequence)
            assertTrue(prepareForPortableLibrary())
        }
        rust(path).use { it.edit(Change.SetStar("e9", true), now + 60) }
        RustSqliteDriver.open(path.toString()).use { c -> c.prepare("UPDATE feed_poll SET failures = 4, checked_at = 88").use { it.step() } }
        kotlin(path) {
            for (event in listOf("UPDATE ON feed_state", last[1])) {
                breaking(event) { returnFromPortableLibrary() }
                refused { record(Change.SetStar("e10", true), now + 70) }
            }
        }
        // It is still Rust's, so Rust can carry on before the retry.
        rust(path).use { it.edit(Change.SetStar("e10", true), now + 80) }
        kotlin(path) {
            returnFromPortableLibrary()
            assertEquals(12L, record(Change.SetStar("e11", true), now + 90).sequence)
            assertEquals(4L, query("SELECT failures FROM feed_state").single()["failures"])
            assertEquals((0L..12L).toList(), outbox().map { it.sequence })
            assertSound()
        }
    }

    @Test fun `Kotlin can't write until a lent Library is returned`() {
        val path = directory.resolve("lent.sqlite").also(::populate)
        PairedServer().use { server ->
            // Kept open throughout, so its cached State is behind Rust's.
            kotlin(path) {
                loadState()
                assertTrue(prepareForPortableLibrary())
                rust(path).use { it.edit(Change.SetStar("e8", true), now + 100) }
                val before = contents()
                refused { record(Change.SetStar("e9", true), now + 101) }
                refused { sync(server) }
                refused { coalesceOutbox() }
                refused { commitPull(PullPage(50, null, emptyList()), emptyList()) }
                refused { commitPull(PullPage(50, null, emptyList()), outbox()) }
                refused { upsertLibrary(emptyList(), emptyList(), cursor = 98) }
                execute("UPDATE subscription SET unsubscribed_at = 1 WHERE id = 'history'")
                refused { DeviceLibrary(this, { _, _ -> PublisherResponse(304, "") }, { now }).refresh() }
                refused { DeviceLibrary(this, { _, _ -> PublisherResponse(503, "") }, { now }).refresh() }
                execute("UPDATE subscription SET unsubscribed_at = NULL WHERE id = 'history'")
                assertEquals(before, contents())
                assertEquals(emptyList(), server.requests.toList())

                returnFromPortableLibrary()
                assertEquals(10L, record(Change.SetStar("e9", true), now + 101).sequence)
                assertEquals(setOf("e7", "e8", "e9"), loadState().episodeStates.values.filter { it.starred }.map { it.episodeId }.toSet())
                sync(server)
                assertEquals(11, server.log.size)
            }
        }
    }

    @Test fun `ambiguous Libraries are refused unchanged`() {
        val cases = mapOf<String, Pair<String, LocalDatabase.() -> Unit>>(
            "sequence moved backwards" to ("nextSequence" to { setMeta("nextSequence", "3") }),
            "nextSequence isn't a number" to ("garbled" to { setMeta("nextSequence", "ten") }),
            "already uses sequence" to ("skipped" to { setMeta("nextSequence", "9") }),
            "catalogue cursor moved backwards" to ("stale catalogue" to { setMeta("libraryCursor", "12") }),
            "Rust's catalogue cursor" to ("lost catalogue" to { execute("DELETE FROM sync_meta WHERE key = 'libraryCursor'") }),
            "State cursor moved backwards" to ("stale State" to { setMeta("userCursor", "40") }),
            "another Device" to ("device" to { setMeta("deviceId", "someone-else") }),
            "Kotlin changed this Library" to ("kotlin sequence" to { setMeta("sequence", "20") }),
            "while it was lent" to ("kotlin feeds" to { execute("UPDATE feed_state SET checked_at = 500") }),
            "unreadable" to ("record" to { setMeta("portableHandoff", "{") }),
            "finished indexing" to ("search" to { execute("INSERT INTO episode_search_pending VALUES (1)") }),
        )
        for ((reason, case) in cases) {
            val path = directory.resolve("${case.first}.sqlite").also(::populate)
            kotlin(path) { assertTrue(prepareForPortableLibrary()) }
            rust(path).use { it.edit(Change.SetStar("e8", true), now + 100) }
            kotlin(path) {
                case.second(this)
                val before = contents()
                assertContains(refused { returnFromPortableLibrary() }, reason, message = case.first)
                assertEquals(before, contents(), case.first)
                refused { record(Change.SetStar("e9", true), now + 101) }
            }
        }

        // Rust refuses the wrong kind of edit itself, so the Library can still come back.
        for (standalone in listOf(true, false)) {
            val path = directory.resolve("wrong-mode-$standalone.sqlite").also { if (standalone) populate(it) else populateStandalone(it) }
            kotlin(path) { assertTrue(prepareForPortableLibrary()) }
            rust(path).close() // Rust's own migrations.
            val lent = kotlin(path) { contents() }
            rust(path).use { assertContains(assertFailsWith<CoreFfiException> { it.edit(Change.SetStar("e8", true), now + 100, standalone) }.toString(), "standalone or paired") }
            kotlin(path) { assertEquals(lent, contents()); returnFromPortableLibrary() }
        }
        val alone = directory.resolve("standalone-sync.sqlite").also(::populateStandalone)
        alone(alone) { assertTrue(prepareForPortableLibrary()) }
        PairedServer().use { server ->
            rust(alone).use { assertContains(assertFailsWith<CoreFfiException> { it.sync(server) }.toString(), "can't sync") }
            assertEquals(emptyList(), server.requests.toList())
        }
        alone(alone) {
            returnFromPortableLibrary()
            setMeta("userCursor", "5")
            assertContains(refused { prepareForPortableLibrary() }, "both standalone and paired")
        }

        val moving = directory.resolve("bring-over.sqlite").also(::populate)
        kotlin(moving) {
            setMeta("bringOverPending", "true")
            assertContains(refused { prepareForPortableLibrary() }, "bring-over")
            record(Change.SetStar("e9", true), now + 101)
        }
    }

    /** Everything `CoreLibrary` can be asked to save. */
    private fun writes(server: PairedServer, undo: List<CoreEdit>): Map<String, (CoreLibrary) -> Unit> = mapOf(
        "edit" to { it.edit(Change.SetStar("e8", true), now + 100) },
        "batch" to { it.recordEdits(device, undo, now + 101, false) },
        "undo" to { it.undoEdits(device, undo, now + 101, false) },
        "State" to { it.saveStateJson(it.loadStateJson()) },
        "cursor" to { it.setMeta("libraryCursor", "500") },
        "forgotten" to { it.deleteMeta("formDraft:add-podcast") },
        "download" to { it.recordDownload("e8", true, 7, now) },
        "deleted download" to { it.deleteDownload("e2") },
        "sync" to { it.sync(server) },
        "feeds" to { it.refreshDueStandaloneFeeds() },
        "refresh one feed" to { it.refreshStandaloneFeed("science", true) },
        "unsubscribe" to { it.unsubscribeStandaloneFeed("science") },
        "subscribe" to { it.subscribeStandaloneFeedJson("${server.origin}/feed") },
    )
    private fun late(block: () -> Unit) = assertContains(assertFailsWith<CoreFfiException> { block() }.toString(), "changed hands")

    @Test fun `an older CoreLibrary can't change a Library that was returned, or lent again`() {
        val path = directory.resolve("late-rust.sqlite").also(::populate)
        kotlin(path) { assertTrue(prepareForPortableLibrary()) }
        PairedServer().use { server -> rust(path).use { first -> kotlin(path) {
            val star = CoreEdit(ProtocolJson.encodeToString<Change>(Change.SetStar("e8", true)))
            val undo = first.recordEdits(device, listOf(star), now + 100, false)
            assertTrue(undo.isNotEmpty())
            fun refusedEverywhere(library: CoreLibrary) {
                val before = contents()
                for ((name, write) in writes(server, undo)) { late { write(library) }; assertEquals(before, contents(), name) }
                assertEquals(emptyList(), server.requests.toList(), "It no longer has anything to send or fetch")
            }
            returnFromPortableLibrary()
            refusedEverywhere(first)
            assertEquals(true, first.state().episodeStates["e8"]?.starred)

            // Kotlin carries on, and the next loan is no more the first one's than Kotlin's.
            assertEquals(10L, record(Change.SetStar("e9", true), now + 101).sequence)
            assertTrue(prepareForPortableLibrary())
            refusedEverywhere(first)
            rust(path).use { second ->
                second.edit(Change.SetStar("e10", true), now + 102)
                refusedEverywhere(first)
                second.sync(server)
                assertEquals((0L..11L).toList(), server.log.map { it.second }.filter { it.deviceId == device }.map { it.sequence })
                returnFromPortableLibrary()
                // With nothing in between, only the generation tells this loan from the last.
                assertTrue(prepareForPortableLibrary())
                server.requests.clear()
                refusedEverywhere(second)
            }
            returnFromPortableLibrary()
            assertEquals(12L, record(Change.SetStar("e11", true), now + 103).sequence)
            assertSound()
        } } }
    }

    @Test fun `a sync that answers after the return changes nothing`() {
        for ((late, again) in listOf("POST /api/sync/push" to false, "GET /api/sync/pull" to false, "GET /api/sync/pull" to true,
            "GET /api/library/changes?since=97" to true, "GET /api/library/changes?since=98" to false)) {
            val path = directory.resolve("late-sync-$again-${late.filter { it.isLetterOrDigit() }}.sqlite").also(::populate)
            kotlin(path) { assertTrue(prepareForPortableLibrary()) }
            PairedServer(catalogueCursor = 99).use { server ->
                server.accept(Operation("remote", "another-device", 1, now + 90, Change.SetStar("e12", true)))
                for (cursor in 98L..99L) server.pages += LibraryPage(cursor, emptyList(), listOf(episode("late-$cursor", "science", "Late $cursor", cursor)), cursor < 99)
                lateinit var returned: Map<String, List<Row>>
                server.before = { if (it.startsWith(late)) {
                    server.before = null
                    returned = kotlin(path) { returnFromPortableLibrary(); if (again) assertTrue(prepareForPortableLibrary()); contents() }
                } }
                rust(path).use { late { it.sync(server) } }
                kotlin(path) {
                    assertEquals(returned, contents(), late)
                    if (again) returnFromPortableLibrary()
                    // The server may have the queue already. Sending it again must not count it twice.
                    record(Change.SetStar("e9", true), now + 101)
                    sync(server)
                    assertEquals((0L..9L).toList(), server.log.map { it.second }.filter { it.deviceId == device }.map { it.sequence })
                    assertEquals(listOf("late-99", "late-98"), find("late"))
                    assertEquals("99", getMeta("catalogueCursor"))
                    assertEquals(true, loadState().episodeStates["e12"]?.starred)
                    assertSound()
                }
            }
        }
    }

    @Test fun `a feed that answers after the return changes nothing`() {
        for ((status, again) in listOf(200 to false, 200 to true, 304 to true, 503 to false)) {
            val path = directory.resolve("late-feed-$again-$status.sqlite").also(::populateStandalone)
            val asked = CopyOnWriteArrayList<String>()
            lateinit var returned: Map<String, List<Row>>
            val publisher = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
            publisher.createContext("/") { exchange ->
                if (asked.isEmpty()) returned = alone(path) { returnFromPortableLibrary(); if (again) assertTrue(prepareForPortableLibrary()); contents() }
                asked += exchange.requestURI.path
                val body = if (status != 200) null else
                    "<rss version=\"2.0\"><channel><title>Changed</title><item><guid>c1</guid><title>Fresh</title><enclosure url=\"https://example.test/c1.mp3\" type=\"audio/mpeg\"/></item></channel></rss>".toByteArray()
                exchange.responseHeaders.add("ETag", "late")
                exchange.sendResponseHeaders(status, body?.size?.toLong() ?: -1)
                exchange.responseBody.use { if (body != null) it.write(body) }
            }
            publisher.start()
            try {
                alone(path) {
                    // More feeds than are asked at once.
                    upsertLibrary((1..6).map { subscription("more-$it", "More $it") }, emptyList())
                    execute("UPDATE subscription SET feed_url = 'http://127.0.0.1:${publisher.address.port}/' || id")
                    execute("INSERT INTO feed_state VALUES ('science', 'etag-1', 'yesterday', 77, 2, 'Timed out')")
                    assertTrue(prepareForPortableLibrary())
                }
                rust(path).use { late { it.refreshDueStandaloneFeeds() } }
                // Five are asked at a time. None starts once the Library is gone.
                assertTrue(asked.size in 1..5, "It should stop asking once the Library is gone, but asked ${asked.size}")
                alone(path) {
                    assertEquals(returned, contents(), "$status")
                    if (again) returnFromPortableLibrary()
                    assertEquals(listOf<Any?>("etag-1", 77L, 2L, "Timed out"), query("SELECT etag, checked_at, failures, last_error FROM feed_state").single().values.toList())
                    assertEquals(emptyList(), find("fresh"))
                    assertEquals(5L, record(Change.SetStar("e1", true), now + 50).sequence)
                    assertSound()
                }
            } finally { publisher.stop(0) }
        }
    }

    // Rust refuses to do this now, but a build from before it checked would have.
    @Test fun `an edit an older Rust build makes after the return stops both sides`() {
        val path = directory.resolve("late-older-rust.sqlite").also(::populate)
        kotlin(path) {
            assertTrue(prepareForPortableLibrary()); returnFromPortableLibrary()
            setMeta("nextSequence", "10")
            val before = contents()
            assertContains(refused { record(Change.SetStar("e9", true), now + 101) }, "after it was taken back")
            assertContains(refused { prepareForPortableLibrary() }, "while Kotlin owned it")
            assertEquals(before, contents())
        }
    }

    @Test fun `a standalone Library Rust only read or polled can be returned`() {
        val path = directory.resolve("standalone-unedited.sqlite")
        LocalDatabase(path.toString(), standalone = true).use { db ->
            db.setMeta("deviceId", device); db.ensureState(); db.initializeStandalone()
            db.upsertLibrary(listOf(subscription("science", "Science")), listOf(episode("e1", "science", "One", 1)))
            db.record(Change.SetStar("e1", true), now, "local-star")
            assertTrue(db.prepareForPortableLibrary())
        }
        rust(path).use { assertEquals(true, it.state().episodeStates["e1"]?.starred) }
        LocalDatabase(path.toString(), standalone = true).use { db ->
            db.returnFromPortableLibrary()
            assertEquals(1L, db.record(Change.SetStar("e1", false), now + 1).sequence)
            assertEquals(2, db.query("SELECT * FROM local_operation").size)
        }
    }

    @Test fun `Kotlin creates the feed table as Rust does`() {
        fun table(path: Path) = kotlin(path) {
            (query("SELECT sql FROM sqlite_schema WHERE name = 'feed_poll'").single()["sql"] as String).replace(Regex("\\s+"), " ")
        }
        val rustPath = directory.resolve("rust-feeds.sqlite")
        rust(rustPath).close()
        // Rust's own file already has the trigger names, so read it without opening it as Kotlin.
        val expected = RustSqliteDriver.open(rustPath.toString()).use { c ->
            c.prepare("SELECT sql FROM sqlite_schema WHERE name = 'feed_poll'").use { it.step(); it.getText(0) }
        }.replace(Regex("\\s+"), " ")
        val path = directory.resolve("kotlin-feeds.sqlite").also(::populate)
        kotlin(path) { assertTrue(prepareForPortableLibrary()) }
        assertEquals(expected, table(path))
    }
}
