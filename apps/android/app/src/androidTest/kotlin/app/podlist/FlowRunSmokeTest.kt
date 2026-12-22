package app.podlist

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.ExternalResource
import org.junit.rules.RuleChain
import org.junit.runner.RunWith

/** Real UI only: no model/database calls for completing tasks or preparing server data. */
@RunWith(AndroidJUnit4::class)
class FlowRunSmokeTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val server = InstrumentationRegistry.getArguments().getString("server")
    private val compose = createAndroidComposeRule<MainActivity>()
    // PodListTestRunner clears ALL storage before Application/providers initialise. This rule
    // removes app-owned data from preceding component tests, before ActivityScenario launches.
    // Keep WorkManager's live framework database: deleting it here would corrupt its singleton.
    private val freshInstall = object : ExternalResource() {
        override fun before() {
            assumeTrue("Pass a disposable demo server address using the server instrumentation argument", server != null)
            check(instrumentation is PodListTestRunner) { "Run with app.podlist.PodListTestRunner for fresh-install isolation" }
            val context = instrumentation.targetContext
            val application = context.applicationContext as PodListApplication
            check(!application.modelInitialized) { "An earlier test initialised the Application model; use a test-owned AppModel" }
            val preferences = java.io.File(context.dataDir, "shared_prefs")
            preferences.listFiles().orEmpty().filter { it.extension == "xml" }.forEach {
                check(context.getSharedPreferences(it.nameWithoutExtension, 0).edit().clear().commit())
            }
            context.databaseList().filter { it.startsWith("library-") && it.endsWith(".sqlite") }.forEach { check(context.deleteDatabase(it)) }
            context.filesDir.listFiles().orEmpty().forEach { check(it.deleteRecursively()) }
        }
    }
    @get:Rule val rules: RuleChain = RuleChain.outerRule(freshInstall).around(compose)

    @Test fun playingAnEntryOpensAndDismissesTheNowPlayingDrawer() {
        click(flowControl("Connect to a server"))
        val address = flowField("Server address")
        awaitPresent(address)
        compose.onNode(address).performTextReplacement(checkNotNull(server))
        // A paired test server needs a fresh, single-use invitation on each clean install.
        InstrumentationRegistry.getArguments().getString("pairingCode")?.let { code ->
            val pairing = flowField(compose.activity.getString(R.string.pairing_code))
            compose.onNode(pairing).performScrollTo().performTextReplacement(code)
        }
        click(flowControl("Check and connect"))
        click(flowNavigation("Playlists"))
        val expanded = compose.activity.resources.configuration.screenWidthDp >= 840
        val preview = hasText(compose.activity.getString(R.string.preview_open_playlist))
        if (expanded) {
            awaitPresent(preview)
            compose.onNode(preview).assertIsDisplayed()
            compose.onAllNodes(flowControl("Back")).assertCountEquals(0)
        }
        click(flowControl("Default"))

        val playEntry = flowControl("Play from here")
        awaitPresent(playEntry)
        if (expanded) {
            val directoryRow = flowControl("Default") and isSelected()
            compose.onNode(directoryRow).assertIsDisplayed().performClick()
            // Reselecting the visible row must not push another copy of the detail.
            click(flowControl("Back"))
            awaitPresent(preview)
            click(flowControl("Default"))
            awaitPresent(playEntry)
            click(flowNavigation("Library"))
            awaitPresent(hasText(compose.activity.getString(R.string.preview_latest)))
            click(flowNavigation("Playlists"))
            awaitPresent(playEntry)
            compose.onNode(directoryRow).assertIsDisplayed()
        }
        compose.onAllNodes(playEntry).onFirst().assertIsDisplayed().performClick()
        val miniPlayer = flowControl("Now Playing:", substring = true)
        val pause = flowControl("Pause")
        awaitPresent(miniPlayer)
        awaitPresent(pause)
        compose.onNode(miniPlayer).assertIsDisplayed()

        click(miniPlayer)
        val collapse = flowControl("Collapse Now Playing")
        awaitPresent(collapse)
        compose.onNode(collapse).assertIsDisplayed()
        compose.onNode(pause).assertIsDisplayed()

        click(collapse)
        compose.waitUntil(10_000) { compose.onAllNodes(collapse).fetchSemanticsNodes().isEmpty() }
        compose.onNode(miniPlayer).assertIsDisplayed()
        compose.onAllNodes(hasContentDescription("Drag to reorder Entry")).onFirst().assertIsDisplayed()
        click(pause)
        awaitPresent(flowControl("Play"))
    }

    private fun awaitPresent(matcher: SemanticsMatcher) {
        compose.waitUntil(90_000) { compose.onAllNodes(matcher).fetchSemanticsNodes().isNotEmpty() }
    }

    private fun click(matcher: SemanticsMatcher) {
        awaitPresent(matcher)
        compose.onNode(matcher).performClick()
    }
}
