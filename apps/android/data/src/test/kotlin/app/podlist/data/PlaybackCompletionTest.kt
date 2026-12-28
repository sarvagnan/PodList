package app.podlist.data

import app.podlist.domain.*
import org.junit.jupiter.api.Test
import kotlin.test.*

/** The end of an Entry against the durable Playlist, including edits that arrive by sync. */
class PlaybackCompletionTest {
    private val id = DefaultPlaylistId
    private val hoop = Change.FinishEntry("hoop", id)

    private fun library(clear: Boolean = true, run: LocalDatabase.() -> Unit) = LocalDatabase(":memory:").use { db ->
        db.ensureState()
        db.setMeta("serverProtocolVersion", "14")
        if (!clear) db.record(Change.SetClearOnPlayed(id, false), 1)
        listOf("hoop", "bill", "robot", "last").forEachIndexed { index, episode ->
            db.record(Change.AddEntry(id, episode, if (index == 0) Placement.Now else Placement.Last), 2L + index)
        }
        db.run()
    }
    private fun LocalDatabase.cursor() = loadState().playlists.single().cursor
    private fun remote(change: Change, at: Long) = Operation("remote-$at", "mac", 0, at, change)

    @Test fun `finishing a superfeed recording also marks its exact unqueued copy once`() = library {
        val subs = listOf("super", "direct", "other", "archive", "queue", "prior").map {
            Subscription(it, "https://test/$it", it, null, null, null, 0, null, null, PlaybackSettingsOverride())
        }
        val original = Episode("hoop", "super", "370", "Show: Country", "", 0, 348.0, "https://test/370.mp3", null, emptyList(), null)
        upsertLibrary(subs, listOf(original,
            original.copy(id = "country", subscriptionId = "direct", title = "Country"),
            original.copy(id = "different-url", subscriptionId = "other", audioUrl = "https://test/other.mp3"),
            original.copy(id = "different-guid", subscriptionId = "archive", guid = "371"),
            original.copy(id = "already", subscriptionId = "prior"),
            original.copy(id = "last", subscriptionId = "queue")))
        record(Change.SetStar("country", true), 100)
        record(Change.MarkPlayed("already", PlayedSource.User), 200)
        recordPlayback(listOf(hoop), 1_000)
        val state = loadState()
        assertEquals(Played(1_000, PlayedSource.Playback(id)), state.episodeStates["country"]?.played)
        assertTrue(state.episodeStates.getValue("country").starred)
        assertEquals(Played(200, PlayedSource.User), state.episodeStates["already"]?.played)
        assertEquals(setOf("hoop", "country", "already"), state.episodeStates.filterValues { it.played != null }.keys)
        assertEquals(listOf("hoop"), state.playlists.single().history.map { it.episodeId })
        assertEquals(listOf("bill", "robot", "last"), state.playlists.single().entries.map { it.episodeId })
        assertEquals(1, outbox().count { (it.change as? Change.FinishEntry)?.episodeId == "country" })
    }

    @Test fun `manual Played does not propagate to a matching recording`() = library {
        val subs = listOf("super", "direct").map {
            Subscription(it, "https://test/$it", it, null, null, null, 0, null, null, PlaybackSettingsOverride())
        }
        val original = Episode("hoop", "super", "370", "Country", "", 0, 348.0, "https://test/370.mp3", null, emptyList(), null)
        upsertLibrary(subs, listOf(original, original.copy(id = "copy", subscriptionId = "direct")))
        recordPlayback(listOf(Change.MarkPlayed("hoop", PlayedSource.User)), 1_000)
        assertNull(loadState().episodeStates["copy"]?.played)
    }

    @Test fun `a move synced in the final seconds does not send playback down the Playlist`() {
        for (clear in listOf(true, false)) library(clear) {
            val before = loadState()
            val finished = recordPlayback(listOf(hoop), 1_000)
            assertEquals("bill", cursor())
            val sent = outbox()
            // The other Device's clock is behind this one.
            commitPull(PullPage(10, before, sent.filter { it.change is Change.FinishEntry } +
                remote(Change.MoveEntry(id, "bill", "last"), 500)), sent)
            assertEquals("bill", cursor())
            assertEquals(Change.SetCursor(id, "robot"), completeEntry(id, "hoop", finished, 2_000))
            assertEquals("robot", cursor())
            assertNull(completeEntry(id, "hoop", finished, 2_001))
        }
    }

