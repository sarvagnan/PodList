package app.podlist.data

import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.util.Properties
import app.podlist.domain.PlayChoices
import app.podlist.domain.PlayPlacement
import app.podlist.domain.PlaylistPlay
import app.podlist.domain.ProtocolJson
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString

/** Installation settings exist before a Library session, and never sync between Devices. */
class DeviceSettingsStore(private val file: File) {
    private val values = Properties().apply { if (file.exists()) file.inputStream().use(::load) }

    var serverAddressDraft: String?
        @Synchronized get() = values.getProperty("serverAddressDraft")
        @Synchronized set(value) { put("serverAddressDraft", value) }

    var serverAddressSelection: String?
        @Synchronized get() = values.getProperty("serverAddressSelection")
        @Synchronized set(value) { put("serverAddressSelection", value) }

    @Synchronized fun writeServerDraft(draft: ServerDraft) =
        putAll(mapOf("serverAddressDraft" to draft.address, "serverAddressSelection" to draft.selection))

    @Synchronized fun serverDraftRevision(): String? = values.getProperty("serverDraftRevision")

    @Synchronized fun writeServerCheckpoint(changes: Map<String, String>, revision: String) =
        putAll(changes + ("serverDraftRevision" to revision))

    @Synchronized fun restoreServerCheckpoint(checkpoint: DraftCheckpoint) {
        if (checkpoint.follows(serverDraftRevision())) writeServerCheckpoint(checkpoint.values, checkpoint.revision)
    }

    @Synchronized fun serverDraft() = ServerDraft(serverAddressDraft, serverAddressSelection)
    @Synchronized fun retainedServerDraft(): ServerDraft? = values.getProperty("discardedServerDraft")?.let { ProtocolJson.decodeFromString<ServerDraft>(it) }
    @Synchronized fun replaceServerDraft(next: ServerDraft): ServerDraft {
        val before = serverDraft()
        putAll(mapOf("discardedServerDraft" to ProtocolJson.encodeToString(before), "serverAddressDraft" to next.address, "serverAddressSelection" to next.selection))
        return before
    }

    var appearance: Appearance
        @Synchronized get() = Appearance.entries.find { it.name == values.getProperty("appearance") } ?: Appearance.System
        @Synchronized set(value) { put("appearance", value.name) }

    /** Applies whenever the app is dark, whether chosen here or by the system. */
    var trueBlack: Boolean
        @Synchronized get() = values.getProperty("trueBlack") == "true"
        @Synchronized set(value) { put("trueBlack", value.toString()) }

    /** Only what someone chose here before Devices shared these. Nothing is left once they are shared. */
    var playChoices: PlayChoices
        @Synchronized get() = PlayChoices(
            PlayPlacement.entries.find { it.key == values.getProperty("playPlacement") },
            PlaylistPlay.entries.find { it.key == values.getProperty("playlistPlay") },
            values.getProperty("resumeContext")?.toBooleanStrictOrNull())
        set(value) = keepPlayChoices(value, new = PlayChoices())

    /** Those of [playChoices] that someone made since the server last said that it can't share them. */
    val newPlayChoices: PlayChoices
        @Synchronized get() {
            val names = values.getProperty("newPlayChoices").orEmpty().split(',')
            return playChoices.run { PlayChoices(playPlacement.takeIf { "playPlacement" in names },
                playlistPlay.takeIf { "playlistPlay" in names }, resumeContext.takeIf { "resumeContext" in names }) }
        }

    @Synchronized fun keepPlayChoices(all: PlayChoices, new: PlayChoices) = putAll(mapOf(
        "playPlacement" to all.playPlacement?.key, "playlistPlay" to all.playlistPlay?.key, "resumeContext" to all.resumeContext?.toString(),
        "newPlayChoices" to listOfNotNull(new.playPlacement?.let { "playPlacement" }, new.playlistPlay?.let { "playlistPlay" },
            new.resumeContext?.let { "resumeContext" }).joinToString(",").ifEmpty { null }))

