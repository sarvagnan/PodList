@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import android.os.Looper
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.SimpleBasePlayer
import app.podlist.data.*
import app.podlist.domain.*
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import java.io.File
import java.util.TimeZone
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import org.junit.After
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import uniffi.podlist_core_ffi.CoreFailureReason
import uniffi.podlist_core_ffi.CorePlaybackContract
import uniffi.podlist_core_ffi.CorePlaybackInput
import uniffi.podlist_core_ffi.CorePrefetchDecision
import uniffi.podlist_core_ffi.CoreSleepRequest
import uniffi.podlist_core_ffi.CoreSleepStatus
import uniffi.podlist_core_ffi.CoreTransportEvent

/** Media3's own listener and masking rules, with audio that moves only when a test says so. */
private class FakePlayer : SimpleBasePlayer(Looper.getMainLooper()) {
    val calls = mutableListOf<String>()
    private var items = emptyList<MediaItem>()
    private var wanted = false
    private var reason = PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST
    private var phase = STATE_IDLE
    private var suppression = PLAYBACK_SUPPRESSION_REASON_NONE
    private var error: PlaybackException? = null
    private var rate = PlaybackParameters.DEFAULT
    /** Everything but asking again to play or pause. */
    val disruptions get() = calls.filter { it != "play" && it != "pause" }
    var at = 0.0
    var length: Double? = null

    override fun getState(): State = State.Builder()
        .setAvailableCommands(Player.Commands.Builder().addAllCommands().build())
        .setPlaylist(items.map { item ->
            MediaItemData.Builder(item.mediaId).setMediaItem(item).setIsSeekable(true)
                .setDurationUs(length?.let { (it * 1e6).toLong() } ?: C.TIME_UNSET).build()
        })
        .setPlayWhenReady(wanted, reason).setPlaybackState(phase).setPlaybackSuppressionReason(suppression).setPlayerError(error).setPlaybackParameters(rate)
        .setContentPositionMs((at * 1000).toLong()).build()

    private fun done(call: String, change: () -> Unit): ListenableFuture<*> {
        calls += call
        change()
        return Futures.immediateVoidFuture()
    }
    override fun handleSetMediaItems(mediaItems: MutableList<MediaItem>, startIndex: Int, startPositionMs: Long) =
        done(if (mediaItems.isEmpty()) "clear" else "open ${mediaItems.single().mediaId} at ${startPositionMs / 1000.0}") {
            items = mediaItems.toList(); at = startPositionMs.coerceAtLeast(0) / 1000.0
            if (phase != STATE_IDLE) phase = if (items.isEmpty()) STATE_ENDED else STATE_BUFFERING
        }
    override fun handleRemoveMediaItems(fromIndex: Int, toIndex: Int) = done("clear") { items = emptyList(); at = 0.0 }
    override fun handlePrepare() = done("prepare") { error = null; phase = if (items.isEmpty()) STATE_ENDED else STATE_BUFFERING }
    override fun handleStop() = done("stop") { phase = STATE_IDLE }
    override fun handleSetPlayWhenReady(playWhenReady: Boolean) = done(if (playWhenReady) "play" else "pause") {
        wanted = playWhenReady; reason = PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST
    }
    override fun handleSeek(mediaItemIndex: Int, positionMs: Long, seekCommand: Int) = done("seek ${positionMs / 1000.0}") {
        at = positionMs / 1000.0
        if (phase != STATE_IDLE) phase = STATE_BUFFERING
    }
    override fun handleSetPlaybackParameters(playbackParameters: PlaybackParameters) = done("speed ${playbackParameters.speed}") { rate = playbackParameters }

    fun become(state: Int) { phase = state; invalidateState() }
    fun suppress(on: Boolean) {
        suppression = if (on) PLAYBACK_SUPPRESSION_REASON_TRANSIENT_AUDIO_FOCUS_LOSS else PLAYBACK_SUPPRESSION_REASON_NONE
        invalidateState()
    }
    fun pausedBySystem(why: Int) { wanted = false; reason = why; invalidateState() }
    fun fail(code: Int = PlaybackException.ERROR_CODE_IO_NETWORK_CONNECTION_FAILED) {
        error = PlaybackException("test", null, code); phase = STATE_IDLE; invalidateState()
    }
}

