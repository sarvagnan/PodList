package app.podlist

import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.res.stringResource
import app.podlist.domain.*
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text

internal fun SettingsRows.audioSettings(data: ScreenData, session: Session, id: String? = null) {
    val supported = session.source.server == null || data.serverSupportsAudio
    if (!supported) item {
        if (id != null) Section(stringResource(R.string.audio_effects))
        Hint(stringResource(R.string.audio_server_update))
    }
    fun effect(key: SettingKey) = item(key) { AudioSetting(data, id, key, supported) }
    if (PcmEffects.available) {
        effect(SettingKey.NormalizeVolume)
        effect(SettingKey.EnhanceSpeech)
    }
    effect(SettingKey.TrimSilence)
    if (PcmEffects.available) effect(SettingKey.MonoAudio)
}

@Composable
private fun AudioSetting(data: ScreenData, id: String?, key: SettingKey, supported: Boolean) {
    val model = LocalAppModel.current
    val audio = data.state.audioSettings ?: AudioSettings.Empty
    val current = audio.choices(id)
    var sheet by rememberSaveable(id) { mutableStateOf<Int?>(null) }
    val onOff = listOf(false to stringResource(R.string.m4_off), true to stringResource(R.string.m4_on))
    fun save(update: (AudioChoices) -> AudioChoices) {
        model.editAudio(id, update)
        sheet = null
    }
    @Composable fun <T : Any> field(title: Int, help: Int, options: List<Pair<T, String>>,
                                    chosen: T?, default: T, set: (T?) -> Unit) {
        val name = stringResource(title)
        val inherited = stringResource(R.string.m4_default_value, options.first { it.first == default }.second)
        val label = options.first { it.first == (chosen ?: default) }.second
        val local = id != null
        AudioEffectRow(name, if (local && chosen == null) inherited else label, local && chosen != null,
            stringResource(help), supported) { sheet = title }
        if (sheet == title) EditorSheet(name, { sheet = null }, immediateChoice = true) {
            Text(stringResource(help), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            if (key == SettingKey.TrimSilence) {
                Text(stringResource(R.string.trim_example), style = MaterialTheme.typography.bodyMedium)
            }
            val values: List<Pair<T?, String>> = if (local) listOf(null to inherited) + options else options
            ChoiceRows(values, if (local) chosen else chosen ?: default, enabled = supported, choose = set)
        }
    }
    @Composable fun binary(title: Int, help: Int, chosen: Boolean?, default: Boolean?, set: (Boolean?) -> Unit) {
        // Podcast overrides need a third choice to inherit the global setting.
        if (id == null && supported) {
            SwitchRow(stringResource(title), chosen ?: false, stringResource(help)) { set(it) }
        } else {
            field(title, help, onOff, chosen, default ?: false, set)
        }
    }
    val defaults = if (id == null) AudioChoices() else audio.defaults
    when (key) {
        SettingKey.TrimSilence -> field(R.string.trim_silence, R.string.trim_help, listOf(
            TrimSilence.Off to stringResource(R.string.m4_off), TrimSilence.Gentle to stringResource(R.string.trim_gentle),
            TrimSilence.Balanced to stringResource(R.string.trim_balanced), TrimSilence.Aggressive to stringResource(R.string.trim_aggressive)
        ), current.trimSilence, defaults.trimSilence ?: TrimSilence.Off) { value -> save { it.copy(trimSilence = value) } }
        SettingKey.NormalizeVolume -> binary(R.string.normalize_volume, R.string.normalize_help, current.normalizeVolume,
            defaults.normalizeVolume) { value -> save { it.copy(normalizeVolume = value) } }
        SettingKey.EnhanceSpeech -> field(R.string.enhance_speech, R.string.speech_help, listOf(
            EnhanceSpeech.Off to stringResource(R.string.m4_off), EnhanceSpeech.Light to stringResource(R.string.speech_light),
            EnhanceSpeech.Strong to stringResource(R.string.speech_strong)
        ), current.enhanceSpeech, defaults.enhanceSpeech ?: EnhanceSpeech.Off) { value -> save { it.copy(enhanceSpeech = value) } }
        SettingKey.MonoAudio -> binary(R.string.mono_audio, R.string.mono_help, current.monoAudio,
            defaults.monoAudio) { value -> save { it.copy(monoAudio = value) } }
        else -> error("Not an audio effect: $key")
    }
}

@Composable
internal fun AudioEffectRow(name: String, value: String, changed: Boolean, help: String,
                            supported: Boolean, open: () -> Unit) {
    // Explain the requirement once visually, and on each disabled row for
    // listeners who reach it directly without hearing the section header.
    ValueRow(name, value, changed, help, enabled = supported,
        disabledReason = if (supported) null else stringResource(R.string.audio_server_update), onClick = open)
}
