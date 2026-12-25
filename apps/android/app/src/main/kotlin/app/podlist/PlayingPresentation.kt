package app.podlist

import android.text.format.DateUtils
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.podlist.data.playbackMetadata
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import uniffi.podlist_core_ffi.CorePlayingBar
import uniffi.podlist_core_ffi.CorePlayingChoice
import uniffi.podlist_core_ffi.CorePlayingItem
import uniffi.podlist_core_ffi.CorePlayingQuestion
import uniffi.podlist_core_ffi.CorePlayingView

/** The other Device has the player's place. While the buttons here work it, the usual player shows it. */
internal val CorePlayingView.takesPlayer: Boolean get() = when (val bar = bar) {
    is CorePlayingBar.PlayingOn -> !bar.controlling
    is CorePlayingBar.Lost -> true
    else -> false
}

/** "Playing on Mac", or when it was last heard from. */
@Composable
private fun otherStatus(bar: CorePlayingBar): String = when (bar) {
    is CorePlayingBar.PlayingOn -> stringResource(R.string.playing_on, bar.device.name)
    is CorePlayingBar.Lost -> stringResource(R.string.playing_lost, bar.device.name)
    else -> ""
}

/** "2 minutes ago", kept up to date. */
@Composable
private fun timeAgo(at: Long): String {
    val now by produceState(System.currentTimeMillis(), at) {
        while (true) { value = System.currentTimeMillis(); delay(15_000) }
    }
    return if (now - at < DateUtils.MINUTE_IN_MILLIS) stringResource(R.string.just_now)
        else DateUtils.getRelativeTimeSpanString(at, now, DateUtils.MINUTE_IN_MILLIS).toString()
}

/** The mini player while another Device plays: what plays there, and the two things to do about it. */
@Composable
internal fun OtherMiniPlayer(there: PlaybackUi, view: CorePlayingView, session: Session, model: AppModel, expand: () -> Unit) {
    val lost = view.bar as? CorePlayingBar.Lost
    val status = otherStatus(view.bar)
    val title = there.metadata.title ?: stringResource(R.string.metadata_pending)
    val detail = lost?.let { stringResource(R.string.playing_last_heard, timeAgo(it.device.heardAt)) }
    val spoken = stringResource(R.string.playing_open, listOfNotNull(status, title, detail).joinToString(". "))
    Column(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.surfaceContainerHigh)
        .semantics(mergeDescendants = false) { isTraversalGroup = true }) {
        BoxWithConstraints(Modifier.align(Alignment.CenterHorizontally).widthIn(max = 840.dp).fillMaxWidth()) {
            // The two buttons need about 210 dp, and the names shouldn't get less than that.
            val oneRow = maxWidth >= 440.dp * LocalDensity.current.fontScale.coerceAtLeast(1f)
            val identity: @Composable (Modifier) -> Unit = { modifier ->
                Box(modifier) { ActionTooltip(spoken) {
                    Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).iconControlSemantics(spoken, action = expand)
                        .clickable(onClick = expand), verticalAlignment = Alignment.CenterVertically) {
                        ArtworkImage(session, there.artwork, 48.dp, placeholderTitle = there.metadata.podcast, subscriptionId = there.metadata.subscriptionId)
                        Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                            Text(status, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis,
                                color = if (lost == null) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface)
                            Text(title, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            detail?.let { Text(it, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis,
                                color = MaterialTheme.colorScheme.onSurfaceVariant) }
                        }
                    }
                } }
            }
            if (oneRow) Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                identity(Modifier.weight(1f))
                OtherActions(view, model)
            } else Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 4.dp)) {
                identity(Modifier.fillMaxWidth())
                OtherActions(view, model, Modifier.align(Alignment.End))
            }
        }
        val progress by model.elsewhereProgress.collectAsStateWithLifecycle()
        PlaybackProgressLine(if (progress.episodeId == there.metadata.episodeId) progress.position else there.position,
            there.duration?.takeIf { it > 0 } ?: Double.MAX_VALUE, Modifier.fillMaxWidth().height(2.dp))
    }
}

/** Move here and Control, or what replaces them. */
@Composable
private fun OtherActions(view: CorePlayingView, model: AppModel, modifier: Modifier = Modifier) {
    val button = Modifier.heightIn(min = 48.dp)
    if (view.moving) return Moving(model, modifier)
    // Large text wraps the second button below the first.
    FlowRow(modifier, horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End), itemVerticalAlignment = Alignment.CenterVertically) {
        when (val bar = view.bar) {
            is CorePlayingBar.Lost -> PodListFilledTonalButton(onClick = { model.playing.choose(CorePlayingChoice.CONTINUE_HERE) }, modifier = button) {
                Text(stringResource(R.string.playing_continue_here))
            }
            is CorePlayingBar.PlayingOn -> {
                PodListTextButton(onClick = { model.playing.choose(CorePlayingChoice.CONTROL) }, modifier = button, enabled = bar.canControl) {
                    Text(stringResource(R.string.playing_control))
                }
                PodListFilledTonalButton(onClick = { model.playing.choose(CorePlayingChoice.MOVE_HERE) }, modifier = button) {
                    Text(stringResource(R.string.playing_move_here))
                }
            }
            else -> Unit
        }
    }
}