/** The adapter as the service wires it: the Rust contract, one queue, the ordered writer and a real database. */
private class Rig(private val file: File, val duration: Double?, clear: Boolean = true) : AutoCloseable {
    var now = 1_800_000_000_000L
    val db = LocalDatabase(file.path)
    val player = FakePlayer()
    val saved = mutableListOf<Change>()
    val loads = mutableListOf<String>()
    var failWrites = 0
    /** Holds the writer back until the test lets it go. */
    var gate: CountDownLatch? = null
    var paused = 0
    private val application = CoroutineScope(SupervisorJob())
    private val writes = PlaybackWrites(application) { }
    private val contract = CorePlaybackContract()
    private val heard = ArrayDeque<Heard>()
    /** Keep callbacks undelivered, as if they were still behind something in the queue. */
    val held = mutableListOf<Heard>()
    var hold = false
    @Volatile var finished: FinishedEntry? = null
    var sources = listOf("https://host/a", "https://proxy/a")
    val transport = Media3Transport(player, { now }, { source, _ ->
        MediaItem.Builder().setMediaId(source).setUri(source).build()
    }, pausing = { paused++ }, interrupted = { interrupted = true }, heard = { if (hold) held += it else heard += it })
    var interrupted = false
    val coordinator: PlaybackCoordinator = PlaybackCoordinator(contract, transport, { now }, ::store, { now }) { play ->
        val entry = checkNotNull(coordinator().entry)
        writes.submit { db.completeEntry(entry.playlistId, entry.episodeId, finished, now) }.await()
        load(play)
    }
    private fun coordinator() = coordinator
    val status get() = checkNotNull(coordinator.status)

    init {
        db.ensureState()
        db.setMeta("serverProtocolVersion", "14")
        if (db.loadState().playlists.single().entries.isEmpty()) {
            db.upsertLibrary(listOf(Subscription("sub", "https://test/feed", "Feed", null, null, null, 0, null, null, PlaybackSettingsOverride())),
                listOf("a", "b", "c").map { Episode(it, "sub", it, it, "", 0, duration, "https://host/$it", null, emptyList(), null) })
            db.recordAll(listOf(Change.SetClearOnPlayed(DefaultPlaylistId, clear), Change.AddEntry(DefaultPlaylistId, "a", Placement.Now),
                Change.AddEntry(DefaultPlaylistId, "b", Placement.Last), Change.AddEntry(DefaultPlaylistId, "c", Placement.Last)), 1)
        }
        player.length = duration
    }

    private fun store(changes: List<Change>, @Suppress("UNUSED_PARAMETER") prompt: Boolean): Deferred<Unit>? {
        if (changes.isEmpty()) return null
        return writes.submit {
            gate?.let { check(it.await(10, TimeUnit.SECONDS)) }
            if (failWrites > 0) { failWrites--; error("Disk full") }
            db.recordPlayback(changes, now)?.let { finished = it }
            saved += changes
        }
    }

    fun playlist() = db.loadState().playlists.single()
    fun load(play: Boolean) {
        val target = PlaybackPolicy.target(db.loadState())
        if (target == null) { coordinator.stop(); return }
        val metadata = db.playbackMetadata(target.entry.episodeId)
        loads += target.entry.episodeId
        finished = null
        transport.prepare(sources.map { it.dropLast(1) + target.entry.episodeId })
        coordinator.load(LoadedEntry(target.playlist.id, metadata.episodeId, metadata.subscriptionId, metadata.playedThreshold),
            target.entry.position, 1.0, metadata.duration, play)
    }
    fun pump() {
        while (true) {
            shadowOf(Looper.getMainLooper()).idle()
            val next = heard.removeFirstOrNull() ?: return
            runBlocking { coordinator.hear(next) }
        }
    }
    fun send(input: CorePlaybackInput) { runBlocking { coordinator.send(input) }; pump() }
    fun run(action: suspend PlaybackCoordinator.() -> Unit) { runBlocking { coordinator.action() }; pump() }
    fun ready() { player.become(Player.STATE_READY); pump() }
    /** Loads the Cursor's Entry and opens its audio. */
    fun start() { load(play = true); pump(); ready() }
    /** Half-second ticks, as in the service. [move] is how far the audio got by then. */
    fun play(seconds: Double, end: Double? = null, move: (elapsed: Double) -> Double = { it * status.speed }) {
        val from = player.at
        val began = now
        repeat((seconds * 2).toInt()) {
            now += 500
            player.at = from + move((now - began) / 1000.0)
            player.become(player.playbackState)
            transport.tick(end)
            coordinator.tick()
            pump()
            if (!player.isPlaying) return
        }
    }
    fun end() { player.become(Player.STATE_ENDED); pump() }
    fun listened() = db.loadState().listeningLog.orEmpty().values.sumOf { it.values.sum() }
    fun written() = runBlocking { writes.submit { }.await() }
    fun positions() = saved.filterIsInstance<Change.ReportPosition>().map { it.position }
    fun played(id: String) = db.outbox().count { (it.change as? Change.FinishEntry)?.episodeId == id }
    override fun close() {
        gate?.countDown()
        coordinator.stop()
        written()
        contract.close()
        application.cancel()
        db.close()
    }
}

