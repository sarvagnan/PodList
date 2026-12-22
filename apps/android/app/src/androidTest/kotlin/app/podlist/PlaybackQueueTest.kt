package app.podlist

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import app.podlist.data.PullPage
import app.podlist.domain.*
import java.io.Closeable
import java.net.InetAddress
import java.net.ServerSocket
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.concurrent.thread
import org.junit.After
import org.junit.Assert.*
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** The real player service and database, with silent generated audio from a loopback host. */
@RunWith(AndroidJUnit4::class)
class PlaybackQueueTest {
    @get:Rule val compose = createAndroidComposeRule<MainActivity>()
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val model get() = (instrumentation.targetContext.applicationContext as PodListApplication).model
    private val host = WavHost()
    private val db get() = checkNotNull(model.session.value).db

    @Before fun library() {
        assumeTrue("Needs the runner that clears storage", instrumentation is PodListTestRunner)
        await("start") { !model.starting.value }
        if (model.session.value == null) onMain { model.startOnPhone() }
        await("session") { model.session.value != null }
    }
    @After fun close() {
        if (model.playback.value?.active == true) onMain { model.togglePlayback() }
        host.close()
    }

    private fun onMain(action: () -> Unit) = instrumentation.runOnMainSync(action)
    private fun await(what: String, seconds: Int = 15, condition: () -> Boolean) {
        val until = System.nanoTime() + seconds * 1_000_000_000L
        while (!condition()) {
            if (System.nanoTime() > until) fail("Timed out: $what. Playing ${loaded()} at ${position()}, ${db.loadState().playlists.first()}")
            Thread.sleep(50)
        }
    }
    private fun loaded() = model.playback.value?.metadata?.episodeId
    private fun position() = model.currentPlaybackPosition(-1.0)
    private fun played(id: String) = db.loadState().episodeStates[id]?.played != null
    private fun entries() = db.loadState().playlists.first { it.id == DefaultPlaylistId }
    private fun playing(id: String) = await("$id plays") { loaded() == id && model.playback.value?.playing == true && model.playbackProgress.value.episodeId == id }

    /** Fresh ids per test, because the process keeps one database. */
    private fun queue(prefix: String, seconds: Double, keep: Boolean = false): List<String> {
        val at = System.currentTimeMillis()
        val ids = listOf("one", "two", "three", "four").map { "$prefix-$it" }
        db.upsertLibrary(listOf(Subscription(prefix, "http://127.0.0.1/$prefix", prefix, null, null, null, at, null, null, PlaybackSettingsOverride())),
            ids.map { Episode(it, prefix, it, it, "", at, seconds, host.url(it, seconds), null, emptyList(), null) })
        val old = entries().entries.map { Change.RemoveEntry(DefaultPlaylistId, it.episodeId) }
        db.recordAll(old + Change.SetClearOnPlayed(DefaultPlaylistId, !keep) + ids.map { Change.AddEntry(DefaultPlaylistId, it, Placement.Last) }, at)
        onMain { model.revision.value++ }
        return ids
    }
    private fun nearTheEnd(id: String, at: Double) {
        onMain { model.playEntry(DefaultPlaylistId, id) }
        playing(id)
        onMain { model.seek(at, id) }
        await("$id is Played near its end") { played(id) }
    }

    @Test fun reorderingNearTheEndPlaysTheEntryNowOnTop() {
        for (keep in listOf(false, true)) {
            val (one, two, three, _) = queue("move-$keep", 45.0, keep)
            nearTheEnd(one, 38.0)
            assertEquals("Played moves the Cursor before the audio ends", two, entries().cursor)
            assertEquals("The rest of the Episode still plays", one, loaded())
            db.record(Change.MoveEntry(DefaultPlaylistId, two, three), System.currentTimeMillis())
            onMain { model.revision.value++ }
            playing(three)
            assertEquals(three, entries().cursor)
            assertTrue("Started from its own beginning, at ${position()}", position() < 5)
            assertFalse(played(two) || played(three))
        }
    }

