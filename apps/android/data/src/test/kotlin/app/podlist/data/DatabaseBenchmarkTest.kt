package app.podlist.data

import app.podlist.domain.*
import org.junit.jupiter.api.Test
import java.nio.file.Files
import java.nio.file.Path
import kotlin.system.measureNanoTime
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class DatabaseBenchmarkTest {
    private fun deleteDb(path: Path) {
        Files.deleteIfExists(path)
        Files.deleteIfExists(Path.of("${path}-wal"))
        Files.deleteIfExists(Path.of("${path}-shm"))
    }

    private fun showNote(index: Int): String {
        val unique = if (index % 200 == 0) "quantum-entanglement-episode-$index" else "regular-topic-${index % 50}"
        val base = "<p>Episode $index discusses $unique, distributed systems, podcasting 2.0 chapters, " +
            "and practical engineering trade-offs in mobile SQLite storage and Compose rendering. " +
            "Café résumé naïve über Straße podcast notes with links and timestamps.</p>\n"
        return buildString(1600) {
            while (length < 1500) append(base)
        }
    }

    private fun buildSubscriptions(count: Int): List<Subscription> = (0 until count).map { i ->
        Subscription(
            id = "sub-$i",
            feedUrl = "https://feeds.example.test/podcast-$i.xml",
            title = "Podcast Show $i Café",
            author = "Host $i",
            description = "Description for podcast $i",
            artwork = Artwork("https://cdn.example.test/art-$i.jpg"),
            subscribedAt = 1_700_000_000_000L + i,
            unsubscribedAt = null,
            playedThreshold = null,
            playbackSettings = PlaybackSettingsOverride()
        )
    }

    private fun buildEpisodes(count: Int, subscriptionCount: Int): List<Episode> {
        val baseTime = 1_700_000_000_000L
        return (0 until count).map { i ->
            Episode(
                id = "ep-$i",
                subscriptionId = "sub-${i % subscriptionCount}",
                guid = "guid-$i",
                title = if (i % 500 == 0) "Special Quantum Deep Dive #$i" else "Episode Title Number $i",
                description = showNote(i),
                published = baseTime + i * 60_000L,
                duration = 1200.0 + (i % 3600),
                audioUrl = "https://cdn.example.test/audio-$i.mp3",
                artwork = null,
                chapters = emptyList(),
                audioUpdatedAt = null
            )
        }
    }

    private fun buildRealisticState(episodeCount: Int, stateCount: Int, playlistCount: Int, entriesPerPlaylist: Int): State {
        val playlists = (0 until playlistCount).map { p ->
            val id = if (p == 0) DefaultPlaylistId else "pl-$p"
            val entries = (0 until entriesPerPlaylist).map { e ->
                val epIdx = (p * entriesPerPlaylist + e) % episodeCount
                Entry("ep-$epIdx", if (e % 3 == 0) 120.0 else 0.0, 1_700_000_000_000L)
            }
            Playlist(
                id = id,
                name = if (p == 0) "Default" else "Playlist $p",
                isDefault = p == 0,
                clearOnPlayed = true,
                entries = entries,
                cursor = entries.firstOrNull()?.episodeId,
                history = emptyList(),
                timeline = emptyList(),
                edits = emptyList()
            )
        }
        val episodeStates = (0 until stateCount).associate { i ->
            val id = "ep-$i"
            id to EpisodeState(
                episodeId = id,
                played = if (i % 2 == 0) Played(1_700_000_000_000L + i, PlayedSource.User) else null,
                starred = i % 5 == 0
            )
        }
        val views = listOf(
            View("v-unplayed", "Unplayed", ViewFilter(played = PlayedFilter.Unplayed), ViewSort.PublishedDesc, 200),
            View("v-starred", "Starred", ViewFilter(starred = true), ViewSort.PublishedDesc, null)
        )
        return State(
            playlists = playlists,
            activePlaylistId = DefaultPlaylistId,
            episodeStates = episodeStates,
            views = views,
            downloadRules = emptyList(),
            playbackSettings = PlaybackSettings(1.0, 0.0, 0.0, false)
        )
    }

    private fun buildRssFeed(itemCount: Int, guidPrefix: String = "guid"): String = buildString(itemCount * 512) {
        append("""<?xml version="1.0" encoding="UTF-8"?><rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel>""")
        append("<title>Benchmark Podcast</title><itunes:author>Host</itunes:author><description>Show description</description>")
        for (i in 0 until itemCount) {
            val day = (i % 28) + 1
            val hour = i % 24
            val min = i % 60
            append("<item>")
            append("<guid>$guidPrefix-$i</guid>")
            append("<title>Episode #$i: Engineering &amp; Performance</title>")
            append("<description>Show notes for episode $i covering SQLite, FTS5, and RSS date parsing.</description>")
            append("<pubDate>Mon, %02d Nov 2026 %02d:%02d:00 +0000</pubDate>".format(day, hour, min))
            append("<enclosure url=\"https://cdn.example.test/ep-$i.mp3\" type=\"audio/mpeg\"/>")
            append("<itunes:duration>45:30</itunes:duration>")
            append("</item>")
        }
        append("</channel></rss>")
    }

    private fun fmt(label: String, nanos: Long, ops: Int): String {
        val ms = nanos / 1_000_000.0
        val opsPerSec = if (nanos > 0) ops / (nanos / 1_000_000_000.0) else Double.POSITIVE_INFINITY
        return "BENCH | %-42s | %8.2f ms | %10.1f ops/s".format(label, ms, opsPerSec)
    }

    @Test
    fun `check bundled SQLite FTS5 trigram capability`() {
        LocalDatabase(":memory:").use { db ->
            val version = db.query("SELECT sqlite_version() AS v").single()["v"]
            val hasFts5 = db.query("SELECT sqlite_compileoption_used('ENABLE_FTS5') AS ok").single()["ok"]
            db.execute("CREATE VIRTUAL TABLE _fts_probe USING fts5(body, tokenize = 'trigram')")
            db.execute("INSERT INTO _fts_probe (body) VALUES ('hello quantum world')")
            val hits = db.query("SELECT count(*) AS n FROM _fts_probe WHERE _fts_probe MATCH '\"quantum\"'").single()["n"]
            println("SQLite version=$version, ENABLE_FTS5=$hasFts5, trigram_hits=$hits")
            assertEquals(1L, hits)
        }
    }

    @Test
    fun `FTS5 query plan and edge cases match LIKE semantics`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            val sub = Subscription("s1", "https://example.test/rss", "Café Science Show", null, null, null, 1L, null, null, PlaybackSettingsOverride())
            val eps = listOf(
                Episode("e1", "s1", "g1", "Quantum Mechanics 101", "Notes with 100% \"quotes\" and _underscores_ and \\slash\\", 100L, 1200.0, "https://example.test/1.mp3", null, emptyList(), null),
                Episode("e2", "s1", "g2", "AI Agents", "Short ab token", 200L, 900.0, "https://example.test/2.mp3", null, emptyList(), null)
            )
            db.upsertLibrary(listOf(sub), eps)

            // >= 3-char query must use FTS5 episode_search/subscription_search in EXPLAIN QUERY PLAN
            val compiled = ViewQuery.compile(ViewFilter(text = "quantum"), ViewSort.PublishedDesc, 50, 1000L)
            val plan = db.query("EXPLAIN QUERY PLAN ${compiled.sql}", compiled.params).joinToString("\n") { it["detail"].toString() }
            assertTrue(plan.contains("episode_search") && plan.contains("subscription_search"), "Expected FTS5 plan, got:\n$plan")
            assertEquals(listOf("e1"), db.query(compiled.sql, compiled.params).map { it["id"] })

            // Podcast title search matches via subscription_search FTS5
            assertEquals(listOf("e2", "e1"), db.evaluate(View("v", "", ViewFilter(text = "cafe science"), ViewSort.PublishedDesc, null), 1000L).map { it["id"] })

            // Special characters and quotes survive FTS5 escaping + exact LIKE post-filter
            assertEquals(listOf("e1"), db.evaluate(View("v", "", ViewFilter(text = "\"quotes\""), ViewSort.PublishedDesc, null), 1000L).map { it["id"] })
            assertEquals(listOf("e1"), db.evaluate(View("v", "", ViewFilter(text = "100%"), ViewSort.PublishedDesc, null), 1000L).map { it["id"] })
            assertEquals(listOf("e1"), db.evaluate(View("v", "", ViewFilter(text = "_underscores_"), ViewSort.PublishedDesc, null), 1000L).map { it["id"] })
            assertEquals(listOf("e1"), db.evaluate(View("v", "", ViewFilter(text = "\\slash\\"), ViewSort.PublishedDesc, null), 1000L).map { it["id"] })

            // < 3-char fallback still matches accurately
            assertEquals(listOf("e2"), db.evaluate(View("v", "", ViewFilter(text = "ai"), ViewSort.PublishedDesc, null), 1000L).map { it["id"] })
        }
    }

    @Test
    fun `idle commitPull skips writes and notifications while scoped writes preserve exact state`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.saveConfirmed(db.loadState(), 10L)
            var notifications = 0
            db.onChanged = { notifications++ }

            // Idle pull at same cursor does zero notifications
            db.commitPull(PullPage(10L, null, emptyList()), emptyList())
            assertEquals(0, notifications)

            // Scoped entry add / position / move / remove / external execute invalidation
            db.recordAll(
                listOf(
                    Change.AddEntry(DefaultPlaylistId, "e1", Placement.Last),
                    Change.AddEntry(DefaultPlaylistId, "e2", Placement.Last),
                    Change.ReportPosition(DefaultPlaylistId, "e1", 42.5, 1000L),
                    Change.MoveEntry(DefaultPlaylistId, "e2", null),
                    Change.SetStar("e1", true)
                ),
                recordedAt = 1000L,
                triggerSync = false
            )
            assertEquals(1, notifications)
            val state = db.loadState()
            assertEquals(listOf("e2", "e1"), state.playlists.single().entries.map { it.episodeId })
            assertEquals(42.5, db.query("SELECT position FROM entry_index WHERE episode_id = 'e1'").single()["position"])
            assertEquals(0L, db.query("SELECT ordinal FROM entry_index WHERE episode_id = 'e2'").single()["ordinal"])
            assertEquals(1L, db.query("SELECT ordinal FROM entry_index WHERE episode_id = 'e1'").single()["ordinal"])

            // External direct SQL mutation invalidates cached state
            db.execute("DELETE FROM episode_state")
            assertTrue(db.loadState().episodeStates.isEmpty())
        }
    }

    @Test
    fun `realistic scale benchmarks`() {
        val fullScale = System.getProperty("podlist.bench.full") == "true"
        val episodeCount = if (fullScale) 20_000 else 2_000
        val upsertCount = if (fullScale) 10_000 else 1_000
        val stateCount = if (fullScale) 10_000 else 2_000
        val playlistCount = if (fullScale) 10 else 5
        val entriesPerPlaylist = if (fullScale) 500 else 200
        val notesCount = if (fullScale) 5_000 else 1_000
        val rssCount = if (fullScale) 2_000 else 500
        val devFeedCount = if (fullScale) 1_000 else 300
        val subCount = 50

        val subs = buildSubscriptions(subCount)
        val episodes = buildEpisodes(episodeCount, subCount)
        val initialState = buildRealisticState(episodeCount, stateCount, playlistCount, entriesPerPlaylist)
        val rss = buildRssFeed(rssCount)
        val notes = episodes.take(notesCount).map { it.description }

        val lines = mutableListOf<String>()

        // (f) Mentions.fold on show notes (1.5 KB each)
        var foldedChars = 0L
        val foldNs = measureNanoTime {
            for (note in notes) foldedChars += Mentions.fold(note).length
        }
        assertTrue(foldedChars > 0)
        lines += fmt("(f) Mentions.fold ${notesCount} show notes", foldNs, notesCount)

        // (g) RSS parseFeed
        var parsedFeed: ParsedFeed? = null
        val parseNs = measureNanoTime {
            parsedFeed = parseFeed(rss)
        }
        assertEquals(rssCount, parsedFeed!!.episodes.size)
        lines += fmt("(g) parseFeed $rssCount RSS items", parseNs, rssCount)

        val dbPath = Files.createTempFile("podlist-bench-", ".sqlite")
        try {
            LocalDatabase(dbPath.toString()).use { db ->
                db.ensureState()
                db.setMeta("serverProtocolVersion", SyncProtocol.Version.toString())
                db.saveState(initialState)
                db.saveConfirmed(initialState, 100L)

                // (d) upsertLibrary batch
                val firstBatch = episodes.subList(0, upsertCount)
                val restBatch = episodes.subList(upsertCount, episodeCount)
                val upsertNs = measureNanoTime {
                    db.upsertLibrary(subs, firstBatch, 1L)
                }
                lines += fmt("(d) upsertLibrary $upsertCount episodes", upsertNs, upsertCount)

                // Load remaining episodes
                db.upsertLibrary(emptyList(), restBatch, 2L)

                // (e) Text search across all episodes
                val targetIndex = (episodeCount / 2) / 200 * 200
                val searchView = View("bench-search", "Search", ViewFilter(text = "quantum-entanglement-episode-$targetIndex"), ViewSort.PublishedDesc, 50)
                var searchResults = emptyList<Row>()
                val searchNs = measureNanoTime {
                    repeat(5) {
                        searchResults = db.evaluate(searchView, 1_800_000_000_000L)
                    }
                }
                assertEquals(1, searchResults.size)
                assertEquals("ep-$targetIndex", searchResults.single()["id"])
                lines += fmt("(e) text search $episodeCount episodes (x5)", searchNs, 5)

                // (a) 50x ReportPosition recordAll
                val rpNs = measureNanoTime {
                    for (i in 1..50) {
                        db.recordAll(
                            listOf(
                                Change.ReportPosition(
                                    DefaultPlaylistId,
                                    "ep-0",
                                    position = i * 15.0,
                                    listenedAt = 1_700_000_000_000L + i * 15_000L,
                                    listening = listOf(ListeningAmount("2026-12-10", "sub-0", 15.0))
                                )
                            ),
                            recordedAt = 1_700_000_000_000L + i * 15_000L,
                            ids = listOf("rp-$i"),
                            triggerSync = false
                        )
                    }
                }
                lines += fmt("(a) 50x ReportPosition recordAll", rpNs, 50)

                // (b) 500x MarkPlayed batch replay + persist
                val markOps = (0 until 500).map { i ->
                    val idx = stateCount + i
                    Operation("mp-$idx", "other-device", idx.toLong(), 1_700_100_000_000L + i, Change.MarkPlayed("ep-$idx", PlayedSource.User))
                }
                val batchNs = measureNanoTime {
                    db.commitPull(PullPage(cursor = 200L, snapshot = null, operations = markOps), emptyList())
                }
                lines += fmt("(b) 500x MarkPlayed replay + persist", batchNs, 500)

                // (c1) 50x idle commitPull with pending outbox (50 unacked ops from step (a))
                assertTrue(db.outbox().isNotEmpty(), "Expected pending outbox for pending-outbox idle pull benchmark")
                val pendingIdlePage = PullPage(cursor = 200L, snapshot = null, operations = emptyList())
                val pendingIdleNs = measureNanoTime {
                    repeat(50) {
                        db.commitPull(pendingIdlePage, emptyList())
                    }
                }
                lines += fmt("(c1) 50x idle commitPull (pending outbox)", pendingIdleNs, 50)

                // Acknowledge pending outbox so outbox is truly empty
                val pendingOps = db.outbox()
                db.commitPull(PullPage(cursor = 201L, snapshot = null, operations = pendingOps), pendingOps)
                assertTrue(db.outbox().isEmpty(), "Expected empty outbox for empty-outbox idle pull benchmark")

                // (c2) 50x truly idle commitPull (empty outbox)
                val emptyIdlePage = PullPage(cursor = 201L, snapshot = null, operations = emptyList())
                val emptyIdleNs = measureNanoTime {
                    repeat(50) {
                        db.commitPull(emptyIdlePage, emptyList())
                    }
                }
                lines += fmt("(c2) 50x idle commitPull (empty outbox)", emptyIdleNs, 50)
            }
        } finally {
            deleteDb(dbPath)
        }

        // (h) DeviceLibrary.store on feed (half existing guids + half changed guids matching by audioUrl)
        val devPath = Files.createTempFile("podlist-dev-bench-", ".sqlite")
        try {
            LocalDatabase(devPath.toString(), standalone = true).use { db ->
                db.ensureState()
                var feedBody = buildRssFeed(devFeedCount, guidPrefix = "v1")
                var now = 1_800_000_000_000L
                val lib = DeviceLibrary(db, PublisherTransport { _, _ -> PublisherResponse(200, feedBody) }) { now }
                val sub = lib.subscribe("https://bench.example.test/feed.xml")
                val half = devFeedCount / 2
                feedBody = buildString(devFeedCount * 512) {
                    append("""<?xml version="1.0" encoding="UTF-8"?><rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel>""")
                    append("<title>Benchmark Podcast</title><itunes:author>Host</itunes:author><description>Show description</description>")
                    for (i in 0 until devFeedCount) {
                        val guid = if (i < half) "v1-$i" else "v2-$i"
                        val day = (i % 28) + 1
                        append("<item><guid>$guid</guid><title>Episode #$i: Engineering &amp; Performance</title>")
                        append("<description>Show notes for episode $i covering SQLite, FTS5, and RSS date parsing.</description>")
                        append("<pubDate>Mon, %02d Nov 2026 12:00:00 +0000</pubDate>".format(day))
                        append("<enclosure url=\"https://cdn.example.test/ep-$i.mp3\" type=\"audio/mpeg\"/>")
                        append("<itunes:duration>45:30</itunes:duration></item>")
                    }
                    append("</channel></rss>")
                }
                now += DeviceLibrary.PollMillis + 1_000L
                val storeNs = measureNanoTime {
                    lib.refreshSubscription(sub.id)
                }
                assertEquals(devFeedCount.toLong(), db.query("SELECT count(*) AS n FROM episode WHERE subscription_id = ?", listOf(sub.id)).single()["n"])
                lines += fmt("(h) DeviceLibrary.store $devFeedCount-item feed", storeNs, devFeedCount)
            }
        } finally {
            deleteDb(devPath)
        }

        println("================ BENCHMARK RESULTS (${if (fullScale) "FULL 20K" else "CI SHORT"}) ================")
        lines.forEach(::println)
        println("================================================================")
    }
}