@RunWith(RobolectricTestRunner::class)
class PlaybackCoordinatorTest {
    @get:Rule val folder = TemporaryFolder()
    private val rigs = mutableListOf<Rig>()
    private fun rig(duration: Double? = 100.0, name: String = "library", clear: Boolean = true) =
        Rig(File(folder.root, "$name.db"), duration, clear).also { rigs += it }
    @After fun close() { rigs.asReversed().forEach { runCatching { it.close() } } }

    @Test fun unknownLengthResumesAfterARestartAndIsPlayedOnlyAtItsEnd() {
        val first = rig(duration = null)
        first.start()
        first.play(40.0)
        assertNull(first.status.duration)
        first.close()
        rigs.clear()

        val rig = rig(duration = null)
        assertEquals(40.0, rig.playlist().entries.first().position, 0.0)
        rig.load(play = false)
        rig.pump()
        assertEquals("A restored Entry fetches nothing", listOf("open https://host/a at 40.0"), rig.player.disruptions)
        rig.send(CorePlaybackInput.Play)
        rig.ready()
        rig.play(20.0)
        assertEquals(60.0, rig.status.position, 0.0)
        assertFalse(rig.status.finished)
        assertTrue("Never goes back to the start: ${rig.player.calls}", rig.player.calls.none { it.startsWith("seek") })
        rig.end()
        assertEquals(1, rig.played("a"))
        assertEquals(listOf("a", "b"), rig.loads)
        assertEquals("Both sessions count once", 60.0, rig.listened(), 0.01)
    }

    @Test fun speedChangesOnlySetTheSpeedAndLoseNoListening() {
        val rig = rig(duration = 1000.0)
        rig.start()
        rig.player.calls.clear()
        var seconds = 0.0
        for (speed in listOf(2.0, 1.25, 0.5, 3.0, 1.0)) {
            rig.play(7.0)
            seconds += 7
            val before = rig.player.at
            rig.send(CorePlaybackInput.SetSpeed(speed))
            assertTrue(rig.player.isPlaying)
            assertEquals(before, rig.status.position, 0.0)
            assertFalse(rig.status.buffering)
        }
        assertEquals(listOf("speed 2.0", "speed 1.25", "speed 0.5", "speed 3.0", "speed 1.0"), rig.player.calls)
        rig.send(CorePlaybackInput.Pause)
        rig.written()
        assertEquals(seconds, rig.listened(), 0.01)
    }

    @Test fun flushesAndLateDetailsReachNeitherThePlayerNorTheSleepTimer() {
        val rig = rig(duration = 1000.0)
        rig.start()
        rig.run { sleep(CoreSleepRequest.ChapterEnd(listOf(0.0, 100.0))) }
        rig.play(7.0)
        rig.player.calls.clear()
        val load = rig.status.load
        // The player's clock stands still for a moment and catches up after the flushes.
        rig.now += 1_000
        rig.run { flush() }
        rig.run { flush() }
        rig.written()
        assertEquals(listOf(7.0), rig.positions())
        rig.player.at = 8.0
        rig.run { catalogued("sub", 985.0, 1000.0) }
        rig.run { catalogued("sub", 985.0, 990.0) }
        assertFalse(rig.status.finished)
        assertEquals("The player's own duration stays", 1000.0, rig.status.duration!!, 0.0)
        rig.play(12.0)
        rig.run { catalogued("sub", 970.0, 1000.0) }
        rig.play(20.0)
        rig.run { flush() }
        rig.written()
        assertEquals(1, rig.played("a"))
        assertEquals(40.0, rig.status.position, 0.0)
        assertEquals("The stood still second counts at most once", 39.0, rig.listened(), 1.01)
        assertEquals(CoreSleepStatus.ChapterEnd(100.0), rig.status.sleep)
        assertEquals(load, rig.status.load)
        assertEquals(emptyList<String>(), rig.player.calls)
        assertTrue(rig.player.isPlaying)
    }

