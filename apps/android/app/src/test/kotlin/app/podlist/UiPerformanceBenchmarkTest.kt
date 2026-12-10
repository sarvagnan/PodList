package app.podlist

import android.app.Application
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.Text
import androidx.compose.material3.Typography
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.test.core.app.ApplicationProvider
import app.podlist.data.*
import app.podlist.domain.*
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.ByteArrayOutputStream
import java.io.File
import java.net.InetSocketAddress
import java.util.Locale
import kotlin.system.measureNanoTime

private class BenchLibrarySource(override val server: ServerAddress? = null) : LibrarySource {
    override val key: String = server?.origin ?: "bench-standalone"
    override fun refresh() = Unit
    override fun refreshAllFeeds(): RefreshSummary = error("unused")
    override fun refreshSubscription(id: String): RefreshSummary = error("unused")
    override fun search(query: String): List<DirectoryResult> = error("unused")
    override fun readPodcast(feedUrl: String): ParsedFeed = error("unused")
    override fun bringEpisode(feedUrl: String, guid: String): String = error("unused")
    override fun subscribe(feedUrl: String): Subscription = error("unused")
    override fun unsubscribe(id: String) = Unit
    override fun chapters(episodeId: String, stored: File?): List<Chapter> = emptyList()
    override fun artwork(url: String, size: Int): String = server?.artwork(url, size) ?: url
    override fun importOpml(xml: String): ImportSummary = error("unused")
    override fun exportOpml(): String = ""
    override fun audioFallback(episodeId: String): String? = null
}

@RunWith(RobolectricTestRunner::class)
class UiPerformanceBenchmarkTest {
    @get:Rule val compose = createComposeRule()

    private fun buildLargeShowNote(index: Int): String = buildString(8500) {
        append("<h1>Episode $index: Deep Architecture &amp; Systems Review</h1>\n")
        append("<p>Welcome to <strong>Episode #$index</strong> &mdash; covering <em>Compose rendering</em>, ")
        append("HTML parsing, and <a href=\"https://example.org/ep/$index/transcript\">the full transcript</a>.</p>\n")
        append("<h2>Key Takeaways</h2>\n")
        append("<ol><li>Start with measurement &amp; profiling.</li>")
        append("<li>Keep hot paths allocation-free:<ul><li>Precompile regular expressions.</li>")
        append("<li><b><i>Cache</i></b> immutable presentation values.</li></ul></li>")
        append("<li>Verify on realistic 8KB payloads.</li></ol>\n")
        append("<h3>Resources &amp; Links</h3>\n")
        append("<ul><li><a href=\"https://example.org/ep/$index/paper\">Research paper &amp; notes</a></li>")
        append("<li><a href=\"mailto:host$index@example.org\">Email the hosts</a></li>")
        append("<li><a href=\"javascript:alert($index)\">Unsafe link text</a></li></ul>\n")
        append("<script>var hidden_$index = 'secret';</script><style>.ad { display: none; }</style>")
        append("<iframe src=\"https://ads.example.org/$index\">hiddenFrame</iframe>")
        append("<img src=\"https://cdn.example.org/pixel-$index.png\"/>\n")
        var para = 0
        while (length < 8000) {
            append("<p>Section $para for episode $index discusses <strong>distributed consensus</strong>, ")
            append("<em>SQLite WAL checkpoints</em>, FTS5 trigram matching, &quot;quoted&quot; text, ")
            append("and non-breaking&nbsp;spaces with timestamp 00:${String.format(Locale.US, "%02d", para % 60)}:15 ")
            append("plus a reference to <a href=\"https://example.org/ref/$index/$para\">reference #$para</a>. ")
            append("Publisher markup often includes <div>nested containers</div> and <span>inline spans</span> ")
            append("with entities like &#39;apostrophes&#39; and &lt;angle brackets&gt;.</p>\n")
            para++
        }
    }

