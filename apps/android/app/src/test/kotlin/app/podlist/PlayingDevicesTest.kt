package app.podlist

import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Looper
import androidx.media3.common.DeviceInfo
import androidx.lifecycle.viewModelScope
import app.podlist.domain.*
import kotlinx.coroutines.launch
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.AudioDeviceInfoBuilder
import org.robolectric.util.ReflectionHelpers
import uniffi.podlist_core_ffi.*

/** What the real service tells the shared rules, and what it does with their answers. The rules and
 * their network have their own tests, so this stands in for them. */
@RunWith(AudioTestRunner::class)
@Config(application = PodListApplication::class)
class PlayingDevicesTest : PlaybackServiceHarness() {
    private val sent = mutableListOf<CorePlayingEvent>()
    private val rules = object : PlayingDevices.Link {
        override fun send(event: CorePlayingEvent) { sent += event }
        override fun end() = Unit
    }
    private val host get() = checkNotNull(model.playbackHost)
    private val audio get() = shadowOf(RuntimeEnvironment.getApplication().getSystemService(AudioManager::class.java))
    private val session get() = checkNotNull(service).get().onGetSession(controller("test"))

    @Before fun link() { model.playing.open(rules) }

    private fun item(id: String, position: Double, speed: Double = 1.0, sleep: CorePlayingSleep? = null) =
        CorePlayingItem(id, DefaultPlaylistId, position, null, speed, sleep)
    private inline fun <reified T : CorePlayingEvent> last() = sent.filterIsInstance<T>().lastOrNull()
    private fun settle() = repeat(60) { shadowOf(Looper.getMainLooper()).idleFor(java.time.Duration.ofMillis(2)); Thread.sleep(1) }
    private fun start(id: String, position: Double, speed: Double = 1.0, sleep: CorePlayingSleep? = null, picked: Boolean = false) =
        host.perform(CorePlayingEffect.Start(item(id, position, speed, sleep), picked))
    private fun mac(controlling: Boolean, playing: Boolean = true, position: Double = 20.0, waiting: Boolean = false) = CorePlayingView(true,
        CorePlayingBar.PlayingOn(CorePlayingOther("mac", "Mac", CoreDeviceKind.DESKTOP, item("b", position), System.currentTimeMillis(), System.currentTimeMillis()),
            playing, controlling, true, waiting), null, false, null)
    private fun controller(name: String) = androidx.media3.session.MediaSession.ControllerInfo.createTestOnlyControllerInfo(
        name, 0, 0, 0, 0, true, android.os.Bundle.EMPTY, true)
    /** As Media3 does for something picked in a car or by voice. */
    private fun pickInTheCar(id: String, play: Boolean = true) {
        val item = androidx.media3.common.MediaItem.Builder().setMediaId("entry:$DefaultPlaylistId:$id").build()
        val set = checkNotNull(service).get().Browser().onSetMediaItems(session, controller("car"), mutableListOf(item), 0, 0)
        await("found") { set.isDone }
        session.player.setMediaItems(set.get().mediaItems, set.get().startIndex, set.get().startPositionMs)
        session.player.prepare()
        if (play) session.player.play()
        settle()
    }
    private fun presses() = sent.filterIsInstance<CorePlayingEvent.Press>()
    private fun focus(change: Int) = audio.lastAudioFocusRequest.listener.onAudioFocusChange(change)

    @Test fun aPressOnlyAsksAndTheAnswerStartsSound() {
        model.playRow(DefaultPlaylistId, "b")
        await("asked") { last<CorePlayingEvent.Press>() != null }
        val press = checkNotNull(last<CorePlayingEvent.Press>())
        assertEquals("b", (press.button as CorePlayingButton.PlayEntry).item.episodeId)
        assertTrue(press.canAsk)
        settle()
        assertNotEquals("Nothing plays or changes before the answer", true, model.playback.value?.active)
        assertNotEquals("b", playlist().cursor)
        assertNull(audio.lastAudioFocusRequest)

        start("b", 0.0, picked = true)
        playing("b")
        assertEquals("b", playlist().cursor)
        assertEquals("b" to true, last<CorePlayingEvent.Player>()?.let { it.item?.episodeId to it.playing })
    }