    @Test fun desktopFinishesLoadedEntryThenPhoneMovesItsSuccessor() {
        val (hoop, bill, robot, zach) = queue("handoff", 90.0)
        val id = DefaultPlaylistId
        db.recordAll(listOf(Change.RemoveEntry(id, robot), Change.RemoveEntry(id, zach)), System.currentTimeMillis())
        onMain { model.playEntry(id, hoop) }
        playing(hoop)
        // Pull a remote completion while the phone still has the original audio.
        val at = System.currentTimeMillis()
        db.commitPull(PullPage(10, db.loadState(), listOf(
            Operation("desktop-end", "desktop", 1, at, Change.MarkPlayed(hoop, PlayedSource.Playback(id))),
            Operation("desktop-position", "desktop", 2, at + 1, Change.ReportPosition(id, bill, 42.0, at + 1))
        )), db.outbox())
        assertEquals(bill, entries().cursor)
        db.recordAll(listOf(Change.AddEntry(id, robot, Placement.Next), Change.AddEntry(id, zach, Placement.Next),
            Change.MoveEntry(id, robot, bill), Change.MoveEntry(id, bill, zach)), at + 2)
        assertEquals(listOf(robot, zach, bill), entries().entries.map { it.episodeId })
        onMain { model.revision.value++; model.seek(85.0, hoop) }
        await("the next Episode") { loaded() != hoop && model.playback.value?.playing == true }
        assertEquals(robot, loaded())
        assertEquals(robot, entries().cursor)
        assertEquals(42.0, entries().entries.single { it.episodeId == bill }.position, 0.001)
        assertEquals(1, entries().history.count { it.episodeId == hoop })
    }

    @Test fun seeksAimedAtTheEndedEpisodeNeverLandInTheNextOne() {
        val (one, two) = queue("seek", 45.0)
        nearTheEnd(one, 43.0)
        playing(two)
        onMain { repeat(3) { model.seek(44.0, one) } }
        Thread.sleep(1500)
        assertEquals(two, loaded())
        assertTrue("Stayed near the start, at ${position()}", position() < 10)
        assertFalse(played(two))
    }

    @Test fun markingUnplayedInTheLastSecondsIsKeptAndStillAdvancesOnce() {
        val (one, two) = queue("undo", 45.0)
        nearTheEnd(one, 38.0)
        db.record(Change.MarkUnplayed(one), System.currentTimeMillis())
        onMain { model.revision.value++ }
        playing(two)
        assertFalse("The listener's own choice stands", played(one))
        Thread.sleep(1500)
        assertEquals(two, loaded())
    }

    @Test fun audioLongerThanListedPlaysToItsRealEnd() {
        val (one, two) = queue("long", 45.0)
        val at = System.currentTimeMillis()
        db.upsertLibrary(emptyList(), listOf(Episode(one, "long", one, one, "", at, 20.0, host.url(one, 45.0), null, emptyList(), null)))
        onMain { model.revision.value++; model.playEntry(DefaultPlaylistId, one) }
        playing(one)
        onMain { model.seek(35.0, one) }
        await("past the listed 20 seconds") { loaded() == one && position() > 36 }
        playing(two)
        assertTrue(played(one))
        assertFalse(played(two))
    }

    @Test fun draggingAPausedPlayerToTheEndDoesNotStartTheNextEntry() {
        val (one, two) = queue("paused", 45.0)
        onMain { model.playEntry(DefaultPlaylistId, one) }
        playing(one)
        onMain { model.togglePlayback() }
        await("paused") { model.playback.value?.playing == false }
        onMain { model.seek(45.0, one) }
        Thread.sleep(1500)
        assertEquals(one, loaded())
        assertEquals(false, model.playback.value?.active)
        onMain { model.togglePlayback() }
        playing(two)
        assertTrue(played(one))
    }

    @Test fun changingSpeedKeepsTheStreamPlayingWithoutASeekOrRetry() {
        val (one) = queue("speed", 300.0)
        onMain { model.playEntry(DefaultPlaylistId, one) }
        playing(one)
        await("initial progress") { position() > 1.0 }
        fun click(label: String) {
            val trigger = hasContentDescription(label, substring = true) and hasClickAction()
            compose.waitUntil(10_000) { compose.onAllNodes(trigger).fetchSemanticsNodes().size == 1 }
            compose.onNode(trigger).performClick()
        }
        click("Now Playing:")
        click("Speed ")
        val slider = SemanticsMatcher("playback rate") {
            it.config.getOrNull(SemanticsProperties.ProgressBarRangeInfo)?.range == 0.5f..3f
        }
        compose.waitUntil(10_000) { compose.onAllNodes(slider).fetchSemanticsNodes().size == 1 }
        fun edits() = db.query("SELECT operation FROM local_operation").count {
            Operation.decode(it["operation"] as String).change is Change.SetPlaybackSettings
        }
        val initial = edits()
        val start = position()
        compose.onNode(slider).performTouchInput {
            swipe(center.copy(x = width * 0.2f), centerRight, durationMillis = 600)
        }
        await("speed slider persisted and playing") {
            model.playback.value?.speed == 3f && position() > start + 1 && db.loadState().playbackSettings.speed == 3.0
        }
        for (rate in listOf(2.0, 1.25, 0.75, 1.0)) {
            val before = position()
            onMain { model.setGlobalSpeed(rate, currentPodcastHasOverride = false) }
            await("continued playback at ${rate}x", seconds = 6) {
                val state = model.playback.value
                state?.speed == rate.toFloat() && state.playing && position() >= before + 1.0
            }
            assertEquals(one, loaded())
            assertTrue("Unexpected seek at ${rate}x", position() < before + 10)
        }
        await("speed persisted") { db.loadState().playbackSettings.speed == 1.0 }
        assertEquals("One change per drag or tap", initial + 5, edits())
    }

