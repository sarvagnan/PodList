package app.podlist.data

import app.podlist.domain.PlayPlacement
import app.podlist.domain.PlaylistPlay
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.io.TempDir
import java.io.File
import java.nio.file.Path
import kotlin.test.*

class DeviceSettingsStoreTest {
    @TempDir lateinit var directory: Path
    private val file: File get() = directory.resolve("device-settings.properties").toFile()

    @Test fun `first run needs no Library and defaults to system appearance`() {
        val store = DeviceSettingsStore(file)
        assertNull(store.serverAddressDraft)
        assertEquals(Appearance.System, store.appearance)
        assertFalse(file.exists())
    }

    @Test fun `episode swipe defaults need no saved settings and choices survive restart independently`() {
        val store = DeviceSettingsStore(file)
        assertEquals(EpisodeSwipeAction.Play, store.episodeSwipes.right)
        assertEquals(EpisodeSwipeAction.Star, store.episodeSwipes.left)
        assertFalse(file.exists())

        store.setEpisodeSwipe(EpisodeSwipeDirection.Right, EpisodeSwipeAction.None)
        val restarted = DeviceSettingsStore(file)
        assertEquals(EpisodeSwipeSettings(right = EpisodeSwipeAction.None), restarted.episodeSwipes)
        restarted.setEpisodeSwipe(EpisodeSwipeDirection.Left, EpisodeSwipeAction.Download)
        assertEquals(EpisodeSwipeSettings(EpisodeSwipeAction.None, EpisodeSwipeAction.Download), DeviceSettingsStore(file).episodeSwipes)
    }

    @Test fun `Play goes before the current Episode until chosen otherwise and the choice survives restart`() {
        val store = DeviceSettingsStore(file)
        assertEquals(PlayPlacement.BeforeCurrent, store.playPlacement)
        assertFalse(file.exists())
        store.playPlacement = PlayPlacement.Top
        assertEquals(PlayPlacement.Top, DeviceSettingsStore(file).playPlacement)
        file.writeText("playPlacement=elsewhere\n")
        assertEquals(PlayPlacement.BeforeCurrent, DeviceSettingsStore(file).playPlacement)
    }

    @Test fun `playing from a Playlist keeps the order until chosen otherwise and the choice survives restart`() {
        val store = DeviceSettingsStore(file)
        assertEquals(PlaylistPlay.Keep, store.playlistPlay)
        store.playlistPlay = PlaylistPlay.Top
        assertEquals(PlaylistPlay.Top, DeviceSettingsStore(file).playlistPlay)
        file.writeText("playlistPlay=elsewhere\n")
        assertEquals(PlaylistPlay.Keep, DeviceSettingsStore(file).playlistPlay)
    }

    @Test fun `true black and page layouts survive restart and reset to nothing stored`() {
        val store = DeviceSettingsStore(file)
        assertFalse(store.trueBlack)
        for (page in DirectoryPage.entries) assertEquals(DirectoryLayout.Default, store.directoryLayout(page))
        assertFalse(file.exists())

        store.trueBlack = true
        val cards = DirectoryLayout(DirectoryStyle.Cards, DirectoryOrder.ActiveFirst)
        store.setDirectoryLayout(DirectoryPage.Playlists, cards)
        val restarted = DeviceSettingsStore(file)
        assertTrue(restarted.trueBlack)
        assertEquals(cards, restarted.directoryLayout(DirectoryPage.Playlists))
        assertEquals(DirectoryLayout.Default, restarted.directoryLayout(DirectoryPage.Views))
        restarted.setDirectoryLayout(DirectoryPage.Playlists, DirectoryLayout.Default)
        assertFalse("layout" in file.readText())
    }

    @Test fun `an unknown or unsupported saved layout falls back to the default`() {
        file.writeText("layoutViewsStyle=Mosaic\nlayoutViewsOrder=ActiveFirst\n")
        assertEquals(DirectoryLayout.Default, DeviceSettingsStore(file).directoryLayout(DirectoryPage.Views))
    }

    @Test fun `raw address survives form removal and a fresh store without a Library session`() {
        for (raw in listOf("https://pod.example:84/", "  https://例.example/part%20typed  ", "https://", "")) {
            DeviceSettingsStore(file).serverAddressDraft = raw
            assertEquals(raw, DeviceSettingsStore(file).serverAddressDraft)
        }
    }

    @Test fun `explicit discard or successful connection clears the draft durably but keeps appearance`() {
        val store = DeviceSettingsStore(file)
        store.appearance = Appearance.Light
        store.serverAddressDraft = "https://pod.example"
        store.serverAddressDraft = null
        assertNull(DeviceSettingsStore(file).serverAddressDraft)
        assertEquals(Appearance.Light, DeviceSettingsStore(file).appearance)
    }

    @Test fun `an interrupted temporary write cannot replace the last acknowledged draft`() {
        DeviceSettingsStore(file).serverAddressDraft = "https://kept.example"
        File(file.path + ".tmp").writeText("serverAddressDraft=https://partial")
        assertEquals("https://kept.example", DeviceSettingsStore(file).serverAddressDraft)
        DeviceSettingsStore(file).appearance = Appearance.Dark
        assertEquals("https://kept.example", DeviceSettingsStore(file).serverAddressDraft)
        assertFalse(File(file.path + ".tmp").exists())
    }

    @Test fun `every appearance persists across recreation and resolves independently of the system`() {
        for (appearance in Appearance.entries) {
            DeviceSettingsStore(file).appearance = appearance
            assertEquals(appearance, DeviceSettingsStore(file).appearance)
        }
        assertFalse(Appearance.System.isDark(false))
        assertTrue(Appearance.System.isDark(true))
        assertFalse(Appearance.Light.isDark(false))
        assertFalse(Appearance.Light.isDark(true))
        assertTrue(Appearance.Dark.isDark(false))
        assertTrue(Appearance.Dark.isDark(true))
    }

    @Test fun `an unknown appearance uses system default without losing the draft`() {
        file.writeText("appearance=future-choice\nserverAddressDraft=https://kept.example\n")
        assertEquals(Appearance.System, DeviceSettingsStore(file).appearance)
        assertEquals("https://kept.example", DeviceSettingsStore(file).serverAddressDraft)
    }
}
