package app.podlist

import app.podlist.domain.*
import app.podlist.data.DeviceSettingsStore
import app.podlist.data.EpisodeSwipeDirection
import app.podlist.data.EpisodeSwipeAction
import kotlinx.coroutines.runBlocking
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "en")
class PlaybackFeedbackTest {
    private val context get() = RuntimeEnvironment.getApplication()
    private fun text(change: Change, previous: Change, name: String? = null): String? =
        context.playbackEditMessage(change, previous, name)?.let {
            context.getString(it.resource, *it.formatArgs.toTypedArray())
        }

    @Test fun countsUseSingularForOneAndPluralForZeroAndMany() {
        val resources = context.resources
        assertEquals("1 second", resources.getQuantityString(R.plurals.m4_seconds, 1, 1L))
        assertEquals("0 seconds", resources.getQuantityString(R.plurals.m4_seconds, 0, 0L))
        assertEquals("2 days", resources.getQuantityString(R.plurals.m4_days, 2, 2L))
        assertEquals("Syncing Library… 1 Episode received",
            resources.getQuantityString(R.plurals.initial_sync_progress, 1, 1))
        assertEquals("Syncing Library… 1,234 Episodes received",
            resources.getQuantityString(R.plurals.initial_sync_progress, 1234, 1234))
        assertEquals("Subscriptions: 1 podcast; 0 already in the Library.",
            resources.getQuantityString(R.plurals.opml_preview, 1, "Subscriptions", 1, 0))
    }

    @Test fun audioSwitchesShareImmediateFeedbackAndSpeedKeepsItsSheetBehavior() {
        val playback = Change.SetPlaybackSettings(State.initial().playbackSettings)
        assertTrue(playback.copy(settings = playback.settings.copy(volumeBoost = !playback.settings.volumeBoost))
            .showEditConfirmation(playback))
        assertFalse(playback.copy(settings = playback.settings.copy(speed = 1.5)).showEditConfirmation(playback))
        val audio = Change.SetAudioSettings(null, AudioChoices())
        assertTrue(audio.copy(settings = AudioChoices(normalizeVolume = true)).showEditConfirmation(audio))
        assertTrue(audio.copy(settings = AudioChoices(monoAudio = true)).showEditConfirmation(audio))
    }

    @Test fun singleSettingChangesIdentifyTheSettingAndNewValue() {
        val playback = Change.SetPlaybackSettings(State.initial().playbackSettings)
        val boost = playback.copy(settings = playback.settings.copy(volumeBoost = true))
        assertEquals("Changed Volume boost to On", text(boost, playback))
        val base = Change.SetAudioSettings(null, AudioChoices())
        val cases = listOf(
            AudioChoices(trimSilence = TrimSilence.Gentle) to "Changed Trim silence to Gentle",
            AudioChoices(normalizeVolume = true) to "Changed Normalize volume to On",
            AudioChoices(enhanceSpeech = EnhanceSpeech.Strong) to "Changed Enhance speech to Strong",
            AudioChoices(monoAudio = true) to "Changed Mono audio to On",
        )
        for ((settings, label) in cases) assertEquals(label, text(base.copy(settings = settings), base))
        assertEquals("Changed Mono audio to Off", text(base, base.copy(settings = AudioChoices(monoAudio = true))))
    }

    @Test fun overridesDistinguishDefaultFromExplicitOff() {
        val inherited = Change.SetAudioSettings("id", AudioChoices())
        val off = inherited.copy(settings = AudioChoices(monoAudio = false))
        assertEquals("Default", context.playbackEditMessage(off, inherited, "Deep Field")?.previousSettingValue)
        assertEquals("Changed Mono audio for Deep Field to Off", text(off, inherited, "Deep Field"))
        assertEquals("Changed Mono audio for Deep Field to Default", text(inherited, off, "Deep Field"))
    }

    @Test fun groupedChangesAndMissingInversesRetainTheGroupMessage() {
        val base = Change.SetAudioSettings(null, AudioChoices())
        assertNull(text(base.copy(settings = AudioChoices(normalizeVolume = true, monoAudio = true)), base))
        assertNull(text(base, base))
        assertNull(context.playbackEditMessage(base, null))
    }

    @Test fun reversingAnAudioEditRevealsOnlyItsOwnRow() {
        val base = Change.SetAudioSettings("podcast", AudioChoices())
        val keys = mutableListOf<SettingKey>()
        for (choice in listOf(AudioChoices(trimSilence = TrimSilence.Gentle), AudioChoices(normalizeVolume = true),
            AudioChoices(enhanceSpeech = EnhanceSpeech.Strong), AudioChoices(monoAudio = true),
            AudioChoices(monoAudio = true, normalizeVolume = true))) {
            context.playbackEditMessage(base, base.copy(settings = choice)) { keys.add(it) }
        }
        assertEquals(listOf(SettingKey.TrimSilence, SettingKey.NormalizeVolume, SettingKey.EnhanceSpeech, SettingKey.MonoAudio), keys)
    }

    @Test fun optionalRowsAndLargeImportsMoveDestinationsWithoutComposingResults() {
        for (size in listOf(0, 10000)) {
            val rows = SettingsRows().apply {
                item(SettingKey.Speed) {}
                if (size > 0) item("hint") {}
                item(SettingKey.TrimSilence) {}
                items("result", List(size) { it }, { it.toString() }) { fail("Composed an offscreen item") }
                item(SettingKey.Appearance) {}
            }
            val trim = if (size > 0) 2 else 1
            assertEquals(trim, rows.indexOf(SettingKey.TrimSilence))
            assertEquals(trim + 1 + size, rows.indexOf(SettingKey.Appearance))
            assertNull(rows.indexOf(SettingKey.MonoAudio))
        }
    }