    private fun buildDataset(
        episodeCount: Int = 2000,
        subscriptionCount: Int = 200,
        playlistCount: Int = 6,
        entriesPerPlaylist: Int = 500,
    ): Pair<State, Pair<List<Row>, List<Row>>> {
        val baseTime = 1_735_689_600_000L // 2025-01-01
        val subscriptions = (0 until subscriptionCount).map { s ->
            mapOf<String, Any?>(
                "id" to "sub-$s",
                "feed_url" to "https://feeds.example.test/sub-$s.xml",
                "title" to "Podcast Show $s",
                "author" to "Host $s",
                "artwork_url" to "https://cdn.example.test/sub-$s.jpg",
                "episode_count" to (episodeCount / subscriptionCount),
                "unsubscribed_at" to null,
                "refresh_failures" to 0,
            )
        }
        val episodes = (0 until episodeCount).map { i ->
            val subIdx = i % subscriptionCount
            val topic = if (i % 40 == 0) "Quantum Entanglement Deep Dive" else "Weekly Engineering Sync"
            mapOf<String, Any?>(
                "id" to "ep-$i",
                "guid" to "guid-$i",
                "subscription_id" to "sub-$subIdx",
                "title" to "$topic #$i",
                "description" to "Episode $i covers $topic, Jetpack Compose performance, and SQLite indexing.",
                "published" to (baseTime + i * 3_600_000L),
                "duration" to (900.0 + (i % 5400)),
                "artwork_url" to null,
                "podcast" to "Podcast Show $subIdx",
                "podcast_artwork_url" to "https://cdn.example.test/sub-$subIdx.jpg",
                "played_at" to if (i % 3 == 0) (baseTime + i * 3_600_000L + 1000L) else null,
                "starred" to if (i % 5 == 0) 1 else 0,
            )
        }
        val playlists = (0 until playlistCount).map { p ->
            val id = if (p == 0) DefaultPlaylistId else "pl-$p"
            val entries = (0 until entriesPerPlaylist).map { e ->
                val epIdx = (p * 137 + e) % episodeCount
                Entry("ep-$epIdx", if (e % 3 == 0) 345.0 + e else 0.0, baseTime + e * 1000L)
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
                edits = emptyList(),
            )
        }
        val downloadRules = (0 until subscriptionCount).map { s ->
            val mode = when (s % 3) {
                0 -> DownloadMode.Never
                1 -> DownloadMode.OnEntry
                else -> DownloadMode.AllNew
            }
            DownloadRule("sub-$s", "device-1", mode, if (mode == DownloadMode.AllNew) 5L else null)
        }
        val episodeStates = (0 until episodeCount).associate { i ->
            val id = "ep-$i"
            id to EpisodeState(
                episodeId = id,
                played = if (i % 3 == 0) Played(baseTime + i, PlayedSource.User) else null,
                starred = i % 5 == 0,
            )
        }
        val state = State(
            playlists = playlists,
            activePlaylistId = DefaultPlaylistId,
            episodeStates = episodeStates,
            views = listOf(View("v-1", "Recent", ViewFilter(), ViewSort.PublishedDesc, 200)),
            downloadRules = downloadRules,
            playbackSettings = PlaybackSettings(1.0, 0.0, 0.0, false),
        )
        return state to (subscriptions to episodes)
    }