    @Test fun theNotificationAndHeadphonesCannotBeAsked() {
        await("loaded") { model.restorePlayback(); loaded() == "a" }
        session.player.play()
        await("asked") { last<CorePlayingEvent.Press>() != null }
        assertEquals(CorePlayingEvent.Press(CorePlayingButton.Play, canAsk = false, exact = false), last<CorePlayingEvent.Press>())
        settle()
        assertEquals(false, model.playback.value?.active)
        assertEquals("The rules know what Play is about", "a", last<CorePlayingEvent.Player>()?.item?.episodeId)
    }

    @Test fun aMoveGoesOnWithItsPlaceSpeedAndSleepTimer() {
        start("b", 30.0, 1.5, CorePlayingSleep.EpisodeEnd)
        playing("b")
        assertTrue("Started at ${position()}", position() in 30.0..34.0)
        assertEquals(1.5f, model.playback.value?.speed)
        assertEquals(SleepTimer.EpisodeEnd, model.playback.value?.sleep)
        assertEquals("The speed that came along isn't a setting", 1.0, db.loadState().playbackSettings.speed, 0.0)
        assertEquals("Nobody picked it from the list", "a", playlist().cursor ?: "a")
    }

    @Test fun aSeekJustBeforePlayStillCounts() {
        model.playing.open(null)
        await("loaded") { model.restorePlayback(); loaded() == "a" }
        model.seek(25.0, "a")
        model.togglePlayback()
        playing("a")
        assertTrue("Started at ${position()}", position() in 25.0..29.0)
        session.player.pause()
        await("paused") { model.playback.value?.active == false }
        // As an assistant does it.
        session.player.seekTo(40_000)
        session.player.play()
        await("goes on") { model.playback.value?.playing == true && position() > 40.5 }
        assertTrue("Went on at ${position()}", position() < 45)
    }

    @Test fun yieldingStopsAndSaysExactlyWhere() {
        start("a", 10.0, sleep = CorePlayingSleep.EpisodeEnd, picked = true)
        playing("a")
        host.perform(CorePlayingEffect.PauseAndReport)
        await("yielded") { last<CorePlayingEvent.Yielded>() != null }
        val item = checkNotNull(last<CorePlayingEvent.Yielded>()).item
        assertEquals("a" to CorePlayingSleep.EpisodeEnd, item.episodeId to item.sleep)
        assertEquals(position(), item.position, 0.01)
        await("silent") { model.playback.value?.active == false }
        assertEquals("Stored too", item.position, stored(), 0.25)
        assertNull("It moved along", model.playback.value?.sleep)
        assertEquals(false, last<CorePlayingEvent.Player>()?.playing)
    }

    @Test fun afterACallTheRulesDecideWhetherItGoesOn() {
        start("a", 10.0)
        playing("a")
        focus(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT)
        await("silent") { model.playback.value?.active == false && last<CorePlayingEvent.Player>()?.playing == false }
        assertNull(last<CorePlayingEvent.WantsToResume>())
        settle()
        assertNull("Without the focus nobody says that the call ended", audio.lastAbandonedAudioFocusRequest)
        focus(AudioManager.AUDIOFOCUS_GAIN)
        await("wants to go on") { last<CorePlayingEvent.WantsToResume>() != null }
        settle()
        assertEquals("Playback may have moved by now", false, model.playback.value?.active)
        start("a", 11.0)
        playing("a")

        // Another app that plays from now on is not an interruption.
        sent.clear()
        focus(AudioManager.AUDIOFOCUS_LOSS)
        await("silent") { model.playback.value?.active == false }
        focus(AudioManager.AUDIOFOCUS_GAIN)
        settle()
        assertNull(last<CorePlayingEvent.WantsToResume>())
    }