    @Test fun goingBackReusesAudioThatWasAlreadyStreamed() {
        val (one) = queue("back", 1200.0)
        onMain { model.playEntry(DefaultPlaylistId, one) }
        playing(one)
        // Two places too far apart to stay in memory together.
        for (at in listOf(300.0, 800.0)) {
            onMain { model.seek(at, one) }
            await("plays at $at") { position() in at + 1..at + 15 && model.playback.value?.playing == true }
            Thread.sleep(1500)
        }
        host.requests.clear()
        host.offline = true
        onMain { model.seek(301.0, one) }
        await("plays the earlier part without the host") { position() in 302.0..316.0 && model.playback.value?.playing == true }
        host.offline = false
        assertFalse("Fetched again: ${host.requests}", host.requests.any { it.first == one && it.second in host.byte(290.0)..host.byte(310.0) })
    }

    @Test fun theNextEntryIsFetchedEarlyWithoutTouchingIt() {
        val (one, two, three) = queue("early", 100.0)
        host.requests.clear()
        onMain { model.playEntry(DefaultPlaylistId, one) }
        playing(one)
        val metered = instrumentation.targetContext.getSystemService(android.net.ConnectivityManager::class.java).isActiveNetworkMetered
        assumeTrue("Prefetching needs an unmetered network", !metered)
        await("the next Entry's audio is requested", 40) { host.requests.any { it.first == two } }
        assertEquals(one, loaded())
        assertFalse(host.requests.any { it.first == three })
        assertFalse(played(two))
        assertEquals(0.0, entries().entries.first { it.episodeId == two }.position, 0.0)
        // A move changes which one is next.
        db.record(Change.MoveEntry(DefaultPlaylistId, three, one), System.currentTimeMillis())
        onMain { model.revision.value++ }
        await("the new next Entry is requested") { host.requests.any { it.first == three } }
        assertEquals(one, loaded())
    }

