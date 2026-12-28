package app.podlist

import android.app.Application
import android.content.Context
import app.podlist.domain.*
import app.podlist.data.EpisodeSwipeDirection

internal data class SettingReveal(val key: SettingKey, val route: String = "settings", val token: Long = System.nanoTime())

internal fun Change.showEditConfirmation(previous: Change?): Boolean = when (this) {
    is Change.SetPlaybackSettings -> previous is Change.SetPlaybackSettings &&
        settings.volumeBoost != previous.settings.volumeBoost
    is Change.SetSubscriptionOverrides, is Change.SetTrashDays, is Change.SetFeedRefreshInterval,
    is Change.SetDownloadRule, is Change.SetClearOnPlayed -> false
    else -> true
}

private fun Context.onOff(value: Boolean) = getString(if (value) R.string.m4_on else R.string.m4_off)
private fun Context.seconds(value: Double) = if (value == 0.0) getString(R.string.m4_off) else resources.getQuantityString(R.plurals.m4_seconds, value.toInt(), value.toLong())
private fun Context.speed(value: Double) = getString(R.string.speed_value, java.text.NumberFormat.getNumberInstance(resources.configuration.locales[0]).apply {
        minimumFractionDigits = 1; maximumFractionDigits = 2; isGroupingUsed = false
    }.format(value))

internal fun SettingKey.title(): Int = when (this) {
    SettingKey.Speed -> R.string.speed
    SettingKey.SkipIntro -> R.string.m4_skip_intro
    SettingKey.SkipOutro -> R.string.m4_skip_outro
    SettingKey.VolumeBoost -> R.string.volume_boost
    SettingKey.TrashRetention -> R.string.m4_keep_deleted
    SettingKey.FeedRefresh -> R.string.check_feeds
    SettingKey.Appearance -> R.string.settings_theme
    SettingKey.SwipeRight -> R.string.episode_swipe_right
    SettingKey.SwipeLeft -> R.string.episode_swipe_left
    SettingKey.ResumeContext -> R.string.context_resume
    SettingKey.PlayPlacement -> R.string.play_placement
    SettingKey.PlaylistPlay -> R.string.playlist_play
    SettingKey.TrueBlack -> R.string.true_black
    SettingKey.ViewsLayout -> R.string.views_layout
    SettingKey.PlaylistsLayout -> R.string.playlists_layout
    SettingKey.ClearOnPlayed -> R.string.clear_on_played
    SettingKey.DownloadRule -> R.string.m4_download_rule
    SettingKey.KeepAtMost -> R.string.download_limit
    SettingKey.PlayedThreshold -> R.string.m4_played_threshold
    SettingKey.TrimSilence -> R.string.trim_silence
    SettingKey.NormalizeVolume -> R.string.normalize_volume
    SettingKey.EnhanceSpeech -> R.string.enhance_speech
    SettingKey.MonoAudio -> R.string.mono_audio
}

/** Compare with the recorded inverse, not a possibly stale UI snapshot. A group
 * edit must not imply that Undo will change just one of its settings. */