    @Test fun aPauseOrMoveDuringACallEndsTheWishToGoOn() {
        for (effect in listOf(CorePlayingEffect.Do(CorePlayingButton.Pause), CorePlayingEffect.PauseAndReport)) {
            start("a", 10.0)
            playing("a")
            focus(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT)
            await("silent") { model.playback.value?.active == false }
            host.perform(effect)
            settle()
            focus(AudioManager.AUDIOFOCUS_GAIN)
            settle()
            assertNull("$effect", last<CorePlayingEvent.WantsToResume>())
        }
    }

    @Test fun aStartDuringACallFailsAndStaysSilent() {
        audio.setNextFocusRequestResponse(AudioManager.AUDIOFOCUS_REQUEST_FAILED)
        start("b", 5.0, picked = true)
        await("told") { last<CorePlayingEvent.StartFailed>() != null }
        settle()
        assertEquals("b" to false, loaded() to model.playback.value?.active)
        assertEquals(5.0, position(), 0.01)
    }

    @Test fun preparesInSilenceAndSaysWhenItCannot() {
        host.perform(CorePlayingEffect.Prepare(1u, item("b", 20.0)))
        await("ready") { last<CorePlayingEvent.Prepared>()?.id == 1uL }
        assertNotEquals(true, model.playback.value?.active)
        start("b", 21.0)
        playing("b")
        assertTrue("Started at ${position()}", position() in 21.0..25.0)

        assertTrue(java.io.File(folder.root, "c.mp3").delete())
        host.perform(CorePlayingEffect.Prepare(2u, item("c", 20.0)))
        await("can't") { last<CorePlayingEvent.PrepareFailed>()?.id == 2uL }
        assertEquals("What plays here goes on", "b" to true, loaded() to model.playback.value?.playing)
    }

    @Test fun whileControllingEverythingShowsAndWorksTheOtherDevice() {
        await("loaded") { model.restorePlayback(); loaded() == "a" }
        val own = session.player
        model.playing.show(mac(controlling = true))
        await("shows the Mac") { model.playback.value?.device == "Mac" }
        val now = checkNotNull(model.playback.value)
        assertEquals("b" to true, now.metadata.episodeId to now.playing)
        assertTrue(position() in 19.0..25.0)
        await("the notification too") { session.player !== own }
        assertEquals("No sound from here", DeviceInfo.PLAYBACK_TYPE_REMOTE, session.player.deviceInfo.playbackType)
        assertEquals("Playing on Mac", session.player.mediaMetadata.artist.toString())
        assertTrue(session.player.isPlaying)

        model.togglePlayback()
        await("pause") { last<CorePlayingEvent.Press>()?.button == CorePlayingButton.Pause }
        model.togglePlayback()
        await("the opposite, before the Mac has answered") { last<CorePlayingEvent.Press>()?.button == CorePlayingButton.Play }
        model.seek(40.0)
        await("seek") { last<CorePlayingEvent.Press>()?.button == CorePlayingButton.Seek(40.0) }
        assertTrue("Shown at once", position() in 40.0..42.0)
        model.speed(1.2f)
        await("speed") { last<CorePlayingEvent.Press>()?.button == CorePlayingButton.SetSpeed(1.2) }
        session.player.seekForward()
        await("headphones") { last<CorePlayingEvent.Press>() == CorePlayingEvent.Press(CorePlayingButton.Skip(30.0), canAsk = false, exact = false) }
        assertEquals(1.0, db.loadState().playbackSettings.speed, 0.0)

        model.playing.show(mac(controlling = false))
        await("own player back") { model.playback.value?.device == null && loaded() == "a" }
        assertSame(own, session.player)
        assertEquals("b", model.elsewhere.value?.metadata?.episodeId)
        assertEquals(false, model.playback.value?.active)
    }

