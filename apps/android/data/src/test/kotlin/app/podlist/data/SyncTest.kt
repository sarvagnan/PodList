package app.podlist.data

import app.podlist.domain.*
import java.io.IOException
import java.nio.file.Files
import java.nio.file.Path
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.*
import org.junit.jupiter.api.Test
import kotlin.test.*

class SyncTest {
    @Test fun `audio choices survive restart and only sync to a compatible server`() {
        val file = Files.createTempFile("audio-settings", ".sqlite")
        try {
            val defaults = Change.SetAudioSettings(null, AudioChoices(TrimSilence.Balanced, true, EnhanceSpeech.Light, true))
            val local = Change.SetAudioSettings("show", AudioChoices(TrimSilence.Off, false, monoAudio = false))
            LocalDatabase(file.toString()).use { db ->
                db.ensureState()
                db.setMeta("registered", "true")
                db.setMeta("serverProtocolVersion", "11")
                assertFailsWith<IllegalArgumentException> { db.record(defaults, 1) }
                assertNull(db.loadState().audioSettings)
                db.setMeta("serverProtocolVersion", "12")
                db.record(defaults, 2)
                db.record(local, 3)
                db.record(Change.SetPlaybackSettings(PlaybackSettings(1.2, 10.0, 5.0, true)), 4)
            }
            LocalDatabase(file.toString()).use { db ->
                val state = db.loadState()
                val audio = assertNotNull(state.audioSettings)
                val boost = state.playbackSettings.volumeBoost
                assertEquals(ResolvedAudio(TrimSilence.Off, false, EnhanceSpeech.Light, false, true), audio.resolve("show", boost))
                assertEquals(ResolvedAudio(TrimSilence.Balanced, true, EnhanceSpeech.Light, true, false), audio.resolve("other", boost))
                val reset = local.copy(settings = AudioChoices())
                assertEquals(listOf(local), EditUndo.inverse(state, reset, 5))
                db.record(reset, 5)
                assertEquals(audio.resolve("other", boost), db.loadState().audioSettings?.resolve("show", boost))
            }
        } finally {
            Files.deleteIfExists(file)
        }
    }