    @Test
    fun benchmarkShowNotesColdAndWarm() {
        val notes = (0 until 200).map(::buildLargeShowNote)
        val typography = Typography()
        val links = TextLinkStyles()

        // Verify parity with ShowNotesTest scenarios (full show-notes.html fixture + malformed HTML)
        val fixtureHtml = File("src/androidTest/assets/show-notes.html").readText()
        val fixtureNotes = formatShowNotes(fixtureHtml, typography, links)
        assertTrue(fixtureNotes.text.contains("1. Find a quiet place."))
        assertTrue(fixtureNotes.text.contains("2. Keep the following in mind:"))
        assertTrue(fixtureNotes.text.contains("• Listening can be partial."))
        assertTrue(fixtureNotes.text.contains("3. Return to the conversation."))
        assertTrue(fixtureNotes.spanStyles.any { it.item.fontSize == typography.titleLarge.fontSize })
        assertTrue(fixtureNotes.spanStyles.any { it.item.fontSize == typography.titleMedium.fontSize })
        assertTrue(fixtureNotes.spanStyles.any { it.item.fontWeight == FontWeight.Bold })
        assertTrue(fixtureNotes.spanStyles.any { it.item.fontStyle == FontStyle.Italic })
        assertFalse(fixtureNotes.text.contains("hiddenScript"))
        assertFalse(fixtureNotes.text.contains("hiddenFrame"))
        assertFalse(fixtureNotes.text.contains("remote.png"))
        assertFalse(fixtureNotes.text.contains('\uFFFC'))
        assertEquals(
            listOf("https://example.org/transcript", "https://example.org/research", "mailto:editor@example.org"),
            fixtureNotes.getLinkAnnotations(0, fixtureNotes.length).map { (it.item as LinkAnnotation.Url).url }
        )
        assertTrue(fixtureNotes.text.contains("Unsafe destination"))

        val malformed = formatShowNotes("<h2>Context</h2><p>Keep <strong>reading</p><script>never shown", typography, links)
        assertTrue(malformed.text.contains("Context"))
        assertTrue(malformed.text.contains("Keep reading"))
        assertFalse(malformed.text.contains("never shown"))

        // Warm up JIT slightly on a separate note, then clear cache for genuine cold run
        repeat(5) { formatShowNotes(buildLargeShowNote(1000 + it), typography, links) }
        clearShowNotesCache()

        var sample = EmptyTestAnnotatedString
        val coldNs = measureNanoTime {
            for (html in notes) {
                sample = formatShowNotes(html, typography, links)
            }
        }
        // Verify semantic correctness
        assertTrue(sample.text.contains("Episode 199: Deep Architecture & Systems Review"))
        assertTrue(sample.text.contains("1. Start with measurement & profiling."))
        assertTrue(sample.text.contains("• Precompile regular expressions."))
        assertTrue(sample.text.contains("3. Verify on realistic 8KB payloads."))
        assertTrue(sample.text.contains("Unsafe link text"))
        assertTrue(sample.text.contains("'apostrophes'"))
        assertTrue(sample.text.contains("<angle brackets>"))
        assertFalse(sample.text.contains("hidden_199"))
        assertFalse(sample.text.contains("hiddenFrame"))
        assertFalse(sample.text.contains("pixel-199.png"))
        assertFalse(sample.text.contains('\uFFFC'))
        assertTrue(sample.spanStyles.any { it.item.fontSize == typography.titleLarge.fontSize })
        assertTrue(sample.spanStyles.any { it.item.fontSize == typography.titleMedium.fontSize })
        assertTrue(sample.spanStyles.any { it.item.fontWeight == FontWeight.Bold })
        assertTrue(sample.spanStyles.any { it.item.fontStyle == FontStyle.Italic })
        val urls = sample.getLinkAnnotations(0, sample.length).map { (it.item as LinkAnnotation.Url).url }
        assertTrue(urls.contains("https://example.org/ep/199/transcript"))
        assertTrue(urls.contains("mailto:host199@example.org"))
        assertFalse(urls.any { it.startsWith("javascript:") })

        // Warm cache hits across the 50 most recent notes (cached in 128-entry LruCache)
        val hotNotes = notes.subList(150, 200)
        var warmChars = 0
        val warmNs = measureNanoTime {
            for (i in 0 until 1000) {
                warmChars += formatShowNotes(hotNotes[i % 50], typography, links).length
            }
        }
        assertTrue(warmChars > 0)

        println(String.format(
            Locale.US,
            "[BENCH] showNotes_cold_200x8KB=%.2f ms (%.3f ms/note) | showNotes_warm_1000=%.2f ms (%.4f ms/hit)",
            coldNs / 1e6, coldNs / 1e6 / 200.0, warmNs / 1e6, warmNs / 1e6 / 1000.0
        ))
    }