    @Test fun `Play from here on another Device in the final seconds is respected`() = library {
        val before = loadState()
        val finished = recordPlayback(listOf(hoop), 1_000)
        val sent = outbox()
        commitPull(PullPage(10, before, sent.filter { it.change is Change.FinishEntry } + listOf(
            remote(Change.MoveEntry(id, "bill", "last"), 1_100), remote(Change.SetCursor(id, "last"), 1_200))), sent)
        assertNull(completeEntry(id, "hoop", finished, 2_000))
        assertEquals("last", cursor())
    }

    @Test fun `a finish that was never saved is recorded once at the end`() = library {
        // Nothing was written at the threshold, so the Cursor still points at the ended Entry.
        assertEquals(hoop, completeEntry(id, "hoop", null, 2_000))
        assertNull(completeEntry(id, "hoop", null, 2_001))
        val state = loadState()
        assertEquals("bill", state.playlists.single().cursor)
        assertNotNull(state.episodeStates.getValue("hoop").played)
        assertEquals(listOf("hoop"), state.playlists.single().history.map { it.episodeId })
        assertEquals(1, outbox().count { it.change is Change.FinishEntry })
    }

    @Test fun `a finish needs a compatible server and survives a subsequent downgrade`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.setMeta("registered", "true")
            db.record(Change.AddEntry(id, "hoop", Placement.Last), 1)
            val pending = db.outbox()
            assertFailsWith<UnsupportedServerChange> { db.completeEntry(id, "hoop", null, 2) }
            db.setMeta("serverProtocolVersion", "13")
            assertFailsWith<UnsupportedServerChange> { db.recordPlayback(listOf(Change.ReportPosition(id, "hoop", 9.0, 3), hoop), 3) }
            assertEquals(pending, db.outbox())
            assertEquals("hoop", db.cursor())
            var version: Int? = 14
            val sync = SyncClient(db, SyncTransport { _, path, _ ->
                when {
                    path == "/api/health" -> {
                        if (version == null) throw java.io.IOException("offline")
                        """{"status":"ok","protocolVersion":$version}"""
                    }
                    path.startsWith("/api/library/changes") -> """{"cursor":0,"subscriptions":[],"episodes":[],"more":false}"""
                    else -> fail("Unexpected request $path")
                }
            })
            sync.health()
            version = null
            assertFailsWith<java.io.IOException> { sync.health() }
            db.completeEntry(id, "hoop", null, 4)
            val queued = db.outbox()
            assertEquals(hoop, queued.last().change)
            version = 13
            assertEquals(13, assertFailsWith<SyncCompatibilityFailure> { sync.sync() }.serverProtocolVersion)
            assertFailsWith<UnsupportedServerChange> { db.recordPlayback(listOf(hoop), 5) }
            assertEquals(queued, db.outbox())
            assertNull(db.getMeta("userCursor"))
        }
    }

    @Test fun `retrying playback detects an upgraded server before recording the finish`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.record(Change.AddEntry(id, "hoop", Placement.Last), 1)
            db.setMeta("serverProtocolVersion", "13")
            assertFailsWith<UnsupportedServerChange> { db.completeEntry(id, "hoop", null, 2) }
            var probes = 0
            val library = ServerLibrary(db, ServerAddress.parse("https://podlist.test", false), SyncTransport { _, path, _ ->
                assertEquals("/api/health", path)
                probes++
                """{"status":"ok","protocolVersion":14}"""
            })
            library.refreshIfUnsupported(hoop)
            assertEquals(hoop, db.completeEntry(id, "hoop", null, 3))
            library.refreshIfUnsupported(hoop)
            assertEquals(1, probes)
            assertEquals(listOf(hoop), db.outbox().map { it.change }.filterIsInstance<Change.FinishEntry>())
        }
    }

    @Test fun `ordinary completion writes nothing more`() = library {
        val finished = recordPlayback(listOf(hoop), 1_000)
        val writes = outbox().size
        assertNull(completeEntry(id, "hoop", finished, 2_000))
        assertEquals(writes, outbox().size)
        assertNull(recordPlayback(listOf(Change.ReportPosition(id, "bill", 20.0, 3_000)), 3_000))
    }
}