internal fun Context.playbackEditMessage(change: Change, previous: Change?, podcast: String? = null,
                                         onSingleChange: (SettingKey) -> Unit = {}): AppMessage? {
    data class Update(val key: SettingKey, val before: String, val after: String)
    val updates = mutableListOf<Update>()
    fun <T> changed(label: SettingKey, old: T, new: T, display: (T) -> String) {
        if (old != new) updates += Update(label, display(old), display(new))
    }
    when {
        change is Change.SetPlaybackSettings && previous is Change.SetPlaybackSettings -> {
            val old = previous.settings
            val new = change.settings
            changed(SettingKey.Speed, old.speed, new.speed) { speed(it) }
            changed(SettingKey.SkipIntro, old.skipIntro, new.skipIntro) { seconds(it) }
            changed(SettingKey.SkipOutro, old.skipOutro, new.skipOutro) { seconds(it) }
            changed(SettingKey.VolumeBoost, old.volumeBoost, new.volumeBoost) { onOff(it) }
        }
        change is Change.SetAudioSettings && previous is Change.SetAudioSettings &&
                change.subscriptionId == previous.subscriptionId -> {
            val old = previous.settings
            val new = change.settings
            val unset = if (change.subscriptionId == null) R.string.m4_off else R.string.audio_inherit
            changed(SettingKey.TrimSilence, old.trimSilence, new.trimSilence) {
                getString(when (it) {
                    TrimSilence.Off -> R.string.m4_off
                    TrimSilence.Gentle -> R.string.trim_gentle
                    TrimSilence.Balanced -> R.string.trim_balanced
                    TrimSilence.Aggressive -> R.string.trim_aggressive
                    null -> unset
                })
            }
            changed(SettingKey.NormalizeVolume, old.normalizeVolume, new.normalizeVolume) {
                it?.let { value -> onOff(value) } ?: getString(unset)
            }
            changed(SettingKey.EnhanceSpeech, old.enhanceSpeech, new.enhanceSpeech) {
                getString(when (it) {
                    EnhanceSpeech.Off -> R.string.m4_off
                    EnhanceSpeech.Light -> R.string.speech_light
                    EnhanceSpeech.Strong -> R.string.speech_strong
                    null -> unset
                })
            }
            changed(SettingKey.MonoAudio, old.monoAudio, new.monoAudio) {
                it?.let { value -> onOff(value) } ?: getString(unset)
            }
        }
        else -> return null
    }
    val (key, before, value) = updates.singleOrNull() ?: return null
    onSingleChange(key)
    val label = if (change is Change.SetAudioSettings && change.subscriptionId != null)
        getString(R.string.setting_for, getString(key.title()), podcast ?: getString(R.string.subscription)) else getString(key.title())
    return AppMessage(R.string.setting_changed_to, formatArgs = listOf(label, value), previousSettingValue = before)
}