    @Test
    fun benchmarkRowPresentationAndFormatting() {
        val (state, lists) = buildDataset()
        val (subscriptions, episodes) = lists
        val positions = buildMap {
            for (playlist in state.playlists) for (entry in playlist.entries) {
                val previous = this[entry.episodeId] ?: entry.position
                put(entry.episodeId, maxOf(previous, entry.position))
            }
        }
        val data = ScreenData(state, subscriptions, episodes, hasState = true, hasLibrary = true, episodePositions = positions)

        // Verify duration formatting accuracy across boundaries
        assertEquals("0:00", duration(0.0))
        assertEquals("0:09", duration(9.0))
        assertEquals("12:05", duration(725.0))
        assertEquals("1:02:03", duration(3723.0))

        // Warmup
        for (i in 0 until 50) {
            val row = episodes[i]
            shortDate((row["published"] as Number).toLong())
            duration((row["duration"] as Number).toDouble())
            dateTime((row["published"] as Number).toLong())
        }

        // Measure formatting across 2,000 episodes x 5 passes (10,000 rows)
        var fmtAcc = 0
        val fmtNs = measureNanoTime {
            repeat(5) {
                for (row in episodes) {
                    val pub = (row["published"] as Number).toLong()
                    val dur = (row["duration"] as Number).toDouble()
                    val id = row["id"] as String
                    val pos = data.episodePositions[id] ?: 0.0
                    fmtAcc += shortDate(pub).length
                    fmtAcc += duration(dur).length
                    if (pos > 0) fmtAcc += duration(pos).length
                    fmtAcc += dateTime(pub).length
                }
            }
        }
        assertTrue(fmtAcc > 0)

        // Measure O(1) indexed lookups across 2,000 episodes & 500-entry playlists
        var lookupAcc = 0
        val lookupNs = measureNanoTime {
            repeat(10) {
                // Directory download-rule grouping via ScreenData cached index
                val groupedByMode = data.subscriptionsByDownloadMode("device-1")
                for (pass in 0 until 2) {
                    for (mode in DownloadMode.entries) {
                        lookupAcc += groupedByMode[mode].orEmpty().size
                    }
                }
                // EpisodeDetail playlist membership lookups across 200 episodes
                for (i in 0 until 200) {
                    val epId = episodes[i]["id"] as String
                    lookupAcc += data.playlistEntriesByEpisodeId[epId].orEmpty().size
                }
                // Playlist entry row lookup (500 entries) + playlist resolve
                val playlist = data.state.playlists[0]
                for (entry in playlist.entries) {
                    val resolved = data.playlistsById.getValue(playlist.id)
                    lookupAcc += resolved.entries.size
                }
            }
        }
        assertTrue(lookupAcc > 0)

        println(String.format(
            Locale.US,
            "[BENCH] rowFormatting_10000=%.2f ms | rowLookups_10passes=%.2f ms",
            fmtNs / 1e6, lookupNs / 1e6
        ))
    }

