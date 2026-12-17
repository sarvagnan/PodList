package app.podlist.domain

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable enum class TrimSilence {
    @SerialName("off") Off, @SerialName("gentle") Gentle,
    @SerialName("balanced") Balanced, @SerialName("aggressive") Aggressive
}
@Serializable enum class EnhanceSpeech {
    @SerialName("off") Off, @SerialName("light") Light, @SerialName("strong") Strong
}

/** Null inherits the Library default. Off and false are explicit overrides. */
@Serializable data class AudioChoices(
    val trimSilence: TrimSilence? = null,
    val normalizeVolume: Boolean? = null,
    val enhanceSpeech: EnhanceSpeech? = null,
    val monoAudio: Boolean? = null
)

data class ResolvedAudio(
    val trimSilence: TrimSilence, val normalizeVolume: Boolean, val enhanceSpeech: EnhanceSpeech,
    val monoAudio: Boolean, val volumeBoost: Boolean
)

@Serializable data class AudioSettings(
    val defaults: AudioChoices,
    val subscriptions: Map<String, AudioChoices>
) {
    fun choices(id: String?) = if (id == null) defaults else subscriptions[id] ?: AudioChoices()

    fun updated(id: String?, settings: AudioChoices): AudioSettings = when {
        id == null -> copy(defaults = settings)
        settings == AudioChoices() -> copy(subscriptions = subscriptions - id)
        else -> copy(subscriptions = subscriptions + (id to settings))
    }

    fun resolve(id: String, legacyBoost: Boolean): ResolvedAudio {
        val local = subscriptions[id]
        val normalize = local?.normalizeVolume ?: defaults.normalizeVolume ?: false
        return ResolvedAudio(
            local?.trimSilence ?: defaults.trimSilence ?: TrimSilence.Off,
            normalize,
            local?.enhanceSpeech ?: defaults.enhanceSpeech ?: EnhanceSpeech.Off,
            local?.monoAudio ?: defaults.monoAudio ?: false,
            legacyBoost && !normalize
        )
    }

    companion object { val Empty = AudioSettings(AudioChoices(), emptyMap()) }
}