@Composable
private fun Moving(model: AppModel, modifier: Modifier = Modifier) {
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        CircularProgressIndicator(Modifier.size(20.dp).clearAndSetSemantics {}, strokeWidth = 2.dp)
        Text(stringResource(R.string.playing_moving), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodyMedium)
        PodListTextButton(onClick = { model.playing.choose(CorePlayingChoice.CANCEL) }, modifier = Modifier.heightIn(min = 48.dp)) {
            Text(stringResource(R.string.cancel))
        }
    }
}

/** One line above the player for what isn't about the player itself. Empty most of the time. */
@Composable
internal fun PlayingNotice(view: CorePlayingView, model: AppModel) {
    val bar = view.bar
    val offer = view.offer
    when {
        !view.available || view.takesPlayer -> Unit
        view.moving -> Notice { Moving(model, Modifier.fillMaxWidth()) }
        bar is CorePlayingBar.PlayingOn -> Notice {
            NoticeText(stringResource(R.string.playing_controlling, bar.device.name), Modifier.weight(1f), strong = true)
            PodListTextButton(onClick = { model.playing.choose(CorePlayingChoice.MOVE_HERE) }, modifier = Modifier.heightIn(min = 48.dp)) {
                Text(stringResource(R.string.playing_move_here))
            }
            ActionIcon(R.drawable.ic_close, stringResource(R.string.playing_stop_controlling)) { model.playing.choose(CorePlayingChoice.RELEASE_CONTROL) }
        }
        offer != null -> Notice {
            NoticeText(stringResource(R.string.playing_jump_to, duration(offer.position), offer.name), Modifier.weight(1f))
            PodListTextButton(onClick = { model.playing.choose(CorePlayingChoice.JUMP) }, modifier = Modifier.heightIn(min = 48.dp)) {
                Text(stringResource(R.string.playing_jump))
            }
            ActionIcon(R.drawable.ic_close, stringResource(R.string.playing_dismiss_jump)) { model.playing.choose(CorePlayingChoice.DISMISS_JUMP) }
        }
        bar is CorePlayingBar.RecentlyPlayed -> Notice(quiet = true) {
            NoticeText(stringResource(R.string.playing_recently, bar.name, timeAgo(bar.at)), Modifier.weight(1f))
        }
    }
}

@Composable
private fun Notice(quiet: Boolean = false, content: @Composable RowScope.() -> Unit) {
    val colors = MaterialTheme.colorScheme
    Surface(Modifier.fillMaxWidth(), color = if (quiet) colors.surfaceContainerHigh else colors.secondaryContainer,
        contentColor = if (quiet) colors.onSurfaceVariant else colors.onSecondaryContainer) {
        Box(contentAlignment = Alignment.Center) {
            Row(Modifier.widthIn(max = 840.dp).fillMaxWidth().heightIn(min = if (quiet) 32.dp else 48.dp).padding(start = 16.dp, end = 8.dp),
                verticalAlignment = Alignment.CenterVertically, content = content)
        }
    }
}

@Composable
private fun NoticeText(text: String, modifier: Modifier, strong: Boolean = false) =
    Text(text, modifier, maxLines = 2, overflow = TextOverflow.Ellipsis,
        style = if (strong) MaterialTheme.typography.labelLarge else MaterialTheme.typography.bodyMedium)

/** Now Playing while another Device plays. */
@Composable
internal fun OtherNowPlaying(there: PlaybackUi, view: CorePlayingView, session: Session, model: AppModel) {
    PlayerLayout(artwork = { size ->
        ArtworkImage(session, there.artwork, size, placeholderTitle = there.metadata.podcast, subscriptionId = there.metadata.subscriptionId)
    }) {
        val center = Modifier.fillMaxWidth().padding(horizontal = 24.dp)
        Column(center, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(there.metadata.title ?: stringResource(R.string.metadata_pending), style = MaterialTheme.typography.titleMedium,
                maxLines = 2, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center)
            there.metadata.podcast?.takeIf { it.isNotBlank() }?.let {
                Text(it, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center)
            }
        }
        val progress by model.elsewhereProgress.collectAsStateWithLifecycle()
        val position = if (progress.episodeId == there.metadata.episodeId) progress.position else there.position
        val length = there.duration?.takeIf { it.isFinite() && it > 0 }
        Column(center, verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (length != null) PlaybackProgressLine(position, length, Modifier.fillMaxWidth().height(6.dp))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text(duration(position), style = MaterialTheme.typography.bodySmall)
                if (length != null) Text(stringResource(R.string.remaining, duration((length - position).coerceAtLeast(0.0))), style = MaterialTheme.typography.bodySmall)
            }
        }
        val lost = view.bar as? CorePlayingBar.Lost
        Column(center, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(otherStatus(view.bar), style = MaterialTheme.typography.titleLarge, textAlign = TextAlign.Center,
                color = if (lost == null) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface)
            if (lost != null) Text(stringResource(R.string.playing_last_heard, timeAgo(lost.device.heardAt)),
                style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
            if (view.moving) Moving(model)
            else OtherChoices(lost == null, controllable = (view.bar as? CorePlayingBar.PlayingOn)?.canControl == true, model)
        }
    }
}