    @Test fun aPickInTheCarPlaysOnTheOtherDevice() {
        await("loaded") { model.restorePlayback(); loaded() == "a" }
        val own = session.player
        // Media3 may see no change, and not ask to play, while the other Device plays already.
        for ((playing, asks) in listOf(false to true, true to true, true to false)) {
            model.playing.show(mac(controlling = true, playing = playing))
            await("the Mac's player") { session.player !== own && session.player.playWhenReady == playing }
            sent.clear()
            pickInTheCar("c", play = asks)
            val press = presses().single()
            assertEquals("c", (press.button as CorePlayingButton.PlayEntry).item.episodeId)
            assertFalse("Nobody can be asked", press.canAsk)
            // It is used up, so Play means the Mac again.
            sent.clear()
            shadowOf(Looper.getMainLooper()).idleFor(java.time.Duration.ofMillis(600))
            session.player.play()
            settle()
            assertEquals(listOf<CorePlayingButton>(CorePlayingButton.Play), presses().map { it.button })
            assertEquals("Nothing changed here", "a", playlist().cursor ?: "a")
            model.playing.show(mac(controlling = false))
            await("own player") { session.player === own }
        }
    }

    @Test fun aPickInTheCarReplacesWhatPlaysHere() {
        start("a", 10.0, picked = true)
        playing("a")
        for (asks in listOf(true, false)) {
            sent.clear()
            pickInTheCar("c", play = asks)
            assertEquals("c", (presses().single().button as CorePlayingButton.PlayEntry).item.episodeId)
        }
    }

    @Test fun aSpeedSavedElsewhereCountsForWhatIsLoaded() {
        // The next Episode would start with the saved speed anyway.
        fun follows(speed: Float, what: String) {
            await(what) { model.playback.value?.speed == speed || loaded() != "a" }
            assertEquals(what, "a" to speed, loaded() to model.playback.value?.speed)
        }
        fun save(speed: Double) = db.recordAll(listOf(Change.SetPlaybackSettings(db.loadState().playbackSettings.copy(speed = speed))), System.currentTimeMillis())
        start("a", 10.0, speed = 1.5)
        playing("a")
        db.recordAll(listOf(Change.SetPlaybackSettings(db.loadState().playbackSettings.copy(skipOutro = 1.0))), System.currentTimeMillis())
        settle()
        assertEquals("What came along stays", 1.5f, model.playback.value?.speed)
        save(2.0)
        follows(2.0f, "for all podcasts")
        assertEquals("The other Devices hear it", 2.0, last<CorePlayingEvent.Player>()?.item?.speed)
        val own = PlaybackSettingsOverride(speed = 0.8)
        db.recordAll(listOf(Change.SetSubscriptionOverrides("sub", own, null)), System.currentTimeMillis())
        follows(0.8f, "for this podcast")
        save(1.0)
        settle()
        assertEquals("This podcast has its own", 0.8f, model.playback.value?.speed)
        assertEquals("a" to true, loaded() to model.playback.value?.playing)
    }

    @Test fun speedsPickedQuicklyDoNotGoBack() {
        start("a", 10.0)
        playing("a")
        val seen = mutableListOf<Double>()
        for (speed in listOf(1.1, 1.2, 1.3, 1.4, 1.5)) {
            model.setGlobalSpeed(speed, currentPodcastHasOverride = false)
            repeat(4) { shadowOf(Looper.getMainLooper()).idle(); Thread.sleep(1); model.playback.value?.let { seen += it.speed.toDouble() } }
        }
        await("saved") { db.loadState().playbackSettings.speed == 1.5 }
        repeat(100) { shadowOf(Looper.getMainLooper()).idle(); Thread.sleep(1); model.playback.value?.let { seen += it.speed.toDouble() } }
        assertEquals("$seen", seen.sorted(), seen)
        assertEquals(1.5f, model.playback.value?.speed)
    }