    @Test
    fun benchmarkPlaybackTickProjectionAndRecomposition() {
        val chapters = (0 until 20).map { i -> Chapter(i * 180.0, "Chapter ${i + 1}", null, null) }
        val metadata = PlaybackMetadata(
            episodeId = "ep-1", subscriptionId = "sub-1", title = "Long Podcast Episode",
            podcast = "Systems Podcast", audioUrl = "https://cdn.example.test/ep-1.mp3",
            duration = 3600.0, episodeArtwork = null, podcastArtwork = null,
            chapters = chapters, override = PlaybackSettingsOverride(), playedThreshold = 30.0
        )
        val initial = PlaybackUi(
            playlistId = DefaultPlaylistId, playlistName = "Default", metadata = metadata,
            position = 10.0, duration = 3600.0, playing = true, speed = 1.0f,
            nextCount = 42, sleep = null, error = false, buffering = false
        )
        val app = ApplicationProvider.getApplicationContext<Application>()
        val model = AppModel(app)
        model.playback.value = initial
        model.playbackProgress.value = PlaybackProgress(metadata.episodeId, initial.position, initial.duration)

        var parentRecompositions = 0
        var leafRecompositions = 0

        compose.setContent {
            val current by model.playback.collectAsState()
            SideEffect { parentRecompositions++ }
            Column {
                Text(current?.metadata?.title.orEmpty())
                if (current != null) {
                    IsolatedTickProgressLeaf(current!!.metadata.episodeId, current!!.position, current!!.duration, model.playbackProgress) {
                        leafRecompositions++
                    }
                }
            }
        }
        compose.waitForIdle()
        val initialParent = parentRecompositions
        val initialLeaf = leafRecompositions

        var sameRefCount = 0
        var previousRef = model.playback.value
        val tickNs = measureNanoTime {
            for (tick in 1..200) {
                val nextPos = 10.0 + tick * 0.5 // stays inside chapter 0 (0..180s)
                val chapterIndex = PlaybackPolicy.chapterIndex(metadata.chapters, nextPos)
                val artwork = PlaybackPolicy.artwork(metadata.chapters, nextPos, metadata.episodeArtwork, metadata.podcastArtwork)
                model.updatePlaybackTick(
                    episodeId = metadata.episodeId,
                    position = nextPos,
                    duration = 3600.0,
                    chapterIndex = chapterIndex,
                    artwork = artwork,
                    playing = true,
                    speed = 1.0f,
                    buffering = false,
                    error = false,
                    sleep = null,
                )
                if (model.playback.value === previousRef) sameRefCount++
                previousRef = model.playback.value
                compose.waitForIdle()
            }
        }
        val parentDelta = parentRecompositions - initialParent
        val leafDelta = leafRecompositions - initialLeaf

        // Verify strict tick isolation: non-ticking UI state stays reference-equal and parent never recomposes
        assertEquals("Parent composable should have 0 recompositions on playback ticks", 0, parentDelta)
        assertEquals("PlaybackUi reference must stay identical within same chapter", 200, sameRefCount)
        assertEquals("Leaf progress composable should update on all 200 ticks", 200, leafDelta)

        // Verify chapter crossing DOES update PlaybackUi
        val chapterChanged = model.updatePlaybackTick(
            episodeId = metadata.episodeId,
            position = 200.0, // chapter 1
            duration = 3600.0,
            chapterIndex = PlaybackPolicy.chapterIndex(metadata.chapters, 200.0),
            artwork = PlaybackPolicy.artwork(metadata.chapters, 200.0, metadata.episodeArtwork, metadata.podcastArtwork),
            playing = true,
            speed = 1.0f,
            buffering = false,
            error = false,
            sleep = null,
        )
        assertTrue(chapterChanged)
        assertEquals(1, model.playback.value?.chapterIndex)

        println(String.format(
            Locale.US,
            "[BENCH] playbackTicks_200=%.2f ms | parentRecompositions=%d | leafRecompositions=%d | samePlaybackUiRef=%d/200",
            tickNs / 1e6, parentDelta, leafDelta, sameRefCount
        ))
    }

    @Composable
    private fun IsolatedTickProgressLeaf(
        episodeId: String,
        fallbackPos: Double,
        fallbackDur: Double?,
        progressFlow: MutableStateFlow<PlaybackProgress>,
        onCompose: () -> Unit,
    ) {
        val progress by progressFlow.collectAsState()
        SideEffect { onCompose() }
        val p = if (progress.episodeId == episodeId) progress.position else fallbackPos
        val d = if (progress.episodeId == episodeId) (progress.duration ?: fallbackDur) else fallbackDur
        Text("${duration(p)} / ${duration(d ?: 0.0)}")
    }

