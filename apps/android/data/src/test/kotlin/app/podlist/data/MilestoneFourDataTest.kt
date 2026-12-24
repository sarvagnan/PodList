package app.podlist.data

import app.podlist.domain.*
import org.junit.jupiter.api.Test
import kotlin.test.*

class MilestoneFourDataTest {
    @Test fun `queue and View results keep measured lengths after switching Entries without changing feed rows`() {
        LocalDatabase(":memory:").use { db ->
            val sub = Subscription("s", "https://podcast.test/rss", "Podcast", null, null, null, 0, null, 30.0, PlaybackSettingsOverride())
            val first = Episode("e", "s", "g", "First", "", 0, 2712.0, "https://podcast.test/a", null, emptyList(), null)
            val next = first.copy(id = "other", guid = "second", duration = 1748.0)
            db.upsertLibrary(listOf(sub), listOf(first, next))
            val rows = listOf<Row>(mapOf("id" to "other", "duration" to 1748.0)) +
                (1..500).map { mapOf("id" to "unknown$it") } + mapOf("id" to "e", "duration" to 2712.0)
            assertSame(rows, db.withPlaybackDurations(rows))
            db.rememberDuration(db.playbackMetadata("e"), 2240.028)
            db.rememberDuration(db.playbackMetadata("other"), 2021.0)
            val shown = db.withPlaybackDurations(rows)
            assertEquals(rows.map { it["id"] }, shown.map { it["id"] })
            assertEquals(2240.028, shown.last()["duration"])
            assertEquals(2021.0, shown.first()["duration"])
            assertEquals(2712.0, rows.last()["duration"])
            assertSame(rows[1], shown[1])
            db.upsertLibrary(emptyList(), listOf(first.copy(audioUpdatedAt = 1), next.copy(audioUrl = "https://podcast.test/new")))
            assertSame(rows, db.withPlaybackDurations(rows))
        }
    }