    @Test fun `failed health probe keeps offline feed edits and undo but a verified downgrade blocks them`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.setMeta("registered", "true")
            val change = Change.SetFeedRefreshInterval(60)
            assertFailsWith<IllegalArgumentException> { db.record(change, 1) }
            var version: Int? = 8
            val sync = SyncClient(db, SyncTransport { _, path, _ ->
                if (path.startsWith("/api/library/changes")) return@SyncTransport """{"cursor":0,"subscriptions":[],"episodes":[],"more":false}"""
                assertEquals("/api/health", path)
                if (version == null) {
                    assertEquals("8", db.getMeta("serverProtocolVersion"))
                    throw IOException("offline")
                }
                """{"status":"ok","protocolVersion":$version}"""
            })
            sync.health()
            version = null
            assertFailsWith<IOException> { sync.health() }
            val initial = db.loadState()
            val undo = db.reversibleEdit(listOf(change), 2)
            assertEquals(60L, FeedPolling.minutesOf(db.loadState()))
            db.reversibleEdit(undo, 3)
            assertEquals(FeedPolling.minutesOf(initial), FeedPolling.minutesOf(db.loadState()))
            version = 7
            val pending = db.outbox()
            assertTrue(pending.isNotEmpty())
            assertFailsWith<SyncCompatibilityFailure> { sync.sync() }
            assertFailsWith<UnsupportedServerChange> { db.reversibleEdit(listOf(change), 4) }
            assertEquals(pending, db.outbox())
        }
    }

    @Test fun sharedCatalogueReplayOnUpgrade() {
        val file = Path.of(System.getProperty("podlist.protocol"), "migrations.json")
        val fixture = ProtocolJson.parseToJsonElement(Files.readString(file)).jsonObject.getValue("catalogueReplay").jsonObject
        val initial = fixture.getValue("initial").jsonObject
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.setMeta("registered", "true")
            db.setMeta("catalogueCursor", initial.getValue("catalogueCursor").toString())
            db.upsertLibrary(initial.getValue("subscriptions").let { ProtocolJson.decodeFromJsonElement<List<Subscription>>(it) },
                initial.getValue("episodes").let { ProtocolJson.decodeFromJsonElement<List<Episode>>(it) })
            for (element in fixture.getValue("steps").jsonArray) {
                val step = element.jsonObject
                val page = step.getValue("page").jsonObject
                SyncClient(db, SyncTransport { _, path, _ ->
                    if (path == "/api/sync/pull?since=0") ProtocolJson.encodeToString(PullPage(0, State.initial(), emptyList()))
                    else {
                        assertEquals("/api/library/changes?since=" + step.getValue("since"), path)
                        page.toString()
                    }
                }).sync()
                val expected = step.getValue("expected").jsonObject
                assertEquals(expected.getValue("podcast").jsonPrimitive.contentOrNull, db.query("SELECT website_url FROM subscription").single()["website_url"])
                assertEquals(expected.getValue("episode").jsonPrimitive.contentOrNull, db.query("SELECT website_url FROM episode").single()["website_url"])
                assertEquals(page.getValue("cursor").toString(), db.getMeta("catalogueCursor"))
            }
        }
    }

    @Test fun `new operations and typed refusals latch sync until manual retry without losing edits`() {
        for (kind in listOf("Unknown", "UpdateRequired", "UnsupportedOperation")) LocalDatabase(":memory:").use { db ->
            db.ensureState(); db.setMeta("registered", "true"); db.setMeta("userCursor", "1")
            val pending = db.record(Change.SetStar("local", true), 1)
            var requests = 0
            var fail = true
            val sync = SyncClient(db, SyncTransport { _, path, _ ->
                requests++
                when {
                    path == "/api/sync/push" -> """{"cursor":2,"accepted":1}"""
                    path.startsWith("/api/sync/pull") && fail -> {
                        if (kind != "Unknown") throw SyncCompatibilityFailure(kind, minimumProtocolVersion = 6, serverProtocolVersion = 4)
                        """{"cursor":3,"snapshot":null,"operations":[{"id":"future","deviceId":"other","sequence":1,"recordedAt":1,"change":{"_tag":"FutureOperation"}}]}"""
                    }
                    path.startsWith("/api/sync/pull") -> ProtocolJson.encodeToString(PullPage(3, StateRules.apply(State.initial(), pending.change, 1), emptyList()))
                    else -> """{"cursor":0,"subscriptions":[],"episodes":[],"more":false}"""
                }
            })
            assertFailsWith<SyncCompatibilityFailure> { sync.sync() }
            val stoppedAt = requests
            db.record(Change.SetStar("another", true), 2)
            repeat(3) { assertFailsWith<SyncCompatibilityFailure> { sync.sync() } }
            assertEquals(stoppedAt, requests)
            assertEquals("1", db.getMeta("userCursor")); assertEquals(2, db.outbox().size)
            assertTrue(db.loadState().episodeStates["another"]?.starred == true)
            fail = false; sync.retry(); sync.sync()
            assertTrue(db.outbox().isEmpty()); assertEquals("3", db.getMeta("userCursor"))
        }
    }

    @Test fun `production refresh learns versions and paused refresh never probes health`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState(); db.setMeta("registered", "true")
            var requests = 0
            var fail = false
            val sync = SyncClient(db, SyncTransport { _, path, _ ->
                requests++
                when {
                    path == "/api/health" -> """{"status":"ok","protocolVersion":5}"""
                    path.startsWith("/api/sync/pull") && fail -> throw SyncCompatibilityFailure("UpdateRequired", minimumProtocolVersion = 6)
                    path.startsWith("/api/sync/pull") -> ProtocolJson.encodeToString(PullPage(1, State.initial(), emptyList()))
                    else -> """{"cursor":0,"subscriptions":[],"episodes":[],"more":false}"""
                }
            })
            sync.sync(refreshHealth = true)
            assertEquals("5", db.getMeta("serverProtocolVersion"))
            fail = true
            assertFailsWith<SyncCompatibilityFailure> { sync.sync(refreshHealth = true) }
            val stopped = requests
            assertFailsWith<SyncCompatibilityFailure> { sync.sync(refreshHealth = true) }
            assertEquals(stopped, requests)
        }
    }

    @Test fun `version gates prevent partial local batches and pushes to older servers`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState(); db.setMeta("registered", "true")
            assertFails { db.recordAll(listOf(Change.SetStar("a", true), Change.PurgePlaylist("p")), 1) }
            assertTrue(db.outbox().isEmpty()); assertTrue(db.loadState().episodeStates.isEmpty())
            db.setMeta("serverProtocolVersion", "5")
            db.record(Change.PurgePlaylist("p"), 1)
            val paths = mutableListOf<String>()
            val sync = SyncClient(db, SyncTransport { _, path, _ ->
                paths += path
                if (path == "/api/health") """{"status":"ok","protocolVersion":4}"""
                else """{"cursor":0,"subscriptions":[],"episodes":[],"more":false}"""
            })
            assertFailsWith<SyncCompatibilityFailure> { sync.sync() }
            assertFalse(paths.contains("/api/sync/push")); assertEquals(1, db.outbox().size)
        }
    }

    @Test fun `offline is exposed before independently attempting Library sync`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.setMeta("registered", "true")
            var reported = false
            val sync = SyncClient(db, SyncTransport { _, path, _ ->
                if (path.startsWith("/api/sync")) throw java.io.IOException("offline")
                assertTrue(reported, "Library must not delay the offline indication")
                """{"cursor":1,"subscriptions":[],"episodes":[],"more":false}"""
            }, onFailure = { reported = true })
            assertFailsWith<java.io.IOException> { sync.sync() }
            assertTrue(reported)
        }
    }

    @Test
    fun `registration retries with the same durable Device before any sync requests`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            val requests = mutableListOf<String>()
            val registrations = mutableListOf<String>()
            var offline = true
            val transport = SyncTransport { method, path, body ->
                requests += "$method $path"
                when (path) {
                    "/api/devices" -> { registrations += body!!; if (offline) error("offline"); body }
                    "/api/sync/pull?since=0" -> ProtocolJson.encodeToString(PullPage(2, State.initial(), emptyList()))
                    else -> """{"cursor":9,"subscriptions":[],"episodes":[],"more":false}"""
                }
            }
            val sync = SyncClient(db, transport)
            assertFails { sync.sync() }
            assertNull(db.getMeta("registered"))
            assertFalse(requests.any { it.contains("sync/") })
            offline = false
            sync.sync()
            assertEquals(registrations[0], registrations[1])
            assertEquals(DeviceKind.Android, ProtocolJson.decodeFromString<Device>(registrations[1]).kind)
            assertEquals("2", db.getMeta("userCursor"))
            assertEquals("9", db.getMeta("catalogueCursor"))
        }
    }

    @Test
    fun `Library sync proceeds independently when State pull fails`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            val sync = SyncClient(db, SyncTransport { _, path, body -> when {
                path == "/api/devices" -> body!!
                path.startsWith("/api/sync/pull") -> error("State unavailable")
                else -> """{"cursor":18,"subscriptions":[],"episodes":[],"more":false}"""
            } })
            assertFails { sync.sync() }
            assertEquals("18", db.getMeta("catalogueCursor"))
            assertNull(db.getMeta("userCursor"))
        }
    }

    @Test
    fun `lost push response retries exact operations and keeps edits recorded during pull`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            val first = db.record(Change.SetStar("a", true), 1, "first")
            val pushes = mutableListOf<String>()
            var loseResponse = true
            var second: Operation? = null
            val sync = SyncClient(db, SyncTransport { _, path, body -> when {
                path == "/api/devices" -> body!!
                path == "/api/sync/push" -> {
                    pushes += body!!
                    if (loseResponse) error("response lost after acceptance")
                    """{"cursor":999,"accepted":0}"""
                }
                path == "/api/sync/pull?since=0" -> {
                    second = db.record(Change.SetStar("b", true), 2, "second")
                    ProtocolJson.encodeToString(PullPage(8, StateRules.apply(State.initial(), first.change, 1), emptyList()))
                }
                else -> """{"cursor":0,"subscriptions":[],"episodes":[],"more":false}"""
            } })
            assertFails { sync.sync() }
            assertEquals(listOf(first), db.outbox())
            assertNull(db.getMeta("userCursor"))
            loseResponse = false
            sync.sync()
            assertEquals(pushes[0], pushes[1])
            assertEquals(listOf(second), db.outbox())
            assertEquals("8", db.getMeta("userCursor"))
            assertTrue(db.loadState().episodeStates.getValue("b").starred)
            assertFalse(db.confirmedState()!!.episodeStates.containsKey("b"))
        }
    }

    @Test
    fun `Episodes that arrive a page before their Subscription wait for it`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            val subscription = Subscription("s", "https://example.test/feed", "Podcast", null, null, null, 0, 5, null, PlaybackSettingsOverride())
            val episode = Episode("e", "s", "guid", "Episode", "", 1, 60.0, "https://example.test/audio", null, emptyList(), null)
            var failLastPage = true
            val requests = mutableListOf<String>()
            val transport = SyncTransport { _, route, body ->
                requests += route
                when (route) {
                    "/api/devices" -> body!!
                    "/api/sync/pull?since=0" -> ProtocolJson.encodeToString(PullPage(5, State.initial(), emptyList()))
                    "/api/sync/pull?since=5" -> ProtocolJson.encodeToString(PullPage(5, null, emptyList()))
                    "/api/library/changes?since=0" -> ProtocolJson.encodeToString(LibraryPage(17, emptyList(), listOf(episode), true))
                    "/api/library/changes?since=17" -> {
                        if (failLastPage) throw java.io.IOException("offline")
                        ProtocolJson.encodeToString(LibraryPage(18, listOf(subscription), emptyList(), false))
                    }
                    else -> error(route)
                }
            }

            runCatching { SyncClient(db, transport).sync() }
            assertEquals(null, db.getMeta("catalogueCursor"))
            assertEquals(0, db.query("SELECT id FROM episode").size)

            failLastPage = false
            SyncClient(db, transport).sync()
            assertEquals("18", db.getMeta("catalogueCursor"))
            assertEquals(1, db.query("SELECT id FROM episode").size)
            assertEquals(2, requests.count { it == "/api/library/changes?since=0" })
        }
    }

    @Test
    fun `Library page with a referenced Subscription commits before the later Unsubscribe page`() {
        val fixture = Path.of(System.getProperty("podlist.protocol"), "catalogue-pages.json")
        val document = ProtocolJson.parseToJsonElement(Files.readString(fixture)).jsonObject
        assertEquals(SyncProtocol.Version, document.getValue("protocolVersion").jsonPrimitive.int)
        val pages = document.getValue("pages").jsonArray
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            var failLastPage = true
            val requests = mutableListOf<String>()
            val transport = SyncTransport { _, route, body ->
                requests += route
                when (route) {
                    "/api/devices" -> body!!
                    "/api/sync/pull?since=0" -> ProtocolJson.encodeToString(PullPage(5, State.initial(), emptyList()))
                    "/api/sync/pull?since=5" -> ProtocolJson.encodeToString(PullPage(5, null, emptyList()))
                    "/api/library/changes?since=0" -> pages[0].toString()
                    "/api/library/changes?since=17" -> {
                        if (failLastPage) throw IOException("offline")
                        pages[1].toString()
                    }
                    else -> error(route)
                }
            }

            assertFailsWith<IOException> { SyncClient(db, transport).sync() }
            assertEquals("17", db.getMeta("catalogueCursor"))
            val row = db.query("SELECT e.id, s.unsubscribed_at, s.website_url FROM episode e JOIN subscription s ON s.id = e.subscription_id").single()
            assertEquals("e", row["id"])
            assertEquals(5L, row["unsubscribed_at"])
            assertEquals("https://example.test/podcast", row["website_url"])

            failLastPage = false
            requests.clear()
            SyncClient(db, transport).sync()
            assertEquals(listOf("/api/sync/pull?since=5", "/api/library/changes?since=17"), requests)
            assertEquals("18", db.getMeta("catalogueCursor"))
            assertEquals(listOf("e"), db.query("SELECT id FROM episode").map { it["id"] })
        }
    }

    @Test
    fun `restart after partial Library pages resumes the returned cursor and retains State commit`() {
        val path = java.nio.file.Files.createTempFile("sync-restart", ".sqlite")
        val subscription = Subscription("s", "https://example.test/feed", "Podcast", null, null, null, 0, null, null, PlaybackSettingsOverride())
        val episode = Episode("e", "s", "guid", "Episode", "", 1, 60.0, "https://example.test/audio", null, emptyList(), null)
        var failPage = true
        val requests = mutableListOf<String>()
        val transport = SyncTransport { _, route, body ->
            requests += route
            when (route) {
                "/api/devices" -> body!!
                "/api/sync/pull?since=0" -> ProtocolJson.encodeToString(PullPage(5, State.initial(), emptyList()))
                "/api/sync/pull?since=5" -> ProtocolJson.encodeToString(PullPage(5, null, emptyList()))
                "/api/library/changes?since=0" -> ProtocolJson.encodeToString(LibraryPage(17, listOf(subscription), emptyList(), true))
                "/api/library/changes?since=17" -> {
                    if (failPage) error("offline on second page")
                    ProtocolJson.encodeToString(LibraryPage(44, emptyList(), listOf(episode), false))
                }
                else -> error(route)
            }
        }
        try {
            val id: String
            LocalDatabase(path.toString()).use { db ->
                db.ensureState()
                assertFails { SyncClient(db, transport).sync() }
                id = db.installation().id
                assertEquals("5", db.getMeta("userCursor"))
                assertEquals("17", db.getMeta("catalogueCursor"))
            }
            failPage = false
            requests.clear()
            LocalDatabase(path.toString()).use { db ->
                SyncClient(db, transport).sync()
                assertEquals(id, db.installation().id)
                assertEquals(listOf("/api/sync/pull?since=5", "/api/library/changes?since=17"), requests)
                assertEquals("44", db.getMeta("catalogueCursor"))
                assertEquals(listOf("e"), db.evaluate(View("v", "All", ViewFilter(), ViewSort.PublishedDesc, null), 10).map { it["id"] })
            }
        } finally { java.nio.file.Files.deleteIfExists(path) }
    }

    @Test
    fun `duplicate operation delivery is deduplicated across restarts without losing Listening amounts`() {
        val path = java.nio.file.Files.createTempFile("sync-dedup", ".sqlite")
        val operation = Operation("listen", "other", 0, 1, Change.RecordListening(listOf(ListeningAmount("2026-11-09", "s", 12.0))))
        try {
            repeat(2) { run ->
                LocalDatabase(path.toString()).use { db ->
                    db.ensureState()
                    db.setMeta("registered", "true")
                    SyncClient(db, SyncTransport { _, route, _ -> when {
                        route.startsWith("/api/sync/pull") -> ProtocolJson.encodeToString(PullPage((run + 1).toLong(), null, listOf(operation, operation)))
                        else -> """{"cursor":0,"subscriptions":[],"episodes":[],"more":false}"""
                    } }).sync()
                    assertEquals(12.0, db.loadState().listeningLog!!.getValue("2026-11-09").getValue("s"))
                }
            }
        } finally { java.nio.file.Files.deleteIfExists(path) }
    }

    @Test
    fun `failed pull never acknowledges an accepted outbox snapshot`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            val edit = db.record(Change.SetStar("e", true), 1, "edit")
            SyncClient(db, SyncTransport { _, route, body -> when {
                route == "/api/devices" -> body!!
                route == "/api/sync/push" -> """{"cursor":9,"accepted":1}"""
                route.startsWith("/api/sync/pull") -> error("pull failed")
                else -> """{"cursor":0,"subscriptions":[],"episodes":[],"more":false}"""
            } }).let { assertFails { it.sync() } }
            assertEquals(listOf(edit), db.outbox())
            assertNull(db.getMeta("userCursor"))
            assertTrue(db.loadState().episodeStates.getValue("e").starred)
        }
    }

    @Test
    fun `outbox coalesces consecutive ReportPosition and RecordListening without reordering across other edits`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.setMeta("registered", "true")
            db.setMeta("serverProtocolVersion", "8")
            db.record(Change.AddEntry(DefaultPlaylistId, "e1", Placement.Last), 100, "add1")
            db.record(Change.AddEntry(DefaultPlaylistId, "e2", Placement.Last), 101, "add2")
            // 3 consecutive ReportPosition ops for (default, e1)
            db.record(Change.ReportPosition(DefaultPlaylistId, "e1", 15.0, 15_000, listOf(ListeningAmount("2026-12-09", "s1", 15.0))), 15_000, "rp1")
            db.record(Change.ReportPosition(DefaultPlaylistId, "e1", 30.0, 30_000, listOf(ListeningAmount("2026-12-09", "s1", 15.0))), 30_000, "rp2")
            db.record(Change.ReportPosition(DefaultPlaylistId, "e1", 45.0, 45_000, listOf(ListeningAmount("2026-12-09", "s1", 10.0), ListeningAmount("2026-12-10", "s1", 5.0))), 45_000, "rp3")
            // Barrier: different episode
            db.record(Change.ReportPosition(DefaultPlaylistId, "e2", 10.0, 50_000, listOf(ListeningAmount("2026-12-09", "s2", 10.0))), 50_000, "rp-e2")
            // Barrier: another op type before more ReportPosition for e1
            db.record(Change.SetStar("e1", true), 51_000, "star")
            db.record(Change.ReportPosition(DefaultPlaylistId, "e1", 60.0, 60_000, listOf(ListeningAmount("2026-12-10", "s1", 15.0))), 60_000, "rp4")
            // 2 consecutive RecordListening ops
            db.record(Change.RecordListening(listOf(ListeningAmount("2026-12-10", "s1", 5.0))), 65_000, "rl1")
            db.record(Change.RecordListening(listOf(ListeningAmount("2026-12-10", "s1", 7.0), ListeningAmount("2026-12-10", "s2", 3.0))), 70_000, "rl2")

            var pushedOps = emptyList<Operation>()
            var lateEdit: Operation? = null
            val sync = SyncClient(db, SyncTransport { _, path, body ->
                when {
                    path == "/api/sync/push" -> {
                        pushedOps = ProtocolJson.parseToJsonElement(body!!).jsonObject.getValue("operations")
                            .let { ProtocolJson.decodeFromJsonElement(it) }
                        """{"cursor":10,"accepted":${pushedOps.size}}"""
                    }
                    path.startsWith("/api/sync/pull") -> {
                        lateEdit = db.record(Change.SetStar("e2", true), 80_000, "late")
                        val replayed = StateRules.replay(State.initial(), pushedOps).state
                        ProtocolJson.encodeToString(PullPage(10, replayed, emptyList()))
                    }
                    else -> """{"cursor":0,"subscriptions":[],"episodes":[],"more":false}"""
                }
            })
            sync.sync()

            // Keep rp1's Timeline point and rp3's current position, in order with the barriers.
            assertEquals(listOf("add1", "add2", "rp1", "rp3", "rp-e2", "star", "rp4", "rl2"), pushedOps.map { it.id })
            val mergedPos = pushedOps[2].change as Change.ReportPosition
            assertEquals(15.0, mergedPos.position)
            assertEquals(15_000L, mergedPos.listenedAt)
            assertEquals(listOf(ListeningAmount("2026-12-09", "s1", 30.0)), mergedPos.listening)
            val mergedListen = pushedOps.last().change as Change.RecordListening
            assertEquals(
                listOf(ListeningAmount("2026-12-10", "s1", 12.0), ListeningAmount("2026-12-10", "s2", 3.0)),
                mergedListen.amounts
            )
            // Acknowledged coalesced rows are deleted; only the edit recorded during pull remains.
            assertEquals(listOf(lateEdit), db.outbox())
            val confirmed = checkNotNull(db.confirmedState())
            assertEquals(40.0, confirmed.listeningLog!!.getValue("2026-12-09").getValue("s1"))
            assertEquals(32.0, confirmed.listeningLog!!.getValue("2026-12-10").getValue("s1"))
            assertEquals(10.0, confirmed.listeningLog!!.getValue("2026-12-09").getValue("s2"))
            assertEquals(3.0, confirmed.listeningLog!!.getValue("2026-12-10").getValue("s2"))
        }
    }

    @Test
    fun `an hour of unsent position reports preserves one point per minute and all listening`() {
        for (intervals in listOf(listOf(15_000L), listOf(15_200L), listOf(14_800L, 15_450L, 15_500L, 15_120L))) {
            LocalDatabase(":memory:").use { db ->
                db.ensureState()
                val day = "2026-12-09"
                db.record(Change.AddEntry(DefaultPlaylistId, "e1", Placement.Last), 0, "add")
                var time = 0L
                var tick = 0
                while (time < 3_600_000) {
                    val interval = minOf(intervals[tick % intervals.size], 3_600_000 - time)
                    time += interval
                    db.record(Change.ReportPosition(DefaultPlaylistId, "e1", time / 1_000.0, time,
                        listOf(ListeningAmount(day, "s1", interval / 1_000.0))), time, "rp${tick++}")
                }

                val original = db.outbox()
                val coalesced = db.coalesceOutbox()
                val unmerged = StateRules.replay(State.initial(), original).state
                val replayed = StateRules.replay(State.initial(), coalesced).state
                val timeline = replayed.playlists.single().timeline
                assertEquals(unmerged.playlists.single().timeline, timeline, "intervals=$intervals")
                assertEquals(unmerged.playlists.single().entries, replayed.playlists.single().entries)
                assertEquals(3_600.0, replayed.listeningLog!!.getValue(day).getValue("s1"), 1e-8)
                assertTrue(timeline.size in 58..60, "intervals=$intervals, points=${timeline.size}")
                // The last report updates the resume position after the final Timeline point.
                assertEquals(timeline.size + 1, coalesced.size - 1)
                val keptIds = coalesced.map { it.id }.toSet()
                assertEquals(original.filter { it.id in keptIds }.map { it.id to it.sequence },
                    coalesced.map { it.id to it.sequence })
                assertEquals(coalesced, db.coalesceOutbox())
            }
        }
    }

    @Test
    fun `outbox Timeline spacing includes confirmed points and the attempted prefix`() {
        LocalDatabase(":memory:").use { db ->
            val base = StateRules.apply(State.initial(), Change.AddEntry(DefaultPlaylistId, "e1", Placement.Last), 0)
            val confirmed = StateRules.apply(base, Change.ReportPosition(DefaultPlaylistId, "e1", 15.0, 15_000), 15_000)
            db.saveState(confirmed)
            db.saveConfirmed(confirmed, 1)
            fun report(at: Long) = db.record(Change.ReportPosition(DefaultPlaylistId, "e1", at / 1_000.0, at), at, "rp$at")
            val attempted = report(30_000)
            db.markOutboxPushAttempted(attempted.id)
            listOf(45_000L, 60_000L, 75_000L, 90_000L).forEach { report(it) }

            val original = db.outbox()
            val coalesced = db.coalesceOutbox()
            assertEquals(listOf("rp30000", "rp75000", "rp90000"), coalesced.map { it.id })
            assertEquals(attempted, coalesced.first())
            assertEquals(StateRules.replay(confirmed, original).state, StateRules.replay(confirmed, coalesced).state)
        }
    }

    @Test
    fun `lost push response never re-coalesces in-flight ReportPosition with later edits`() {
        // This exercises retry on the same client. The file-backed test below guards persistence.
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.setMeta("registered", "true")
            db.record(Change.ReportPosition(DefaultPlaylistId, "e1", 15.0, 15_000, listOf(ListeningAmount("2026-12-09", "s1", 15.0))), 15_000, "rp1")
            db.record(Change.ReportPosition(DefaultPlaylistId, "e1", 30.0, 30_000, listOf(ListeningAmount("2026-12-09", "s1", 15.0))), 30_000, "rp2")
            val batches = mutableListOf<List<Operation>>()
            var failFirst = true
            val sync = SyncClient(db, SyncTransport { _, path, body ->
                when {
                    path == "/api/sync/push" -> {
                        val ops: List<Operation> = ProtocolJson.parseToJsonElement(body!!).jsonObject.getValue("operations")
                            .let { ProtocolJson.decodeFromJsonElement(it) }
                        batches += ops
                        if (failFirst) {
                            failFirst = false
                            throw IOException("response lost after server accepted")
                        }
                        """{"cursor":5,"accepted":${ops.size}}"""
                    }
                    path.startsWith("/api/sync/pull") -> ProtocolJson.encodeToString(PullPage(5, State.initial(), emptyList()))
                    else -> """{"cursor":0,"subscriptions":[],"episodes":[],"more":false}"""
                }
            })
            assertFailsWith<IOException> { sync.sync() }
            // Record two new periodic ticks before retry.
            db.record(Change.ReportPosition(DefaultPlaylistId, "e1", 45.0, 45_000, listOf(ListeningAmount("2026-12-09", "s1", 15.0))), 45_000, "rp3")
            db.record(Change.ReportPosition(DefaultPlaylistId, "e1", 60.0, 59_000, listOf(ListeningAmount("2026-12-09", "s1", 15.0))), 59_000, "rp4")
            sync.sync()

            assertEquals(2, batches.size)
            // First attempt coalesced rp1+rp2 into rp2 (30s).
            assertEquals(listOf("rp2"), batches[0].map { it.id })
            assertEquals(30.0, (batches[0].single().change as Change.ReportPosition).listening!!.single().seconds)
            // Retry kept rp2 unchanged (server deduplicates it) and coalesced rp3+rp4 into rp4 (30s).
            assertEquals(listOf("rp2", "rp4"), batches[1].map { it.id })
            assertEquals(batches[0].single(), batches[1].first())
            assertEquals(30.0, (batches[1][1].change as Change.ReportPosition).listening!!.single().seconds)
            assertTrue(db.outbox().isEmpty())
        }
    }

    @Test
    fun `restart retries an accepted push without counting its listening twice`() {
        val file = Files.createTempFile("podlist-outbox", ".sqlite")
        try {
            val accepted = linkedMapOf<String, Operation>()
            val batches = mutableListOf<List<Operation>>()
            val transport = SyncTransport { _, path, body ->
                when {
                    path == "/api/sync/push" -> {
                        val batch = ProtocolJson.decodeFromJsonElement<List<Operation>>(
                            ProtocolJson.parseToJsonElement(body!!).jsonObject.getValue("operations")
                        )
                        batches += batch
                        val previousCount = accepted.size
                        batch.forEach { accepted.putIfAbsent(it.id, it) }
                        if (batches.size == 1) throw IOException("response lost after server accepted")
                        """{"cursor":${accepted.size},"accepted":${accepted.size - previousCount}}"""
                    }
                    path.startsWith("/api/sync/pull") -> {
                        ProtocolJson.encodeToString(PullPage(accepted.size.toLong(), null, accepted.values.toList()))
                    }
                    else -> """{"cursor":0,"subscriptions":[],"episodes":[],"more":false}"""
                }
            }
            val day = "2026-12-09"
            fun report(db: LocalDatabase, tick: Int) {
                val time = tick * 10_000L
                db.record(Change.ReportPosition(DefaultPlaylistId, "e1", tick * 15.0, time,
                    listOf(ListeningAmount(day, "s1", 15.0))), time, "rp$tick")
            }
            LocalDatabase(file.toString()).use { db ->
                db.ensureState()
                db.setMeta("registered", "true")
                report(db, 1)
                report(db, 2)
                assertFailsWith<IOException> { SyncClient(db, transport).sync() }
            }
            LocalDatabase(file.toString()).use { db ->
                report(db, 3)
                report(db, 4)
                SyncClient(db, transport).sync()

                assertEquals(listOf("rp2", "rp4"), batches[1].map { it.id })
                assertEquals(batches[0].single(), batches[1].first())
                assertEquals(60.0, db.confirmedState()!!.listeningLog!!.getValue(day).getValue("s1"))
                assertTrue(db.outbox().isEmpty())
            }
        } finally {
            Files.deleteIfExists(file)
        }
    }

    @Test
    fun `health checks run on connect reconnect and retry but skip routine polls and never double-probe`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.setMeta("registered", "true")
            val paths = mutableListOf<String>()
            var failPull = false
            val library = ServerLibrary(db, ServerAddress.parse("https://podlist.test", false), SyncTransport { _, path, _ ->
                paths += path
                when {
                    path == "/api/health" -> """{"status":"ok","protocolVersion":8}"""
                    path == "/api/sync/push" -> """{"cursor":2,"accepted":1}"""
                    path.startsWith("/api/sync/pull") && failPull -> throw IOException("offline")
                    path.startsWith("/api/sync/pull") -> ProtocolJson.encodeToString(PullPage(1, State.initial(), emptyList()))
                    else -> """{"cursor":0,"subscriptions":[],"episodes":[],"more":false}"""
                }
            })

            // First connect refreshes health once.
            library.refresh()
            assertEquals(1, paths.count { it == "/api/health" })

            // Routine 60s polls skip /api/health.
            paths.clear()
            library.refresh()
            library.refresh()
            assertEquals(0, paths.count { it == "/api/health" })

            // Failure marks health stale -> reconnect refreshes health once.
            failPull = true
            assertFailsWith<IOException> { library.refresh() }
            failPull = false
            paths.clear()
            // Even with a v8 operation queued during reconnect, /api/health is only called once (no double probe).
            db.record(Change.SetFeedRefreshInterval(60), 100, "v8-op")
            library.refresh()
            assertEquals(1, paths.count { it == "/api/health" })

            // Manual retry refreshes health once on next sync.
            paths.clear()
            library.retrySync()
            library.refresh()
            assertEquals(1, paths.count { it == "/api/health" })
        }
    }

    @Test
    fun `recordAll with triggerSync false persists durably without invoking onEdit`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            var editCallbacks = 0
            db.onEdit = { editCallbacks++ }
            db.recordAll(listOf(Change.ReportPosition(DefaultPlaylistId, "e1", 15.0, 15_000)), 15_000, triggerSync = false)
            assertEquals(0, editCallbacks)
            assertEquals(1, db.outbox().size)
            db.recordAll(listOf(Change.SetStar("e1", true)), 16_000)
            assertEquals(1, editCallbacks)
            assertEquals(2, db.outbox().size)
        }
    }
}
