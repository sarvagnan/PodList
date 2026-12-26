package app.podlist.domain

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import uniffi.podlist_core_ffi.coreSettlePlayChoicesJson

/**
 * How Play behaves, the same on every Device since protocol 13. Null was never chosen, which
 * differs from a chosen default: only that takes over what a Device had before.
 */
@Serializable data class PlayChoices(
    val playPlacement: PlayPlacement? = null,
    val playlistPlay: PlaylistPlay? = null,
    /** Resume with context: go back a little when playing again after a pause. */
    val resumeContext: Boolean? = null
) {
    private infix fun or(other: PlayChoices) = PlayChoices(
        playPlacement ?: other.playPlacement, playlistPlay ?: other.playlistPlay, resumeContext ?: other.resumeContext)

    /** [newer] where it says something, and this elsewhere. */
    fun with(newer: PlayChoices) = newer or this
    /** Only what [other] says nothing about. */
    fun without(other: PlayChoices) = PlayChoices(playPlacement.takeIf { other.playPlacement == null },
        playlistPlay.takeIf { other.playlistPlay == null }, resumeContext.takeIf { other.resumeContext == null })

    /** [now] is what to go by, with every choice present. */
    @Serializable data class Settled(val carry: PlayChoices?, val replaced: List<Replaced>, val now: PlayChoices)

    /** A choice made on this Device that another Device's replaced. */
    @Serializable sealed interface Replaced {
        @Serializable @SerialName("playPlacement") data class Placement(val from: PlayPlacement, val to: PlayPlacement) : Replaced
        @Serializable @SerialName("playlistPlay") data class FromPlaylist(val from: PlaylistPlay, val to: PlaylistPlay) : Replaced
        @Serializable @SerialName("resumeContext") data class ResumeContext(val from: Boolean, val to: Boolean) : Replaced
    }

    companion object {
        private val settledJson = Json { classDiscriminator = "setting" }

        /**
         * Goes by the shared rules in the Rust library.
         *
         * [own] holds only what a person changed on this Device before the choices were shared, never
         * a default nobody touched. [Settled.now] is what to go by, at any time. The rest is for
         * carrying [own] over; go by it only with a State that came from the server (or a Standalone
         * Device's own) and has no carry waiting to be sent. Record [Settled.carry] with ifUnset, and
         * keep [own] until a later call, after that was sent, has no carry. Then forget [own], and
         * say what was [Settled.replaced].
         */
        fun settle(shared: PlayChoices?, own: PlayChoices): Settled = settledJson.decodeFromString(coreSettlePlayChoicesJson(
            shared?.let { ProtocolJson.encodeToString(it) }, ProtocolJson.encodeToString(own)))

        /** Set the choices given. With [ifUnset], only those that nobody has chosen yet. */
        fun update(current: PlayChoices?, choices: PlayChoices, ifUnset: Boolean): PlayChoices? {
            val was = current ?: PlayChoices()
            val next = if (ifUnset) was or choices else choices or was
            return if (next == PlayChoices()) current else next
        }
    }
}