    @Synchronized fun directoryLayout(page: DirectoryPage): DirectoryLayout = DirectoryLayout(
        DirectoryStyle.entries.find { it.name == values.getProperty("layout${page.name}Style") } ?: DirectoryLayout.Default.style,
        DirectoryOrder.entries.find { it.name == values.getProperty("layout${page.name}Order") && it in page.orders } ?: DirectoryLayout.Default.order
    )

    /** The defaults are stored as nothing, so a later default reaches everyone who never chose. */
    @Synchronized fun setDirectoryLayout(page: DirectoryPage, layout: DirectoryLayout) = putAll(mapOf(
        "layout${page.name}Style" to layout.style.name.takeIf { layout.style != DirectoryLayout.Default.style },
        "layout${page.name}Order" to layout.order.name.takeIf { layout.order != DirectoryLayout.Default.order }
    ))

    val episodeSwipes: EpisodeSwipeSettings
        @Synchronized get() = EpisodeSwipeSettings(
            swipeAction(EpisodeSwipeDirection.Right, EpisodeSwipeAction.Play),
            swipeAction(EpisodeSwipeDirection.Left, EpisodeSwipeAction.Star)
        )

    @Synchronized fun setEpisodeSwipe(direction: EpisodeSwipeDirection, action: EpisodeSwipeAction) {
        put(direction.preferenceKey, action.name)
    }

    private fun swipeAction(direction: EpisodeSwipeDirection, default: EpisodeSwipeAction): EpisodeSwipeAction {
        val stored = values.getProperty(direction.preferenceKey)
        return EpisodeSwipeAction.entries.find { it.name == stored } ?: default
    }

    // Finish the durable write before acknowledging an edit. Replacement is atomic, so task removal
    // or a killed process leaves either the previous complete settings or the new complete settings.
    private fun put(key: String, value: String?) = putAll(mapOf(key to value))

    private fun putAll(changes: Map<String, String?>) {
        val next = Properties().apply {
            putAll(this@DeviceSettingsStore.values)
            changes.forEach { (key, value) -> if (value == null) remove(key) else setProperty(key, value) }
        }
        file.parentFile?.mkdirs()
        val temporary = File(file.path + ".tmp")
        FileOutputStream(temporary).use { output -> next.store(output, null); output.fd.sync() }
        Files.move(temporary.toPath(), file.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
        values.clear()
        values.putAll(next)
    }
}

enum class EpisodeSwipeAction { Play, Star, MarkPlayed, AddToPlaylist, Download, None }

enum class EpisodeSwipeDirection(internal val preferenceKey: String) {
    Right("episodeSwipeRight"), Left("episodeSwipeLeft")
}

data class EpisodeSwipeSettings(
    val right: EpisodeSwipeAction = EpisodeSwipeAction.Play,
    val left: EpisodeSwipeAction = EpisodeSwipeAction.Star
) {
    operator fun get(direction: EpisodeSwipeDirection): EpisodeSwipeAction = when (direction) {
        EpisodeSwipeDirection.Right -> right
        EpisodeSwipeDirection.Left -> left
    }
}

/** How one directory page is laid out on this Device. */
enum class DirectoryStyle { Comfortable, Compact, Cards }
enum class DirectoryOrder { Saved, Name, ActiveFirst }
enum class DirectoryPage(val orders: List<DirectoryOrder>) {
    Views(listOf(DirectoryOrder.Saved, DirectoryOrder.Name)),
    Playlists(listOf(DirectoryOrder.Saved, DirectoryOrder.Name, DirectoryOrder.ActiveFirst))
}
data class DirectoryLayout(val style: DirectoryStyle = DirectoryStyle.Comfortable, val order: DirectoryOrder = DirectoryOrder.Saved) {
    companion object { val Default = DirectoryLayout() }
}

enum class Appearance {
    System, Light, Dark;

    fun isDark(systemDark: Boolean): Boolean = when (this) {
        System -> systemDark
        Light -> false
        Dark -> true
    }
}

@Serializable
data class ServerDraft(val address: String?, val selection: String?)