@Composable
private fun OtherChoices(playing: Boolean, controllable: Boolean, model: AppModel) {
    val wide = Modifier.widthIn(max = 400.dp).fillMaxWidth().heightIn(min = 56.dp)
    PodListButton(onClick = { model.playing.choose(if (playing) CorePlayingChoice.MOVE_HERE else CorePlayingChoice.CONTINUE_HERE) }, modifier = wide) {
        Text(stringResource(if (playing) R.string.playing_move_here else R.string.playing_continue_here))
    }
    if (playing) PodListOutlinedButton(onClick = { model.playing.choose(CorePlayingChoice.CONTROL) }, modifier = wide, enabled = controllable) {
        Text(stringResource(R.string.playing_control))
    }
}

/** Play was pressed here while another Device plays. Nothing has changed yet. */
@Composable
internal fun PlayingQuestionSheet(question: CorePlayingQuestion, view: CorePlayingView, session: Session, model: AppModel) {
    val here = episodeTitle(question.here, session)
    val there = episodeTitle(question.there, session)
    val controllable = (view.bar as? CorePlayingBar.PlayingOn)?.canControl != false
    fun choose(choice: CorePlayingChoice) = model.playing.choose(choice)
    FeedbackSheet(onDismissRequest = { choose(CorePlayingChoice.CANCEL) }) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(start = 24.dp, end = 24.dp, bottom = 24.dp),
            horizontalAlignment = Alignment.CenterHorizontally) {
            Text(stringResource(if (question.sameEpisode) R.string.playing_on else R.string.playing_there_now, question.name),
                Modifier.fillMaxWidth().semantics { heading() }, style = MaterialTheme.typography.titleLarge)
            Text(there, Modifier.fillMaxWidth().padding(top = 4.dp, bottom = 20.dp), style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (!question.sameEpisode) Text(stringResource(R.string.playing_where, here), Modifier.fillMaxWidth().padding(bottom = 12.dp),
                style = MaterialTheme.typography.bodyLarge, maxLines = 3, overflow = TextOverflow.Ellipsis)
            val wide = Modifier.widthIn(max = 480.dp).fillMaxWidth().heightIn(min = 56.dp)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                PodListButton(onClick = { choose(if (question.sameEpisode) CorePlayingChoice.MOVE_HERE else CorePlayingChoice.PLAY_HERE) }, modifier = wide) {
                    Text(stringResource(if (question.sameEpisode) R.string.playing_move_here else R.string.playing_play_here))
                }
                PodListFilledTonalButton(onClick = { choose(if (question.sameEpisode) CorePlayingChoice.CONTROL else CorePlayingChoice.PLAY_THERE) },
                    modifier = wide, enabled = controllable) {
                    Text(if (question.sameEpisode) stringResource(R.string.playing_control_name, question.name)
                        else stringResource(R.string.playing_play_there, question.name), textAlign = TextAlign.Center)
                }
                PodListTextButton(onClick = { choose(CorePlayingChoice.CANCEL) }, modifier = wide) { Text(stringResource(R.string.cancel)) }
            }
        }
    }
}

@Composable
private fun episodeTitle(item: CorePlayingItem, session: Session): String {
    val title by produceState<String?>(null, session, item.episodeId) {
        value = withContext(Dispatchers.IO) { session.db.playbackMetadata(item.episodeId).title }
    }
    return title?.let { stringResource(R.string.quoted, it) } ?: stringResource(R.string.metadata_pending)
}

/** The mini player's place, whatever is in it. */
@Composable
internal fun PlayerChrome(now: PlaybackUi?, there: PlaybackUi?, view: CorePlayingView, session: Session, model: AppModel,
                          expand: () -> Unit, openPlaylist: () -> Unit) {
    Column(Modifier.fillMaxWidth()) {
        PlayingNotice(view, model)
        if (there != null) OtherMiniPlayer(there, view, session, model, expand)
        else if (now != null) MiniPlayer(now, session, model, expand, openPlaylist)
    }
}