    @Test fun whileItMovesHereThePlayerKeepsShowingWhatMoves() {
        await("loaded") { model.restorePlayback(); loaded() == "a" }
        fun bar() = model.playing.view.value.bar
        val here = CorePlayingView(true, CorePlayingBar.Nothing, null, false, null)
        for (controlling in listOf(true, false)) {
            model.playing.show(mac(controlling))
            model.playing.show(here.copy(moving = true))
            assertEquals("Mac", (bar() as CorePlayingBar.PlayingOn).device.name)
            assertNull("Its buttons are about this Device again", model.playing.controlled)
            // Cancelled: nothing starts.
            model.playing.show(here)
            await("own player") { model.playing.view.value == here }
        }
        model.playing.show(mac(controlling = false))
        model.playing.show(here.copy(moving = true))
        model.playing.show(here)
        assertTrue(bar() is CorePlayingBar.PlayingOn)
        start("b", 20.0)
        await("arrived") { model.playing.view.value == here }
        assertEquals("b", loaded())
        playing("b")
    }

    @Test fun rewindWaitsForTheOtherDevice() {
        start("a", 10.0, picked = true)
        playing("a")
        var ran = false
        model.rewindPlayback(DefaultPlaylistId) { ran = true }
        await("asked") { last<CorePlayingEvent.WantsToRewind>()?.playlistId == DefaultPlaylistId }
        settle()
        assertFalse(ran)
        host.perform(CorePlayingEffect.Rewind(DefaultPlaylistId))
        await("rewound") { ran }
    }

    @Test fun everyRewindEndsOnceAndADroppedOneRecordsNothing() {
        val ran = mutableListOf<String>()
        // The rules can answer them in another order.
        for (name in listOf("first", "second")) model.rewindPlayback(DefaultPlaylistId) { ran += name }
        model.rewindPlayback("q") { ran += "other" }
        await("asked") { sent.count { it is CorePlayingEvent.WantsToRewind } == 3 }
        host.perform(CorePlayingEffect.Rewind("q"))
        await("the other Playlist") { ran == listOf("other") }
        host.perform(CorePlayingEffect.RewindDropped(DefaultPlaylistId))
        host.perform(CorePlayingEffect.Rewind(DefaultPlaylistId))
        await("only the second") { ran == listOf("other", "second") }

        // The rules end before they answer. The next ones know nothing of it.
        model.rewindPlayback(DefaultPlaylistId) { ran += "third" }
        await("asked again") { sent.count { it is CorePlayingEvent.WantsToRewind } == 4 }
        model.playing.open(null)
        settle()
        model.rewindPlayback(DefaultPlaylistId) { ran += "fourth" }
        await("alone, at once") { ran.last() == "fourth" }
        assertEquals(listOf("other", "second", "fourth"), ran)
    }

    @Test fun headphonesPulledOutEndTheWishToGoOn() {
        fun output(type: Int) = AudioDeviceInfoBuilder.newBuilder().setType(type).build().also {
            // The builder leaves out that sound goes to it.
            ReflectionHelpers.setField(ReflectionHelpers.getField<Any>(it, "mPort"), "mRole", 2)
            assertTrue(it.isSink)
        }
        val headphones = output(AudioDeviceInfo.TYPE_WIRED_HEADPHONES)
        val speaker = output(AudioDeviceInfo.TYPE_BUILTIN_SPEAKER)
        fun lost() = sent.count { it == CorePlayingEvent.OutputLost }
        audio.addOutputDevice(speaker, true)
        for (when_ in listOf("during the call", "after it", "while it plays")) {
            audio.addOutputDevice(headphones, true)
            start("a", 10.0)
            playing("a")
            sent.clear()
            focus(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT)
            await("silent") { model.playback.value?.active == false }
            if (when_ == "during the call") audio.removeOutputDevice(headphones, true)
            settle()
            focus(AudioManager.AUDIOFOCUS_GAIN)
            settle()
            val wished = last<CorePlayingEvent.WantsToResume>() != null
            assertEquals(when_, when_ != "during the call", wished)
            if (when_ == "after it") {
                audio.removeOutputDevice(speaker, true)
                settle()
                assertEquals("Not what it plays through", 0, lost())
                audio.removeOutputDevice(headphones, true)
                settle()
            }
            if (when_ == "while it plays") {
                start("a", 11.0)
                playing("a")
                audio.removeOutputDevice(headphones, true)
                settle()
                assertEquals("The player pauses itself then", 0, lost())
            } else assertEquals(when_, 1, lost())
        }
    }