    @Test
    fun benchmarkArtworkDecodeDownsampleAndCache() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val sourceBitmap = Bitmap.createBitmap(1024, 1024, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(sourceBitmap)
        val paint = Paint().apply { color = Color.rgb(43, 80, 200) }
        canvas.drawRect(0f, 0f, 1024f, 1024f, paint)
        paint.color = Color.WHITE
        canvas.drawCircle(512f, 512f, 300f, paint)
        val imageBytes = ByteArrayOutputStream().use { out ->
            sourceBitmap.compress(Bitmap.CompressFormat.JPEG, 85, out)
            out.toByteArray()
        }
        sourceBitmap.recycle()

        // Verify inSampleSize math
        assertEquals(8, computeSampleSize(1024, 1024, 128))
        assertEquals(16, computeSampleSize(3000, 3000, 128))
        assertEquals(1, computeSampleSize(128, 128, 128))

        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/art") { exchange ->
            exchange.responseHeaders.add("Content-Type", "image/jpeg")
            exchange.sendResponseHeaders(200, imageBytes.size.toLong())
            exchange.responseBody.use { it.write(imageBytes) }
        }
        server.start()
        try {
            val port = server.address.port
            val libSource = BenchLibrarySource(null)
            File(context.cacheDir, "artwork").deleteRecursively()
            clearArtworkMemoryCache()

            val urls = (0 until 20).map { "http://127.0.0.1:$port/art/$it.jpg" }
            val coldNs = measureNanoTime {
                for (url in urls) {
                    val bmp = fetchArtwork(context, libSource, url, 128, direct = true)
                    assertNotNull("Expected decoded bitmap for $url", bmp)
                    assertTrue("Expected downsampled <= 128px, got ${bmp!!.width}x${bmp.height}", bmp.width <= 128 && bmp.height <= 128)
                }
            }

            val identities = urls.map { "${libSource.key}#$it" }
            var warmHits = 0
            val warmMemNs = measureNanoTime {
                for (i in 0 until 5000) {
                    val id = identities[i % identities.size]
                    val hit = cachedArtwork(id, 128)
                    val avail = availableArtworkEntry(id)
                    if (hit != null && avail != null) warmHits++
                }
            }
            assertEquals(5000, warmHits)

            // Warm fetchArtwork calls now hit memory cache in O(1) without re-decoding from disk
            var fetchWarmHits = 0
            val fetchWarmNs = measureNanoTime {
                for (url in urls) {
                    if (fetchArtwork(context, libSource, url, 128, direct = true) != null) fetchWarmHits++
                }
            }
            assertEquals(20, fetchWarmHits)

            println(String.format(
                Locale.US,
                "[BENCH] artwork_cold_20x1024to128=%.2f ms (%.2f ms/img) | artwork_warmMem_5000=%.2f ms | artwork_fetchWarm_20=%.2f ms",
                coldNs / 1e6, coldNs / 1e6 / 20.0, warmMemNs / 1e6, fetchWarmNs / 1e6
            ))
        } finally {
            server.stop(0)
            clearArtworkMemoryCache()
            File(context.cacheDir, "artwork").deleteRecursively()
        }
    }

    @Test
    fun benchmarkSearchAndFilterDerivation() {
        val (_, lists) = buildDataset(episodeCount = 2000, subscriptionCount = 200)
        val (_, episodes) = lists
        val queries = listOf(
            "q", "qu", "qua", "quan", "quant", "quantu", "quantum",
            "quantum e", "quantum en", "quantum ent", "quantum deep",
            "c", "co", "com", "comp", "compo", "compos", "compose",
            "sqlite", ""
        )

        val index = PodcastEpisodeIndex(episodes)
        // Verify exact semantic equivalence with filterPodcastEpisodes across all queries
        for (q in queries) {
            val expected = filterPodcastEpisodes(episodes, q)
            val actual = index.filter(q).rows
            assertEquals("Mismatch for query '$q'", expected.size, actual.size)
            assertEquals(expected.map { it["id"] }, actual.map { it["id"] })
        }

        var totalShown = 0
        val filterNs = measureNanoTime {
            repeat(5) {
                for (q in queries) {
                    val display = index.filter(q)
                    totalShown += display.rows.size + display.keys.size + display.selectionOrder.size
                }
            }
        }
        assertTrue(totalShown > 0)

        println(String.format(
            Locale.US,
            "[BENCH] searchFilter_100queries_2000eps=%.2f ms (%.3f ms/query)",
            filterNs / 1e6, filterNs / 1e6 / 100.0
        ))
    }

    private companion object {
        val EmptyTestAnnotatedString = androidx.compose.ui.text.AnnotatedString("")
    }
}