    @Test fun rapidSeeksWhileBufferingLandOnTheLastOne() {
        val rig = rig(duration = 1000.0)
        rig.start()
        rig.play(5.0)
        rig.player.become(Player.STATE_BUFFERING)
        rig.pump()
        assertTrue(rig.status.buffering && rig.status.playing)
        // What the player says from before each seek arrives after the last one.
        rig.hold = true
        rig.player.become(Player.STATE_READY)
        shadowOf(Looper.getMainLooper()).idle()
        for (target in listOf(300.0, 20.0, 700.0)) rig.send(CorePlaybackInput.Seek(target))
        rig.hold = false
        val late = rig.held.toList()
        assertTrue("$late", late.any { heard -> heard.events.any { it is CoreTransportEvent.State } })
        late.forEach { rig.run { hear(it) } }
        assertEquals(700.0, rig.status.position, 0.0)
        rig.ready()
        rig.play(5.0)
        rig.send(CorePlaybackInput.Pause)
        rig.written()
        assertEquals(705.0, rig.status.position, 0.0)
        assertEquals(705.0, rig.playlist().entries.first().position, 0.0)
        assertEquals(listOf("seek 300.0", "seek 20.0", "seek 700.0"), rig.player.calls.filter { it.startsWith("seek") })
        assertEquals("Only what was heard", 10.0, rig.listened(), 0.01)
        assertTrue("${rig.positions()}", rig.positions().none { it == 0.0 })
    }

    @Test fun nothingFromTheReplacedEntryCounts() {
        val rig = rig()
        rig.start()
        rig.play(5.0)
        rig.hold = true
        rig.player.at = 100.0
        rig.player.become(Player.STATE_ENDED)
        shadowOf(Looper.getMainLooper()).idle()
        rig.hold = false
        assertTrue(rig.held.any { CoreTransportEvent.Ended in it.events })
        rig.db.record(Change.SetCursor(DefaultPlaylistId, "c"), rig.now)
        rig.run { flush() }
        rig.load(play = true)
        rig.held.toList().forEach { rig.run { hear(it) } }
        rig.ready()
        assertEquals(listOf("a", "c"), rig.loads)
        assertEquals("c" to 0.0, rig.status.episodeId to rig.status.position)
        assertEquals(0, rig.played("a") + rig.played("c"))
    }

    @Test fun playedIsStoredBeforeTheNextEntryLoadsExactlyOnce() = runBlocking {
        val rig = rig()
        rig.start()
        rig.play(60.0)
        rig.written()
        val gate = CountDownLatch(1)
        rig.gate = gate
        rig.hold = true
        rig.player.at = 100.0
        rig.player.become(Player.STATE_ENDED)
        repeat(3) { rig.transport.tick(null) }
        shadowOf(Looper.getMainLooper()).idle()
        rig.hold = false
        // The queue: the end is said four times, then the listener pauses.
        val queue = async {
            rig.held.forEach { rig.coordinator.hear(it) }
            rig.coordinator.send(CorePlaybackInput.Pause)
        }
        repeat(5) { yield() }
        assertFalse(queue.isCompleted)
        assertEquals("Still waiting for the write", listOf("a"), rig.loads)
        assertEquals("a", rig.playlist().cursor)
        gate.countDown()
        queue.await()
        rig.pump()
        assertEquals(listOf("a", "b"), rig.loads)
        assertEquals("b", rig.playlist().cursor)
        assertEquals(1, rig.played("a"))
        assertEquals(1, rig.playlist().history.count { it.episodeId == "a" })
        assertFalse("The pause belongs to what plays now", rig.player.playWhenReady)
    }

    @Test fun aMoveNearTheEndDecidesWhatIsNext() {
        for (clear in listOf(true, false)) {
            val rig = rig(name = "move-$clear", clear = clear)
            rig.start()
            rig.play(75.0)
            rig.written()
            assertTrue(rig.status.finished)
            assertTrue("Finish the local audio tail even after a pause", rig.coordinator.holdLoaded(false))
            assertEquals("Played moves the Cursor before the audio ends", "b", rig.playlist().cursor)
            assertEquals(listOf("a"), rig.loads)
            rig.db.record(Change.MoveEntry(DefaultPlaylistId, "b", "c"), rig.now)
            rig.end()
            assertEquals(listOf("a", "c"), rig.loads)
            assertEquals("c", rig.playlist().cursor)
            assertEquals(1, rig.played("a"))
            assertTrue("After Played only listening is reported: ${rig.positions()}", rig.positions().all { it <= 70 })
        }
    }