    @Test fun whileControllingTheButtonShowsWhatWasPressed() {
        await("loaded") { model.restorePlayback(); loaded() == "a" }
        fun shown() = model.playback.value?.playing to session.player.isPlaying
        fun shows(plays: Boolean, what: String) {
            await(what) { shown() == (plays to plays) }
            settle()
            assertEquals(what, plays to plays, shown())
        }
        model.playing.show(mac(controlling = true))
        await("the Mac") { model.playback.value?.device == "Mac" && session.player.isPlaying }

        model.togglePlayback()
        await("asked") { presses().size == 1 }
        assertEquals("At once", false, model.playing.controlled?.playing)
        shows(false, "pressed, and nobody answered yet")
        val place = position()
        model.playing.show(mac(controlling = true, waiting = true))
        shows(false, "the Mac still plays")
        assertEquals("Where it was at the press", place, position(), 0.5)
        shadowOf(Looper.getMainLooper()).idleFor(java.time.Duration.ofSeconds(3))
        shows(false, "also for as long as that takes")
        // The headset's one key, or the notification, means the opposite of what is shown.
        session.player.play()
        await("asked again") { presses().map { it.button } == listOf(CorePlayingButton.Pause, CorePlayingButton.Play) }
        shows(true, "pressed again")
        model.playing.show(mac(controlling = true, waiting = true))
        model.playing.show(mac(controlling = true, playing = false))
        shows(false, "what the Mac says after its answer")

        model.togglePlayback()
        model.playing.show(mac(controlling = true, playing = false, waiting = true))
        shows(true, "pressed")
        // Refused, or no answer: then the library stops waiting.
        model.playing.show(mac(controlling = true, playing = false))
        shows(false, "what the Mac does")

        model.togglePlayback()
        shows(true, "pressed once more")
        // The press changed nothing there, so no other view follows.
        shadowOf(Looper.getMainLooper()).idleFor(java.time.Duration.ofMillis(600))
        shows(false, "not for ever")

        model.togglePlayback()
        shows(true, "and once more")
        model.playing.show(mac(controlling = false, playing = true))
        await("own player back") { model.playback.value?.device == null }
        assertEquals("Nothing is left of it", false, model.playback.value?.active)
    }

    private fun otherPlaylist() = db.recordAll(listOf(Change.CreatePlaylist("q", "Other", false), Change.AddEntry("q", "b", Placement.Last)),
        System.currentTimeMillis())

    @Test fun theSameEpisodeFromAnotherPlaylistTakesItsPlaylistAlong() {
        otherPlaylist()
        await("loaded") { model.restorePlayback(); loaded() == "a" }
        val own = session.player
        model.playing.show(mac(controlling = true))
        await("the Mac") { session.player !== own }
        model.playRow("q", "b")
        await("asked") { presses().isNotEmpty() }
        assertEquals("b" to "q", (presses().last().button as CorePlayingButton.PlayEntry).item.let { it.episodeId to it.playlistId })
        sent.clear()
        // Its row in the other Playlist isn't what plays.
        model.pauseEntry("q", "b")
        settle()
        assertEquals(emptyList<Any>(), presses())
        model.pauseEntry(DefaultPlaylistId, "b")
        await("paused") { presses().lastOrNull()?.button == CorePlayingButton.Pause }

        // The same on the Device that is controlled.
        model.playing.show(PlayingDevices.Hidden)
        start("b", 5.0, picked = true)
        playing("b")
        host.perform(CorePlayingEffect.Start(item("b", 6.0).copy(playlistId = "q"), picked = true))
        await("from the other Playlist") { model.playback.value?.playlistId == "q" }
        playing("b")
        val state = db.loadState()
        assertEquals("q" to "b", state.activePlaylistId to state.playlists.first { it.id == "q" }.cursor)
        assertEquals("q", last<CorePlayingEvent.Player>()?.item?.playlistId)
    }

