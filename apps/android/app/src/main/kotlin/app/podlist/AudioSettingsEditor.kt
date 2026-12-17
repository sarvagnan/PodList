package app.podlist

import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.res.stringResource
import app.podlist.domain.*
import app.podlist.domain.State
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

@Composable
internal fun AudioSettingsEditor(state: State, session: Session, id: String? = null) {
    val model = LocalAppModel.current
    val audio = state.audioSettings ?: AudioSettings.Empty
    val current = audio.choices(id)
    var sheet by rememberSaveable(id) { mutableStateOf<Int?>(null) }
    val standalone = session.source.server == null
    val supported by produceState<Boolean?>(if (standalone) true else null, session, state.audioSettings, sheet) {
        if (!standalone) value = withContext(Dispatchers.IO) {
            (session.db.getMeta("serverProtocolVersion")?.toIntOrNull() ?: 0) >= 12
        }
    }
    val onOff = listOf(false to stringResource(R.string.m4_off), true to stringResource(R.string.m4_on))
    fun save(next: AudioChoices) {
        if (next != current) model.edit(Change.SetAudioSettings(id, next))
        sheet = null
    }
    @Composable fun <T : Any> field(title: Int, help: Int, options: List<Pair<T, String>>,
                                    chosen: T?, default: T, set: (T?) -> Unit) {
        val name = stringResource(title)
        val inherited = stringResource(R.string.m4_default_value, options.first { it.first == default }.second)
        val label = options.first { it.first == (chosen ?: default) }.second
        val local = id != null
        ValueRow(name, if (local && chosen == null) inherited else label, local && chosen != null,
            stringResource(help), enabled = supported == true) { sheet = title }
        if (sheet == title) EditorSheet(name, { sheet = null }) {
            Hint(stringResource(help))
            val values: List<Pair<T?, String>> = if (local) listOf(null to inherited) + options else options
            ChoiceRows(values, if (local) chosen else chosen ?: default, enabled = supported == true, choose = set)
        }
    }
    if (supported == false) Hint(stringResource(R.string.audio_server_update))
    val defaults = if (id == null) AudioChoices() else audio.defaults
    field(R.string.trim_silence, R.string.trim_help, listOf(
        TrimSilence.Off to stringResource(R.string.m4_off), TrimSilence.Gentle to stringResource(R.string.trim_gentle),
        TrimSilence.Balanced to stringResource(R.string.trim_balanced), TrimSilence.Aggressive to stringResource(R.string.trim_aggressive)
    ), current.trimSilence, defaults.trimSilence ?: TrimSilence.Off) { save(current.copy(trimSilence = it)) }
    if (PcmEffects.available) {
        field(R.string.normalize_volume, R.string.normalize_help, onOff, current.normalizeVolume,
            defaults.normalizeVolume ?: false) { save(current.copy(normalizeVolume = it)) }
        field(R.string.enhance_speech, R.string.speech_help, listOf(
            EnhanceSpeech.Off to stringResource(R.string.m4_off), EnhanceSpeech.Light to stringResource(R.string.speech_light),
            EnhanceSpeech.Strong to stringResource(R.string.speech_strong)
        ), current.enhanceSpeech, defaults.enhanceSpeech ?: EnhanceSpeech.Off) { save(current.copy(enhanceSpeech = it)) }
        field(R.string.mono_audio, R.string.mono_help, onOff, current.monoAudio,
            defaults.monoAudio ?: false) { save(current.copy(monoAudio = it)) }
    }
}
