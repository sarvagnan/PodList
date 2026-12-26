package app.podlist

import android.app.Application
import app.podlist.domain.PlayChoices
import app.podlist.domain.PlayPlacement
import app.podlist.domain.PlaylistPlay
import java.io.File
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** An earlier version kept the play choices on this Device. They move to the shared State once. */
@RunWith(AudioTestRunner::class)
@Config(application = PodListApplication::class)
class PlayChoicesCarryTest : PlaybackServiceHarness() {
    private val file get() = File(RuntimeEnvironment.getApplication().filesDir, "device-settings.properties")

    override fun beforeStart(app: Application) {
        file.writeText("playPlacement=top\n")
        app.getSharedPreferences("connection", 0).edit().putBoolean("resumeContext", true).commit()
    }

    @Test fun choicesMadeHereBecomeTheSharedOnesAndLaterOnesGoThere() {
        await("carried") { db.loadState().playChoices == PlayChoices(PlayPlacement.Top, null, true) }
        await("forgotten here") { "playPlacement" !in file.readText() && "resumeContext" !in file.readText() }
        assertFalse(RuntimeEnvironment.getApplication().getSharedPreferences("connection", 0).contains("resumeContext"))
        assertEquals(PlayPlacement.Top to true, model.playPlacement.value to model.resumeContext.value)
        assertEquals("Never chosen, so not carried", PlaylistPlay.Default, model.playlistPlay.value)
        assertTrue("Nothing was replaced", model.messages.tryReceive().isFailure)

        model.setPlaylistPlay(PlaylistPlay.Top)
        await("shared") { db.loadState().playChoices == PlayChoices(PlayPlacement.Top, PlaylistPlay.Top, true) }
        assertFalse("playlistPlay" in file.readText())

        // As another Device would.
        db.record(app.podlist.domain.Change.SetPlayChoices(PlayChoices(playPlacement = PlayPlacement.BeforeCurrent, resumeContext = false), ifUnset = false),
            System.currentTimeMillis())
        model.revision.value++
        await("followed") { model.playPlacement.value == PlayPlacement.BeforeCurrent && !model.resumeContext.value }
    }
}