    @Test fun aStartThatCannotBeStoredFailsOnce() {
        fun failures() = sent.count { it is CorePlayingEvent.StartFailed }
        fun full() = db.execute("CREATE TRIGGER full BEFORE INSERT ON local_operation BEGIN SELECT RAISE(ABORT, 'full'); END")
        fun fails(id: String, what: String) {
            sent.clear()
            start(id, 5.0, picked = true)
            await("told, $what") { failures() > 0 }
            settle()
            assertEquals(what, 1, failures())
            assertNotEquals(what, true, model.playback.value?.active)
        }
        full()
        fails("b", "with nothing playing")
        db.execute("DROP TRIGGER full")
        sent.clear()
        start("b", 5.0, picked = true)
        playing("b")
        assertEquals(0, failures())
        full()
        fails("c", "with another Episode playing")
        audio.setNextFocusRequestResponse(AudioManager.AUDIOFOCUS_REQUEST_FAILED)
        fails("c", "during a call")
    }

    /** The shared library's client, with a server that takes its time to hear goodbye. */
    private class SlowClient(private val sent: (CorePlayingEvent) -> Unit) : CorePlayingInterface {
        val goodbye = java.util.concurrent.CountDownLatch(1)
        @Volatile var stopped = false
        override fun send(event: CorePlayingEvent) = sent(event)
        override fun view() = PlayingDevices.Hidden
        override fun finish(waitMillis: UInt) = stop()
        override fun stop() { goodbye.await(5, java.util.concurrent.TimeUnit.SECONDS); stopped = true }
    }

    @Test fun nothingWaitsForTheOldConnectionOrComesFromIt() {
        val client = SlowClient {}
        lateinit var old: CorePlayingHost
        model.playing.open(PlayingDevices.Linked { old = it; client })
        old.perform(CorePlayingEffect.Start(item("a", 10.0), true))
        playing("a")
        // On its way when the connection ends.
        old.perform(CorePlayingEffect.Start(item("c", 1.0), true))
        val before = System.nanoTime()
        model.playing.open(rules)
        assertTrue("The screen stands still", System.nanoTime() - before < 1_000_000_000)
        old.perform(CorePlayingEffect.Start(item("b", 1.0), true))
        old.show(mac(controlling = true))
        settle()
        assertEquals("a" to true, loaded() to model.playback.value?.playing)
        assertEquals(PlayingDevices.Hidden, model.playing.view.value)
        assertFalse(client.stopped)
        client.goodbye.countDown()
        await("ended") { client.stopped }
    }

    @Test fun aStartThatComesWhileTheLibraryClosesStaysSilent() {
        lateinit var old: CorePlayingHost
        val heard = mutableListOf<CorePlayingEvent>()
        var closing = false
        val client = SlowClient {
            heard += it
            // As if another Device picked this one just now.
            if (closing) old.perform(CorePlayingEffect.Start(item("b", 1.0), true))
        }.apply { goodbye.countDown() }
        model.playing.open(PlayingDevices.Linked { old = it; client })
        old.perform(CorePlayingEffect.Start(item("a", 10.0), true))
        playing("a")
        val before = model.session.value
        closing = true
        val focused = audio.lastAudioFocusRequest
        model.localNetwork = LocalNetwork({ false })
        model.viewModelScope.launch { model.activate(app.podlist.data.ServerAddress.parse("https://127.0.0.1:1", false)) }
        await("the other Library") { model.session.value !== before }
        repeat(3) { settle() }
        assertTrue("The others heard that it stopped", heard.any { it is CorePlayingEvent.Player && !it.playing })
        assertNotEquals(true, model.playback.value?.active)
        assertSame("Nothing tried to play", focused, audio.lastAudioFocusRequest)
    }

    @Test fun aLibraryThatClosesSaysThatItStopped() {
        start("a", 10.0, picked = true)
        playing("a")
        val closed = host.close()
        await("closed") { closed.isCompleted }
        assertTrue(CorePlayingEvent.Player(null, false) in sent)
    }
}