    @Test fun aFailedWriteStaysOnTheEntryAndPlayTriesAgain() {
        val rig = rig()
        rig.start()
        rig.play(60.0)
        rig.written()
        rig.failWrites = 1
        rig.player.at = 100.0
        assertThrows(IllegalStateException::class.java) { rig.end() }
        assertTrue(rig.coordinator.stuck)
        assertEquals(listOf("a"), rig.loads)
        assertEquals("a", rig.playlist().cursor)
        // Nothing the player still says moves on by itself.
        rig.player.become(Player.STATE_ENDED)
        rig.transport.tick(null)
        rig.pump()
        assertEquals(listOf("a"), rig.loads)
        rig.run { retryFinish() }
        assertFalse(rig.coordinator.stuck)
        assertEquals(listOf("a", "b"), rig.loads)
        assertEquals(1, rig.played("a"))
    }

    @Test fun anotherSourceContinuesInPlaceAndTheLastFailureWaitsForPlay() {
        val rig = rig(duration = 1000.0)
        rig.start()
        rig.play(5.0)
        rig.player.fail()
        rig.pump()
        assertNull(rig.status.failure)
        assertTrue(rig.player.playWhenReady)
        assertEquals("open https://proxy/a at 5.0", rig.player.calls.last { it.startsWith("open") })
        rig.ready()
        rig.play(5.0)
        rig.player.fail(PlaybackException.ERROR_CODE_DECODING_FAILED)
        rig.pump()
        assertEquals(CoreFailureReason.MEDIA, rig.status.failure)
        assertFalse(rig.player.playWhenReady)
        rig.written()
        assertEquals(10.0, rig.playlist().entries.first().position, 0.0)
        assertEquals(10.0, rig.listened(), 0.01)
        rig.send(CorePlaybackInput.Seek(50.0))
        rig.send(CorePlaybackInput.Play)
        assertEquals("open https://host/a at 50.0", rig.player.calls.last { it.startsWith("open") })
        rig.ready()
        assertNull(rig.status.failure)
        assertTrue(rig.player.isPlaying)
    }

    @Test fun waitingTooLongTriesAnotherSourceAndASeekStartsTheWaitAgain() {
        val rig = rig(duration = 1000.0)
        rig.start()
        rig.player.become(Player.STATE_BUFFERING)
        rig.pump()
        fun opened() = rig.player.calls.count { it.startsWith("open") }
        fun wait(millis: Long) { rig.now += millis; rig.transport.tick(null); rig.pump() }
        wait(19_000)
        rig.send(CorePlaybackInput.Seek(400.0))
        wait(19_000)
        assertEquals(1, opened())
        wait(1_000)
        assertEquals(2, opened())
        assertEquals("open https://proxy/a at 400.0", rig.player.calls.last { it.startsWith("open") })
        wait(20_000)
        assertEquals(CoreFailureReason.NETWORK, rig.status.failure)
        assertEquals(400.0, rig.status.position, 0.0)
    }

    @Test fun noSourceIsAFailure() {
        val rig = rig()
        rig.sources = emptyList()
        rig.load(play = true)
        rig.pump()
        assertEquals(CoreFailureReason.MEDIA, rig.status.failure)
        assertFalse(rig.player.playWhenReady)
    }

    @Test fun skippingTheOutroAdvancesOnceAndKeepsPlaying() {
        val rig = rig()
        rig.start()
        rig.play(95.0, end = 90.0)
        assertEquals(listOf("a", "b"), rig.loads)
        assertEquals(1, rig.played("a"))
        assertFalse("No gap for another app to take the audio", "pause" in rig.player.calls)
        assertEquals(90.0, rig.listened(), 0.01)
    }

    @Test fun sleepAtTheEpisodeEndLoadsTheNextEntryWithoutPlaying() {
        for (outro in listOf(null, 90.0)) {
            val rig = rig(name = "sleep-$outro")
            rig.start()
            rig.run { sleep(CoreSleepRequest.EpisodeEnd) }
            rig.play(80.0)
            if (outro == null) rig.end() else rig.play(20.0, end = outro)
            assertEquals(listOf("a", "b"), rig.loads)
            assertEquals(1, rig.played("a"))
            assertFalse(rig.player.playWhenReady)
            assertNull(rig.status.sleep)
        }
    }