    @Test fun changingWherePlayGoesSaysWhatPlayDoesNowAndReverses() = runBlocking {
        var place = PlayPlacement.BeforeCurrent
        val (message, step) = checkNotNull(context.changeDeviceSetting(SettingKey.PlayPlacement, place, PlayPlacement.Top,
            ::playPlacementLabel, {}) { place = it })
        fun text(message: AppMessage) = context.getString(message.resource, *message.formatArgs.toTypedArray())
        assertEquals("Play puts an Episode at the top of the Playlist", text(message))
        assertEquals(PlayPlacement.Top, place)
        val redo = step.apply()
        assertEquals("Play puts an Episode before the current one", text(checkNotNull(redo.feedback)))
        assertEquals(PlayPlacement.BeforeCurrent, place)
        redo.apply()
        assertEquals(PlayPlacement.Top, place)
    }

    @Test fun changingWhatPlayingFromAPlaylistDoesSaysItAndReverses() = runBlocking {
        var play = PlaylistPlay.Keep
        val (message, step) = checkNotNull(context.changeDeviceSetting(SettingKey.PlaylistPlay, play, PlaylistPlay.BeforeCurrent,
            ::playlistPlayLabel, {}) { play = it })
        assertEquals("Playing from a Playlist moves the Episode before the current one", context.getString(message.resource))
        assertEquals(PlaylistPlay.BeforeCurrent, play)
        assertEquals("Playing from a Playlist keeps the order", context.getString(checkNotNull(step.apply().feedback).resource))
        assertEquals(PlaylistPlay.Keep, play)
        assertEquals(listOf(R.string.play_from_here, R.string.play_now, R.string.play_now), PlaylistPlay.entries.map(::entryPlayLabel))
    }

    @Test fun devicePreferencesReverseIndependentlyAndRevealTheirOwnRows() = runBlocking {
        val file = java.io.File(context.cacheDir, "swipes-test.properties")
        val store = DeviceSettingsStore(file)
        val history = EditHistory<ReversibleEdit>()
        val reveals = mutableListOf<SettingKey>()
        val right = EpisodeSwipeDirection.Right
        val left = EpisodeSwipeDirection.Left
        suspend fun assign(direction: EpisodeSwipeDirection, value: EpisodeSwipeAction): AppMessage? {
            val (message, step) = context.changeDeviceSetting(direction.settingKey, store.episodeSwipes[direction],
                value, ::swipeChoiceLabel, { reveals.add(it.key) }) { store.setEpisodeSwipe(direction, it) } ?: return null
            history.record(step)
            return message
        }
        val first = checkNotNull(assign(right, EpisodeSwipeAction.Star))
        assertEquals(R.string.setting_changed_to, first.resource)
        assertEquals("Play", first.previousSettingValue)
        assertEquals(listOf("Swipe right", "Star"), first.formatArgs)
        assertNull(assign(right, EpisodeSwipeAction.Star))
        assign(left, EpisodeSwipeAction.Play)
        var resume = false
        val resumeEdit = context.changeDeviceSetting(SettingKey.ResumeContext, resume, true,
            { if (it) R.string.m4_on else R.string.m4_off }, { reveals.add(it.key) }) { resume = it }
        history.record(checkNotNull(resumeEdit).second)
        suspend fun reverse(redo: Boolean, key: SettingKey, expected: String) {
            val count = reveals.size
            assertTrue(history.reverse(redo) { step ->
                step.apply().also {
                    val feedback = checkNotNull(it.feedback)
                    assertEquals(R.string.setting_back_to, feedback.resource)
                    assertEquals(expected, feedback.formatArgs.last())
                }
            })
            assertEquals(count + 1, reveals.size)
            assertEquals(key, reveals.last())
        }
        assertTrue(resume)
        reverse(false, SettingKey.ResumeContext, "Off")
        assertFalse(resume)
        reverse(false, SettingKey.SwipeLeft, "Star")
        assertEquals(EpisodeSwipeAction.Star, store.episodeSwipes.right)
        reverse(false, SettingKey.SwipeRight, "Play")
        assertNull(history.undo)
        assertEquals(EpisodeSwipeAction.Play, DeviceSettingsStore(file).episodeSwipes.right)
        reverse(true, SettingKey.SwipeRight, "Star")
        reverse(true, SettingKey.SwipeLeft, "Play")
        reverse(true, SettingKey.ResumeContext, "On")
        assertTrue(resume)
        assertNull(history.redo)
        assertEquals(EpisodeSwipeAction.Play, DeviceSettingsStore(file).episodeSwipes.left)
    }

    @Test fun failedPreferenceUndoKeepsHistoryAndDoesNotRevealASuccess() = runBlocking {
        val history = EditHistory<ReversibleEdit>()
        var saved = false
        var revealed = false
        val edit = context.changeDeviceSetting(SettingKey.ResumeContext, false, true,
            { if (it) R.string.m4_on else R.string.m4_off }, { revealed = true }) {
            if (!it) throw java.io.IOException("write failed")
            saved = it
        }
        val inverse = checkNotNull(edit).second
        history.record(inverse)
        try {
            history.reverse { it.apply() }
            fail("Failed write should keep the Undo action")
        } catch (_: java.io.IOException) {
            assertSame(inverse, history.undo)
            assertNull(history.redo)
            assertFalse(revealed)
            assertTrue(saved)
        }
    }
}