internal fun AppModel.restoredSettingsMessage(before: State, after: State, changes: List<Change>, inverse: List<Change>, scopeNames: Map<String, String>): AppMessage? {
    val context = getApplication<Application>()
    val audio = changes.singleOrNull() as? Change.SetAudioSettings
    if (audio != null) {
        val route = audio.subscriptionId?.let { "subscription-settings:$it" } ?: "settings"
        return context.playbackEditMessage(audio, inverse.singleOrNull(), audio.subscriptionId?.let(scopeNames::get)) {
            settingReveal.value = SettingReveal(it, route)
        }?.copy(resource = R.string.setting_back_to)
    }
    val messages = mutableListOf<String>()
    fun label(key: SettingKey) = context.getString(key.title())
    var firstReveal: SettingReveal? = null
    fun restored(key: SettingKey, value: String, route: String = "settings", scope: String? = null) {
        if (firstReveal == null) firstReveal = SettingReveal(key, route)
        val name = scope?.let { context.getString(R.string.setting_for, label(key), it) } ?: label(key)
        messages += context.getString(R.string.setting_back_to, name, value)
    }
    SettingsFeedback.restored(before, after, changes).forEach { key ->
        restored(key, when (key) {
            SettingKey.Speed -> context.speed(after.playbackSettings.speed)
            SettingKey.SkipIntro -> context.seconds(after.playbackSettings.skipIntro)
            SettingKey.SkipOutro -> context.seconds(after.playbackSettings.skipOutro)
            SettingKey.VolumeBoost -> context.onOff(after.playbackSettings.volumeBoost)
            SettingKey.TrashRetention -> (after.trashDays ?: 30).let { context.resources.getQuantityString(R.plurals.m4_days, it.toInt(), it) }
            SettingKey.FeedRefresh -> context.getString(feedCheckLabel(FeedPolling.minutesOf(after)))
            else -> error("Not a global State setting")
        })
    }
    changes.forEach { change -> when (change) {
        is Change.SetClearOnPlayed -> after.playlists.find { it.id == change.playlistId }?.let { playlist ->
            restored(SettingKey.ClearOnPlayed, context.onOff(playlist.clearOnPlayed), "playlist-settings:${playlist.id}", playlist.name)
        }
        is Change.SetDownloadRule -> {
            val rule = change.rule
            val old = before.downloadRules.find { it.subscriptionId == rule.subscriptionId && it.deviceId == rule.deviceId }
            val route = "subscription-settings:${rule.subscriptionId}"
            val name = scopeNames[rule.subscriptionId] ?: context.getString(R.string.subscription)
            if ((old?.mode ?: DownloadMode.Never) != rule.mode) restored(SettingKey.DownloadRule, context.getString(when (rule.mode) {
                DownloadMode.Never -> R.string.stream; DownloadMode.OnEntry -> R.string.on_entry; DownloadMode.AllNew -> R.string.all_new
            }), route, name)
            if (old?.keepAtMost != rule.keepAtMost) restored(SettingKey.KeepAtMost, rule.keepAtMost?.let {
                context.resources.getQuantityString(R.plurals.episode_count, it.toInt(), it)
            } ?: context.getString(R.string.m4_unlimited), route, name)
        }
        is Change.SetSubscriptionOverrides -> {
            val old = inverse.filterIsInstance<Change.SetSubscriptionOverrides>().firstOrNull { it.subscriptionId == change.subscriptionId } ?: return@forEach
            val overrides = change.playbackSettings
            val global = after.playbackSettings
            val route = "subscription-settings:${change.subscriptionId}"
            val name = scopeNames[change.subscriptionId] ?: context.getString(R.string.subscription)
            fun inherited(raw: Any?, value: String) = if (raw == null) context.getString(R.string.m4_default_value, value) else value
            SettingsFeedback.overrides(old, change).forEach { key -> restored(key, when (key) {
                SettingKey.Speed -> inherited(overrides.speed, context.speed(overrides.speed ?: global.speed))
                SettingKey.SkipIntro -> inherited(overrides.skipIntro, context.seconds(overrides.skipIntro ?: global.skipIntro))
                SettingKey.SkipOutro -> inherited(overrides.skipOutro, context.seconds(overrides.skipOutro ?: global.skipOutro))
                SettingKey.VolumeBoost -> inherited(overrides.volumeBoost, context.onOff(overrides.volumeBoost ?: global.volumeBoost))
                SettingKey.PlayedThreshold -> inherited(change.playedThreshold, (change.playedThreshold ?: 30.0).toLong().let { context.resources.getQuantityString(R.plurals.m4_seconds, it.toInt(), it) })
                else -> error("Not a Subscription override")
            }, route, name) }
        }
        else -> Unit
    } }
    if (messages.isEmpty()) return null
    settingReveal.value = firstReveal
    return AppMessage(R.string.settings_restored, formatArgs = listOf(messages.joinToString(" · ")))
}

internal val EpisodeSwipeDirection.settingKey: SettingKey
    get() = when (this) {
        EpisodeSwipeDirection.Right -> SettingKey.SwipeRight
        EpisodeSwipeDirection.Left -> SettingKey.SwipeLeft
    }

/** Device-only preferences use the session's edit stack without emitting a sync change.
 * Capture only the edited value so reversing one direction cannot overwrite the other. */
internal suspend fun <T> Context.changeDeviceSetting(
    key: SettingKey, before: T, after: T, label: (T) -> Int,
    reveal: (SettingReveal) -> Unit, save: suspend (T) -> Unit
): Pair<AppMessage, ReversibleEdit>? {
    if (before == after) return null
    // "Changed Play puts an Episode to…" doesn't read, so these settings say what they do now.
    fun message(resource: Int, value: T) = when (value) {
        is PlayPlacement -> AppMessage(playPlacementMessage(value))
        is PlaylistPlay -> AppMessage(playlistPlayMessage(value))
        else -> AppMessage(resource, formatArgs = listOf(getString(key.title()), getString(label(value))))
    }
    fun restore(value: T, inverse: T): ReversibleEdit = ReversibleEdit {
        save(value)
        reveal(SettingReveal(key))
        restore(inverse, value).also { it.feedback = message(R.string.setting_back_to, value) }
    }
    save(after)
    return message(R.string.setting_changed_to, after).copy(previousSettingValue = getString(label(before))) to restore(before, after)
}