    @Test fun sleepStopsAtItsChapterOrTimeAndTellsTheServiceItPaused() {
        val rig = rig(duration = 1000.0)
        rig.start()
        rig.run { sleep(CoreSleepRequest.ChapterEnd(listOf(0.0, 12.0, 40.0))) }
        rig.play(20.0)
        assertEquals(12.0, rig.status.position, 0.0)
        assertFalse(rig.player.playWhenReady)
        assertEquals(1, rig.paused)
        rig.send(CorePlaybackInput.Play)
        rig.run { sleep(CoreSleepRequest.After(7.0)) }
        rig.play(20.0)
        assertEquals(19.0, rig.status.position, 0.0)
        assertFalse(rig.player.playWhenReady)
        // A timer also runs out while the audio waits.
        rig.send(CorePlaybackInput.Play)
        rig.run { sleep(CoreSleepRequest.After(7.0)) }
        rig.player.become(Player.STATE_BUFFERING)
        rig.pump()
        rig.now += 7_000
        rig.coordinator.tick()
        assertFalse(rig.player.playWhenReady)
        assertNull(rig.status.sleep)
    }

    @Test fun sleepDuringAPhoneCallPausesAndTheCallCountsAsNoListening() {
        val rig = rig(duration = 1000.0)
        rig.start()
        rig.run { sleep(CoreSleepRequest.After(20.0)) }
        rig.play(8.0)
        rig.player.suppress(true)
        rig.pump()
        assertFalse(rig.player.isPlaying)
        repeat(24) { rig.now += 500; rig.coordinator.tick(); rig.pump() }
        assertFalse("The timer ran out during the call", rig.player.playWhenReady)
        rig.player.suppress(false)
        rig.pump()
        assertFalse(rig.player.isPlaying)
        assertNull(rig.status.sleep)
        rig.written()
        assertEquals(8.0, rig.listened(), 0.01)

        // Without a timer it goes on after the call.
        rig.send(CorePlaybackInput.Play)
        rig.player.suppress(true)
        rig.pump()
        rig.now += 12_000
        rig.player.suppress(false)
        rig.pump()
        rig.play(6.0)
        rig.send(CorePlaybackInput.Pause)
        rig.written()
        assertEquals(14.0, rig.listened(), 0.01)
    }

    @Test fun remoteFinishFollowsTheCursorOnceLocalPlaybackIsPaused() {
        for (playing in listOf(false, true)) {
            val rig = rig(name = "remote-$playing")
            if (playing) rig.start() else rig.load(play = false)
            rig.db.record(Change.MarkPlayed("a", PlayedSource.Playback(DefaultPlaylistId)), rig.now)
            rig.run { playedElsewhere() }
            assertTrue(rig.coordinator.finished)
            assertEquals("b", rig.playlist().cursor)
            if (playing) {
                assertTrue(rig.coordinator.holdLoaded(rig.player.playWhenReady))
                rig.send(CorePlaybackInput.Pause)
            }
            assertFalse(rig.coordinator.holdLoaded(rig.player.playWhenReady))
            rig.load(play = false)
            assertEquals("b", rig.coordinator.entry?.episodeId)
            assertFalse(rig.player.playWhenReady)
        }
    }

    @Test fun remoteFinishOfTheLastEntryClearsAPausedPlayer() {
        val rig = rig()
        rig.load(play = false)
        rig.db.recordAll(listOf(Change.RemoveEntry(DefaultPlaylistId, "b"), Change.RemoveEntry(DefaultPlaylistId, "c"),
            Change.MarkPlayed("a", PlayedSource.Playback(DefaultPlaylistId))), rig.now)
        rig.run { playedElsewhere() }
        assertFalse(rig.coordinator.holdLoaded(rig.player.playWhenReady))
        rig.load(play = false)
        assertNull(rig.coordinator.entry)
        assertFalse(rig.player.playWhenReady)
    }

