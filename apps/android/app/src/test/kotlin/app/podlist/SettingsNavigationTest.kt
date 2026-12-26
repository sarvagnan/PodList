package app.podlist

import android.content.ComponentName
import androidx.activity.BackEventCompat
import androidx.activity.ComponentActivity
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.lifecycle.ViewModelProvider
import app.podlist.data.LocalDatabase
import app.podlist.data.PlaybackMetadata
import app.podlist.data.saveBrowsingContext
import app.podlist.domain.BrowsingContext
import app.podlist.domain.DefaultPlaylistId
import app.podlist.domain.PlaybackSettingsOverride
import app.podlist.domain.SettingsPage
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.junit.runners.model.FrameworkMethod
import org.robolectric.internal.bytecode.InstrumentationConfiguration
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

// JNI associates a library with a single class loader. Share the pure JNI bridge
// with the audio tests while keeping Android and the rest of the app sandboxed.
class AudioTestRunner(testClass: Class<*>) : RobolectricTestRunner(testClass) {
    override fun createClassLoaderConfig(method: FrameworkMethod): InstrumentationConfiguration =
        InstrumentationConfiguration.Builder(super.createClassLoaderConfig(method))
            .doNotAcquireClass(PcmEffects::class.java)
            .build()
}

@RunWith(AudioTestRunner::class)
@Config(qualifiers = "w410dp-h890dp-mdpi")
class SettingsNavigationTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    private lateinit var model: AppModel
    private lateinit var db: LocalDatabase

    @After fun tearDown() {
        compose.activityRule.scenario.close()
        if (::db.isInitialized) db.close()
    }

    private fun launch(context: BrowsingContext = BrowsingContext()) {
        val app = compose.activity.application
        shadowOf(app).declareComponentUnbindable(ComponentName(app, PlaybackService::class.java))
        model = ViewModelProvider(compose.activity)[AppModel::class.java]
        db = LocalDatabase(":memory:", standalone = true)
        db.ensureState()
        db.setMeta("userCursor", "0")
        db.saveBrowsingContext(context)
        val session = Session(ReviewTestLibrarySource(), db, "test")
        compose.setContent { MaterialTheme { ConnectedShell(model, session) } }
        compose.waitUntil(5_000) { compose.onAllNodes(hasContentDescription("Settings") or hasContentDescription("Back")).fetchSemanticsNodes().isNotEmpty() }
    }

    private fun settings() {
        compose.onNodeWithContentDescription("Settings").performClick()
        compose.onNodeWithText("Settings").assertIsDisplayed()
    }

    private fun settingsList(): SemanticsNodeInteraction {
        // The toolbar appears before the first database snapshot mounts the list.
        compose.waitUntil(5_000) {
            compose.onAllNodesWithTag(SettingsListTag).fetchSemanticsNodes().isNotEmpty()
        }
        return compose.onNodeWithTag(SettingsListTag).assertIsDisplayed()
    }

    private fun assertTabsWithoutSelection() {
        for (label in listOf("Views", "Playlists", "Library")) {
            compose.onNode(hasText(label) and hasClickAction()).assertIsDisplayed().assertIsEnabled().assertIsNotSelected()
        }
    }

    private fun tab(name: String) = compose.onNode(hasText(name) and hasClickAction()).performClick()
    private fun back() = compose.runOnIdle { compose.activity.onBackPressedDispatcher.onBackPressed() }

    @Test fun backFromPlaylistsDoesNotReopenViewsSettings() {
        launch()
        settings()
        assertTabsWithoutSelection()
        tab("Playlists")
        compose.onNodeWithContentDescription("New Playlist").assertIsDisplayed()
        back()
        compose.onNodeWithText("Settings").assertDoesNotExist()
        compose.onNodeWithContentDescription("New View").assertIsDisplayed()
    }

    @Test fun switchingFromSettingsRestoresTheOtherTabsDetail() {
        launch(BrowsingContext(stacks = mapOf("Playlists" to listOf("playlist:$DefaultPlaylistId"))))
        settings()
        assertTabsWithoutSelection()
        tab("Playlists")
        compose.onNodeWithContentDescription("Playlist settings").assertIsDisplayed()
    }

    @Test fun originalTabFromNestedSettingsRestoresDetailAndReselectStillOpensRoot() {
        launch(BrowsingContext("Playlists", mapOf("Playlists" to listOf("playlist:$DefaultPlaylistId")),
            settingsPage = SettingsPage.ListeningStats))
        assertTabsWithoutSelection()
        tab("Playlists")
        compose.onNodeWithContentDescription("Playlist settings").assertIsDisplayed()
        tab("Playlists")
        compose.onNodeWithContentDescription("New Playlist").assertIsDisplayed()
        compose.onNodeWithContentDescription("Playlist settings").assertDoesNotExist()
    }

    @Test fun settingsBackReturnsToItsOriginBeforeRootBack() {
        launch(BrowsingContext(destination = "Library"))
        settings()
        back()
        compose.onNodeWithContentDescription("Add podcasts").assertIsDisplayed()
        back()
        compose.onNodeWithContentDescription("New View").assertIsDisplayed()
    }

    private fun open(group: String) {
        settingsList().performScrollToNode(hasText(group) and hasClickAction())
        compose.onNode(hasText(group) and hasClickAction()).performClick()
    }

    private fun assertOnPage(vararg labels: String) {
        compose.waitUntil(5_000) { compose.onAllNodesWithTag(SettingsPageTag).fetchSemanticsNodes().isNotEmpty() }
        for (label in labels) compose.onNodeWithTag(SettingsPageTag).performScrollToNode(hasText(label))
    }

    @Test fun eachSharedGroupOpensItsOwnPageInOrder() {
        launch()
        settings()
        settingsList()
        val groups = listOf("Playback", "Playlists and Podcasts", "Appearance", "Server", "Automation", "Help")
        val tops = groups.map { compose.onNode(hasText(it) and hasClickAction()).getUnclippedBoundsInRoot().top }
        assertEquals(tops.sorted(), tops)
        open("Playback")
        assertOnPage("Play puts an Episode", "Speed", "Skip intro", "Skip outro", "Resume with context", "Sound", "Volume boost", "Trim silence")
        back()
        open("Playlists and Podcasts")
        assertOnPage("Keep deleted Playlists", "Check feeds", "Import OPML", "Export OPML")
        back()
        open("Appearance")
        assertOnPage("Theme", "True black", "Views layout", "Playlists layout", "Episode swipes", "Swipe right", "Swipe left")
        back()
        open("Automation")
        assertOnPage("Launcher shortcuts", "Media controls")
        back()
        open("Help")
        assertOnPage("Getting started", "Listening stats", "Keyboard shortcuts")
        back()
        open("Server")
        compose.onNodeWithText("Server address").assertExists()
        back()
        settingsList()
    }

    @Test fun playChoicesSayWhenTheyStayOnThisDevice() {
        launch(BrowsingContext(settingsPage = SettingsPage.Playback))
        val helps = listOf("When you play outside a Playlist.", "When you play an Entry from its list.", "After a pause of 10 seconds or more, replay up to 12 seconds.")
        assertOnPage(*helps.toTypedArray())
        compose.onNode(hasText("until the server is updated", substring = true)).assertDoesNotExist()
        compose.runOnIdle { model.playChoicesStayHere.value = true }
        assertOnPage(*helps.map { "$it On this device, until the server is updated." }.toTypedArray())
    }

    @Test fun wherePlayPutsAnEpisodeOffersTwoChoicesWithTheDefaultChosen() {
        launch(BrowsingContext(settingsPage = SettingsPage.Playback))
        assertOnPage("Play puts an Episode")
        compose.onNodeWithText("Before the current Episode").assertIsDisplayed()
        compose.onNodeWithText("At the top of the Playlist").assertDoesNotExist()
        compose.onNodeWithText("Play puts an Episode").performClick()
        compose.onNode(hasText("Before the current Episode") and isSelectable()).assertIsSelected()
        compose.onNode(hasText("At the top of the Playlist") and isSelectable()).assertIsNotSelected()
    }

    @Test
    @Config(qualifiers = "w1280dp-h800dp-mdpi")
    fun wideSettingsShowsTheFirstGroupBesideTheListAndMarksTheOpenOne() {
        launch(BrowsingContext(destination = "Library"))
        settings()
        settingsList()
        assertOnPage("Speed")
        compose.onNode(hasText("Playback") and hasClickAction()).assertIsSelected()
        open("Help")
        assertOnPage("Listening stats")
        compose.onNode(hasText("Help") and hasClickAction()).assertIsSelected()
        compose.onNode(hasText("Playback") and hasClickAction()).assertIsNotSelected()
        back()
        assertOnPage("Speed")
        back()
        compose.onNodeWithContentDescription("Add podcasts").assertIsDisplayed()
    }

    @Test fun nestedSettingsUsesOneBackStepPerPageAndRespectsGestureCancellation() {
        launch(BrowsingContext("Library", mapOf("Library" to listOf("settings", "listening-stats"))))
        compose.onNodeWithText("Listening stats").assertIsDisplayed()
        val dispatcher = compose.activity.onBackPressedDispatcher
        fun swipe() {
            compose.runOnIdle { dispatcher.dispatchOnBackStarted(BackEventCompat(0f, 400f, 0f, BackEventCompat.EDGE_LEFT)) }
            compose.runOnIdle { dispatcher.dispatchOnBackProgressed(BackEventCompat(150f, 400f, 0.6f, BackEventCompat.EDGE_LEFT)) }
        }
        swipe()
        compose.runOnIdle { dispatcher.dispatchOnBackCancelled() }
        compose.onNodeWithText("Listening stats").assertIsDisplayed()
        swipe()
        back()
        assertOnPage("Getting started")
        compose.onNodeWithContentDescription("Back").performClick()
        compose.onNodeWithText("Settings").assertIsDisplayed()
        compose.onNodeWithContentDescription("Back").performClick()
        compose.onNodeWithContentDescription("Add podcasts").assertIsDisplayed()
    }

    @Test fun returningToTabWithOldSettingsHistoryRestoresItsPlaylist() {
        launch(BrowsingContext(stacks = mapOf("Playlists" to listOf("playlist:$DefaultPlaylistId", "settings", "server"))))
        tab("Playlists")
        compose.onNodeWithContentDescription("Playlist settings").assertIsDisplayed()
    }

    @Test fun legacyServerHistoryReturnsThroughSettingsToOriginalPlaylist() {
        launch(BrowsingContext("Playlists", mapOf("Playlists" to listOf("playlist:$DefaultPlaylistId", "settings", "server"))))
        assertTabsWithoutSelection()
        back()
        compose.onNodeWithText("Settings").assertIsDisplayed()
        back()
        compose.onNodeWithContentDescription("Playlist settings").assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "w1280dp-h800dp-mdpi")
    fun settingsKeepsRailAndReplacesBothPanesAndRestoresOriginalDetail() {
        launch(BrowsingContext("Playlists", mapOf("Playlists" to listOf("playlist:$DefaultPlaylistId"))))
        compose.onNodeWithContentDescription("Playlist settings").assertIsDisplayed()
        settings()
        assertTabsWithoutSelection()
        compose.onNodeWithContentDescription("New Playlist").assertDoesNotExist()
        compose.onNodeWithContentDescription("Playlist settings").assertDoesNotExist()
        compose.onNodeWithContentDescription("Back").performClick()
        compose.onNodeWithContentDescription("Playlist settings").assertIsDisplayed()
        compose.onNodeWithContentDescription("New Playlist").assertIsDisplayed()
    }

    @Test fun nestedPageReturnsToSameSettingsListAndThenOrigin() {
        launch(BrowsingContext(destination = "Library"))
        settings()
        open("Help")
        assertOnPage("Listening stats")
        compose.onNodeWithText("Listening stats").performClick()
        compose.onNodeWithTag(SettingsPageTag).assertDoesNotExist()
        compose.onNodeWithTag(SettingsListTag).assertDoesNotExist()
        assertTabsWithoutSelection()
        back()
        assertOnPage("Listening stats")
        back()
        settingsList()
        back()
        compose.onNodeWithContentDescription("Add podcasts").assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "w1280dp-h800dp-mdpi")
    fun tabletSettingsHasItsOwnListAndDetailWithOneBackAction() {
        launch(BrowsingContext(destination = "Library", settingsPage = SettingsPage.ListeningStats))
        assertTabsWithoutSelection()
        settingsList()
        compose.onNodeWithContentDescription("Back").performClick()
        assertOnPage("Getting started")
        compose.onNodeWithContentDescription("Back").performClick()
        compose.onNodeWithText("Settings").assertIsDisplayed()
        back()
        compose.onNodeWithContentDescription("Add podcasts").assertIsDisplayed()
    }

    @Test fun restoringServerDraftDoesNotReplaceTheCurrentTab() {
        launch(BrowsingContext(destination = "Playlists"))
        compose.runOnIdle { model.requestReveal(Reveal("server")) }
        compose.onNodeWithText("Server").assertIsDisplayed()
        assertTabsWithoutSelection()
        back()
        compose.onNodeWithText("Settings").assertIsDisplayed()
        back()
        compose.onNodeWithContentDescription("New Playlist").assertIsDisplayed()
    }

    @Test fun playerRemainsAvailableAndBackCollapsesItBeforeLeavingSettings() {
        launch()
        val metadata = PlaybackMetadata("ep", "sub", "Episode", "Show", null,
            600.0, null, null, emptyList(), PlaybackSettingsOverride(), null)
        compose.runOnIdle { model.playback.value = PlaybackUi(DefaultPlaylistId, "Default", metadata, 0.0, 600.0, true, 1f, 0, null) }
        settings()
        val mini = compose.onNodeWithContentDescription("Now Playing:", substring = true)
        mini.assertIsDisplayed().performClick()
        mini.assertDoesNotExist()
        val seek = compose.onNodeWithContentDescription("Position")
        seek.assertRangeInfoEquals(ProgressBarRangeInfo(0f, 0f..600f))
        compose.runOnIdle { model.playbackProgress.value = PlaybackProgress("ep", 125.0, 630.0) }
        seek.assertRangeInfoEquals(ProgressBarRangeInfo(125f, 0f..630f))
        back()
        mini.assertIsDisplayed()
        compose.onNodeWithText("Settings").assertIsDisplayed()
        back()
        compose.onNodeWithContentDescription("New View").assertIsDisplayed()
    }
}