    /** Opt-in recording, see README. Exercise the full Media3 and database path, including
     * the gap between the Played threshold and real EOF. No publisher requests in the test. */
    @Test fun countryAtDoubleSpeedAdvancesAndStopsAccountingAtEof() {
        val assets = instrumentation.context.assets
        assumeTrue("Supply robot370.mp3 with podlistPlaybackFixtures", assets.list("")?.contains("robot370.mp3") == true)
        val bytes = assets.open("robot370.mp3").use { it.readBytes() }
        assertEquals("fbd54d8b7a5ab0785e0672b381cf8a931ff174bf71088338c526dc83a247f119",
            java.security.MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) })
        val (one, two) = queue("country", 348.0)
        val at = System.currentTimeMillis()
        val source = Subscription("superfeed", "http://127.0.0.1/super", "Superfeed", null, null, null, at,
            null, null, PlaybackSettingsOverride(speed = 2.0))
        val episode = Episode(one, source.id, "370", "Country", "", at, 348.0, host.mp3(bytes), null, emptyList(), null)
        val direct = source.copy(id = "direct", feedUrl = "http://127.0.0.1/direct", title = "Robot or Not?")
        val copy = episode.copy(id = "direct-370", subscriptionId = direct.id)
        db.upsertLibrary(listOf(source, direct), listOf(episode, copy))
        onMain { model.revision.value++; model.restorePlayback() }
        await("player service") { model.playbackHost != null }
        onMain {
            (model.playbackHost as PlaybackService).sessions.first().player.volume = 0f
            model.playEntry(DefaultPlaylistId, one)
        }
        playing(one)
        val start = System.nanoTime()
        fun elapsed() = (System.nanoTime() - start) / 1e9
        fun listened() = db.loadState().listeningLog.orEmpty().values.sumOf { it[source.id] ?: 0.0 }
        assertEquals(2f, model.playback.value!!.speed)
        await("Played threshold", 185) { played(one) }
        val threshold = elapsed()
        val thresholdPosition = position()
        await("automatic handoff", 30) { loaded() == two }
        val end = elapsed()
        playing(two)
        val seconds = listened()
        android.util.Log.i("PlaybackQueueTest", "Country threshold=$threshold position=$thresholdPosition end=$end listened=$seconds")
        assertTrue("Played at $thresholdPosition", thresholdPosition in 316.0..323.0)
        assertTrue("Handoff at $end seconds", end in 169.0..190.0)
        assertTrue("Post-threshold duration ${end - threshold}", end - threshold in 12.0..20.0)
        assertTrue("Listened $seconds", seconds in 171.0..175.0)
        assertTrue("The direct feed also shows Played", played(copy.id))
        assertTrue(db.loadState().listeningLog.orEmpty().values.none { direct.id in it })
        assertEquals(1, entries().history.count { it.episodeId == one })
        Thread.sleep(2000)
        assertEquals(seconds, listened(), 0.001)
        assertEquals(two, entries().cursor)
    }

    /** Generated 8 kHz mono 16-bit silence or a supplied MP3, with ranges. */
    private class WavHost : Closeable {
        @Volatile private var recording: ByteArray? = null
        fun mp3(bytes: ByteArray): String {
            recording = bytes
            return "http://127.0.0.1:${socket.localPort}/recording/robot370.mp3"
        }
        private val socket = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
        val requests = CopyOnWriteArrayList<Pair<String, Long>>()
        @Volatile var offline = false
        fun byte(seconds: Double) = 44 + (seconds * 16_000).toLong()
        fun url(id: String, seconds: Double) = "http://127.0.0.1:${socket.localPort}/$id/${seconds.toInt()}.wav"
        init {
            thread(isDaemon = true) {
                while (!socket.isClosed) {
                    val client = runCatching { socket.accept() }.getOrNull() ?: break
                    thread(isDaemon = true) { runCatching { client.use { connection ->
                        val lines = generateSequence(connection.getInputStream().bufferedReader()::readLine).takeWhile { it.isNotEmpty() }.toList()
                        val (_, id, file) = lines.first().split(' ')[1].split('/')
                        val mp3 = if (file == "robot370.mp3") checkNotNull(recording) else null
                        val size = if (mp3 == null) file.removeSuffix(".wav").toInt() * 16_000 else 0
                        val total = mp3?.size?.toLong() ?: (44L + size)
                        val range = lines.find { it.startsWith("Range:", true) }?.substringAfter("bytes=")?.split('-')
                        val from = range?.get(0)?.trim()?.toLong() ?: 0L
                        val to = range?.get(1)?.trim()?.toLongOrNull()?.coerceAtMost(total - 1) ?: (total - 1)
                        requests += id to from
                        if (offline) return@use
                        val header = ByteBuffer.allocate(44).order(ByteOrder.LITTLE_ENDIAN).put("RIFF".toByteArray()).putInt(36 + size)
                            .put("WAVEfmt ".toByteArray()).putInt(16).putShort(1).putShort(1).putInt(8000).putInt(16_000).putShort(2).putShort(16)
                            .put("data".toByteArray()).putInt(size).array()
                        connection.getOutputStream().apply {
                            val status = if (range == null) "200 OK" else "206 Partial Content\r\nContent-Range: bytes $from-$to/$total"
                            val mime = if (mp3 == null) "audio/wav" else "audio/mpeg"
                            write("HTTP/1.1 $status\r\nContent-Type: $mime\r\nETag: \"$id\"\r\nContent-Length: ${to - from + 1}\r\nConnection: close\r\n\r\n".toByteArray())
                            if (mp3 != null) {
                                write(mp3, from.toInt(), (to - from + 1).toInt())
                                return@apply
                            }
                            var at = from
                            val block = ByteArray(16_384)
                            while (at <= to) {
                                val count = minOf(block.size.toLong(), to - at + 1).toInt()
                                block.fill(0)
                                for (i in 0 until count) if (at + i < 44) block[i] = header[(at + i).toInt()]
                                write(block, 0, count)
                                at += count
                            }
                            flush()
                        }
                    } } }
                }
            }
        }
        override fun close() = socket.close()
    }
}