    @Test fun playedElsewhereLeavesOnlyListeningAndUnplayedListensForTheEndAgain() {
        val rig = rig()
        rig.start()
        rig.play(20.0)
        rig.player.calls.clear()
        rig.db.record(Change.MarkPlayed("a", PlayedSource.User), rig.now)
        rig.written()
        rig.saved.clear()
        rig.run { playedElsewhere() }
        rig.play(20.0)
        rig.run { flush() }
        rig.written()
        assertTrue(rig.coordinator.finished)
        assertTrue("${rig.saved}", rig.saved.isNotEmpty() && rig.saved.all { it is Change.RecordListening })
        rig.db.record(Change.MarkUnplayed("a"), rig.now)
        rig.run { unplayedElsewhere() }
        assertFalse(rig.coordinator.finished)
        rig.play(35.0)
        rig.written()
        assertEquals(1, rig.saved.count { it is Change.FinishEntry })
        // Unplayed in the last seconds stands. The end still moves on.
        rig.db.record(Change.MarkUnplayed("a"), rig.now)
        rig.run { unplayedElsewhere() }
        rig.play(5.0)
        rig.run { flush() }
        rig.written()
        assertTrue(rig.coordinator.finished)
        assertNull(rig.db.loadState().episodeStates["a"]?.played)
        assertEquals("The audio never noticed", emptyList<String>(), rig.player.disruptions)
        assertEquals(80.0, rig.listened(), 0.05)
    }

    @Test fun unplayedAfterAFinishInThisSessionStartsAccountingAgainInPlace() {
        val rig = rig()
        rig.start()
        rig.play(75.0)
        rig.send(CorePlaybackInput.Seek(10.0))
        rig.ready()
        rig.run { sleep(CoreSleepRequest.EpisodeEnd) }
        rig.player.calls.clear()
        rig.run { unplayedElsewhere() }
        assertFalse(rig.coordinator.finished)
        assertTrue(rig.status.playing && !rig.status.buffering)
        assertEquals("Sleep survives", CoreSleepStatus.EpisodeEnd, rig.status.sleep)
        rig.play(5.0)
        rig.run { flush() }
        rig.written()
        assertEquals(15.0, rig.positions().last(), 0.0)
        assertEquals(emptyList<String>(), rig.player.disruptions)
    }

    @Test fun lateCatalogueSetsTheThresholdAndAttributesOnlyLaterListening() {
        val rig = rig(duration = 1000.0)
        rig.load(play = true)
        // Playback started before the Episode was in the catalogue.
        rig.coordinator.load(checkNotNull(rig.coordinator.entry).copy(subscriptionId = null), 0.0, 1.0, null, true)
        rig.pump(); rig.ready()
        rig.play(5.0)
        rig.player.calls.clear()
        rig.run { catalogued("sub", 990.0, 1000.0) }
        assertFalse(rig.status.finished)
        rig.play(5.0)
        rig.written()
        assertEquals("The new threshold is 10 seconds in", 1, rig.played("a"))
        rig.run { flush() }
        assertEquals(5.0, rig.listened(), 0.01)
        assertEquals(emptyList<String>(), rig.player.disruptions)
    }

    @Test fun aPausedEntryFollowsAnotherDeviceWithoutReportingItBack() {
        val rig = rig(duration = 1000.0)
        rig.start()
        rig.run { sleep(CoreSleepRequest.ChapterEnd(listOf(0.0, 200.0, 500.0))) }
        rig.play(5.0)
        rig.send(CorePlaybackInput.Pause)
        rig.written()
        val reports = rig.saved.size
        rig.player.calls.clear()
        rig.coordinator.moved(300.0)
        rig.pump(); rig.ready()
        rig.run { flush() }
        rig.written()
        assertEquals(reports, rig.saved.size)
        assertEquals(300.0, rig.status.position, 0.0)
        assertEquals(listOf("seek 300.0"), rig.player.calls)
        assertEquals("Sleep follows", CoreSleepStatus.ChapterEnd(500.0), rig.status.sleep)
        rig.send(CorePlaybackInput.Play)
        rig.play(5.0)
        rig.send(CorePlaybackInput.Pause)
        rig.written()
        assertEquals(305.0, rig.positions().last(), 0.0)
    }

    @Test fun repeatingContextOnResumeIsNotReportedAsASeek() {
        val rig = rig(duration = 1000.0)
        rig.start()
        rig.play(20.0)
        rig.send(CorePlaybackInput.Pause)
        rig.written()
        val reports = rig.saved.size
        rig.transport.resumeAt = 17.0
        rig.send(CorePlaybackInput.Play)
        rig.transport.resumeAt = null
        rig.ready()
        rig.written()
        assertEquals(17.0, rig.player.currentPosition / 1000.0, 0.0)
        assertEquals(reports, rig.saved.size)
        rig.play(5.0)
        rig.send(CorePlaybackInput.Pause)
        rig.written()
        assertEquals(22.0, rig.positions().last(), 0.0)
        assertEquals(25.0, rig.listened(), 0.01)
    }