    @Test fun `the player learns about an Entry while an import is writing`() {
        val dir = kotlin.io.path.createTempDirectory().toFile()
        val path = dir.resolve("library.sqlite").absolutePath
        try {
            LocalDatabase(path).use { db ->
                val sub = Subscription("s", "https://podcast.test/rss", "Podcast", null, null, null, 0, null, 30.0, PlaybackSettingsOverride())
                db.upsertLibrary(listOf(sub), listOf(Episode("e", "s", "g", "Episode", "", 0, 2712.0, "https://podcast.test/a", null, emptyList(), null)))
                LocalDatabase(path).use { import ->
                    import.transaction { assertEquals("Episode", db.playbackMetadata("e").title) }
                }
            }
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test fun `measured duration survives a cold open and stays scoped to the same Episode and enclosure`() {
        val dir = kotlin.io.path.createTempDirectory().toFile()
        val path = dir.resolve("library.sqlite").absolutePath
        val sub = Subscription("s", "https://podcast.test/rss", "Podcast", null, null, null, 0, null, 30.0, PlaybackSettingsOverride())
        val episode = Episode("e", "s", "g", "Episode", "", 0, 2712.0,
            "https://podcast.test/a.mp3?token=example", null, emptyList(), null)
        try {
            LocalDatabase(path).use { db ->
                db.upsertLibrary(listOf(sub), listOf(episode, episode.copy(id = "other", guid = "second")))
                val metadata = db.playbackMetadata("e")
                assertEquals(2712.0, metadata.duration)
                db.rememberDuration(metadata, 2240.028)
                for (invalid in listOf(0.0, -1.0, Double.NaN, Double.POSITIVE_INFINITY)) db.rememberDuration(metadata, invalid)
                assertFalse(db.getMeta("measuredDuration:e")!!.contains("token"))
            }
            LocalDatabase(path).use { db ->
                assertEquals(2240.028, db.playbackMetadata("e").duration)
                assertEquals(2712.0, db.playbackMetadata("other").duration)
                assertEquals(2712.0, db.query("SELECT duration FROM episode WHERE id='e'").single()["duration"])
                db.upsertLibrary(emptyList(), listOf(episode.copy(audioUpdatedAt = 123)))
                assertEquals(2712.0, db.playbackMetadata("e").duration)
                db.upsertLibrary(emptyList(), listOf(episode.copy(audioUrl = "https://podcast.test/replacement.mp3")))
                val replacement = db.playbackMetadata("e")
                assertEquals(2712.0, replacement.duration)
                db.rememberDuration(replacement, 2712.0)
                assertEquals(2712.0, db.playbackMetadata("e").duration)
            }
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test fun `subscription snapshots keep their counts, timestamps and pending overrides across reads`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            val sub = Subscription("s", "https://podcast.test/rss", "Podcast", null, null, null, 0, null, 30.0, PlaybackSettingsOverride())
            db.upsertLibrary(listOf(sub), emptyList())
            db.setMeta("feedRefreshed:s", "123")
            val settings = PlaybackSettingsOverride(speed = 1.5)
            db.record(Change.SetSubscriptionOverrides("s", settings, 10.0), 100)
            val first = db.subscriptionRows().single()

            db.setMeta("feedRefreshed:s", "invalid")
            db.upsertLibrary(emptyList(), listOf(Episode("e", "s", "g", "Episode", "", 0, 100.0, "https://podcast.test/audio", null, emptyList(), null)))
            db.record(Change.SetSubscriptionOverrides("s", PlaybackSettingsOverride(), null), 200)
            val latest = db.subscriptionRows().single()
            assertEquals(0L, first["episode_count"])
            assertEquals(123L, first["refreshed_at"])
            assertEquals(10.0, first["played_threshold"])
            assertEquals(settings, ProtocolJson.decodeFromString<PlaybackSettingsOverride>(first["playback_settings"] as String))
            assertEquals(1L, latest["episode_count"])
            assertNull(latest.getValue("refreshed_at"))
            assertNull(latest.getValue("played_threshold"))
            assertEquals(PlaybackSettingsOverride(), ProtocolJson.decodeFromString<PlaybackSettingsOverride>(latest["playback_settings"] as String))
            assertEquals(30.0, db.query("SELECT played_threshold FROM subscription").single()["played_threshold"])
        }
    }

    @Test fun `pending server overrides work without sync and Default clears the override`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.upsertLibrary(listOf(Subscription("s", "https://podcast.test/rss", "Podcast", null, null, null, 0, null, 30.0, PlaybackSettingsOverride(speed = 1.5))), listOf(Episode("e", "s", "g", "Episode", "", 0, 100.0, "https://podcast.test/audio", null, emptyList(), null)))
            db.record(Change.SetSubscriptionOverrides("s", PlaybackSettingsOverride(speed = 2.0, skipIntro = 10.0), 0.0), 100)
            assertEquals(2.0, db.playbackMetadata("e").override.speed)
            assertEquals(0.0, db.playbackMetadata("e").playedThreshold)
            assertEquals(30.0, (db.query("SELECT played_threshold FROM subscription").single()["played_threshold"] as Number).toDouble())
            db.record(Change.SetSubscriptionOverrides("s", PlaybackSettingsOverride(), null), 200)
            assertNull(db.playbackMetadata("e").override.speed)
            assertNull(db.playbackMetadata("e").playedThreshold)
        }
    }
    @Test fun `outer action rolls back nested Operations metadata and sequence together`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            assertFails {
                db.transaction {
                    record(Change.CreatePlaylist("p", "Walk", false), 100)
                    setMeta("action", "made")
                    error("Stop outer action")
                }
            }
            assertEquals(listOf("default"), db.loadState().playlists.map { it.id })
            assertTrue(db.outbox().isEmpty())
            assertNull(db.getMeta("sequence"))
            assertNull(db.getMeta("action"))
            db.record(Change.CreatePlaylist("q", "After", false), 200)
            assertEquals(0L, db.outbox().single().sequence)
        }
    }
    @Test fun `OPML server adapter uses the shared endpoints and JSON request with partial failures`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            val requests = mutableListOf<Triple<String, String, String?>>()
            val xml = "<opml><body><outline xmlUrl=\"https://podcast.test/a?x=1&amp;y=2\"/></body></opml>"
            val source = ServerLibrary(db, ServerAddress.parse("https://podlist.test", false), SyncTransport { method, path, body ->
                requests += Triple(method, path, body)
                if (method == "GET") xml else """{"added":1,"alreadySubscribed":2,"failed":[{"feedUrl":"https://bad.test/rss","message":"Unavailable"}]}"""
            })
            val result = source.importOpml(xml)
            assertEquals(ImportSummary(1, 2, listOf(ImportFailure("https://bad.test/rss", "Unavailable"))), result)
            assertEquals("POST", requests.first().first)
            assertEquals("/api/subscriptions/import", requests.first().second)
            assertEquals(xml, ProtocolJson.decodeFromString<Map<String, String>>(requests.first().third!!)["opml"])
            assertEquals(xml, source.exportOpml())
            assertEquals(Triple("GET", "/api/subscriptions/export", null), requests.last())
        }
    }
    @Test fun `OPML server failures remain failures and do not pretend to Subscribe`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            val source = ServerLibrary(db, ServerAddress.parse("https://podlist.test", false), SyncTransport { _, _, _ -> throw HttpFailure(503) })
            assertFailsWith<HttpFailure> { source.importOpml("<opml/>") }
            assertFailsWith<HttpFailure> { source.exportOpml() }
            assertTrue(db.query("SELECT * FROM subscription").isEmpty())
        }
    }
    @Test fun `loading and partially loaded Libraries never create starter Views or begin introduction`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.initializeGettingStarted()
            assertFalse(db.gettingStartedVisible())
            assertTrue(db.loadState().views.isEmpty())
            assertNull(db.getMeta("gettingStartedBegun"))
            db.setMeta("userCursor", "0")
            db.initializeGettingStarted()
            assertTrue(db.loadState().views.isEmpty())
            assertNull(db.getMeta("gettingStartedChecked"))
            assertFalse(db.gettingStartedVisible())
            db.setMeta("catalogueCursor", "0")
            assertTrue(db.gettingStartedVisible())
            // Repeated reads retain the loaded decision.
            assertTrue(db.gettingStartedVisible())
        }
    }
    @Test fun `fresh server Library seeds once and deleted starter Views stay deleted`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState(); db.setMeta("userCursor", "0"); db.setMeta("catalogueCursor", "0")
            db.initializeGettingStarted()
            assertEquals(3, db.loadState().views.size)
            assertEquals("true", db.getMeta("gettingStartedBegun"))
            assertEquals(3, db.outbox().size)
            db.record(Change.DeleteView("starter-starred"), 100)
            db.initializeGettingStarted()
            assertEquals(2, db.loadState().views.size)
        }
    }
    @Test fun `existing Library does not show Getting started automatically`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState(); db.setMeta("userCursor", "0"); db.setMeta("catalogueCursor", "0")
            db.upsertLibrary(listOf(Subscription("s", "https://podcast.test/rss", "Podcast", null, null, null, 0, null, null, PlaybackSettingsOverride())), emptyList())
            db.initializeGettingStarted()
            assertNull(db.getMeta("gettingStartedBegun"))
            assertTrue(db.loadState().views.isEmpty())
        }
    }
}