    @Test fun unpluggedHeadphonesAreAPauseSoAnEndDoesNotAdvance() {
        val rig = rig()
        rig.start()
        rig.play(20.0)
        rig.player.pausedBySystem(Player.PLAY_WHEN_READY_CHANGE_REASON_AUDIO_BECOMING_NOISY)
        rig.pump()
        assertTrue(rig.interrupted)
        rig.send(CorePlaybackInput.Pause)
        assertFalse(rig.status.playing)
        rig.end()
        assertEquals("b is ready but silent", listOf("a", "b"), rig.loads)
        assertFalse(rig.player.playWhenReady)
    }

    @Test fun draggingARestoredEntryToItsEndDoesNotPlayTheNextOne() {
        val rig = rig()
        rig.load(play = false)
        rig.pump()
        rig.player.prepare()
        rig.ready()
        rig.send(CorePlaybackInput.Seek(100.0))
        rig.end()
        assertFalse(rig.player.playWhenReady)
        assertEquals(1, rig.played("a"))
    }

    @Test fun prefetchWaitsForSpareAudioAndNeverRunsOnMeteredNetworksOrBeforeSleep() {
        val rig = rig(duration = 1000.0)
        fun ask(buffered: Double, outro: Double = 0.0, metered: Boolean = false) = rig.coordinator.prefetch(buffered, outro, metered)
        assertEquals("Nothing loaded", CorePrefetchDecision.CANCEL, ask(0.0))
        rig.start()
        rig.play(5.0)
        assertEquals("Too early", CorePrefetchDecision.WAIT, ask(1000.0))
        rig.send(CorePlaybackInput.Seek(850.0))
        assertEquals("The loaded Entry comes first", CorePrefetchDecision.CANCEL, ask(1000.0))
        rig.ready()
        assertEquals(CorePrefetchDecision.WAIT, ask(860.0))
        assertEquals(CorePrefetchDecision.FETCH, ask(880.0))
        assertEquals(CorePrefetchDecision.CANCEL, ask(880.0, metered = true))
        rig.run { sleep(CoreSleepRequest.After(60.0)) }
        assertEquals(CorePrefetchDecision.CANCEL, ask(1000.0))
        rig.run { sleep(CoreSleepRequest.After(600.0)) }
        assertEquals(CorePrefetchDecision.FETCH, ask(1000.0))
        rig.run { sleep(CoreSleepRequest.EpisodeEnd) }
        assertEquals(CorePrefetchDecision.CANCEL, ask(1000.0))
        assertEquals("Asking changes nothing", listOf("a"), rig.loads)
    }

    @Test fun unevenPlayerClockAndStallsCountOnlyWhatWasHeard() {
        val rig = rig(duration = 1000.0)
        rig.start()
        rig.send(CorePlaybackInput.SetSpeed(2.0))
        // Media3 reports a little less than one second, then catches up on the next tick.
        rig.play(12.0) { elapsed -> elapsed * 2 - if ((elapsed * 2).toInt() % 2 == 1) 0.18 else 0.0 }
        rig.player.become(Player.STATE_BUFFERING)
        rig.pump()
        rig.now += 9_000
        rig.ready()
        rig.play(3.0)
        rig.send(CorePlaybackInput.Pause)
        rig.written()
        assertEquals(15.0, rig.listened(), 0.2)
        assertEquals(1, rig.positions().count { it == 30.0 })
    }

    @Test fun listeningIsSplitAtLocalMidnight() {
        val zone = TimeZone.getTimeZone("GMT+05:30")
        val midnight = 86_400_000L * 20_000 - zone.rawOffset
        val split = amounts(15.0, "s", midnight + 10_000, zone)
        assertEquals(listOf("2024-10-03", "2024-10-04"), split.map { it.day })
        assertEquals(listOf(5.0, 10.0), split.map { Math.round(it.seconds * 1000) / 1000.0 })
        assertEquals(44.0, amounts(44.0, "s", midnight - 1, zone).single().seconds, 0.001)
        assertEquals(emptyList<ListeningAmount>(), amounts(15.0, null, midnight, zone))
    }
}
