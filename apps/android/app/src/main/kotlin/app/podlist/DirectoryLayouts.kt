package app.podlist

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.podlist.data.DirectoryLayout
import app.podlist.data.DirectoryOrder
import app.podlist.data.DirectoryPage
import app.podlist.data.DirectoryStyle
import app.podlist.domain.SettingKey
import java.text.Collator

internal val DirectoryPage.settingKey: SettingKey get() = when (this) {
    DirectoryPage.Views -> SettingKey.ViewsLayout
    DirectoryPage.Playlists -> SettingKey.PlaylistsLayout
}
internal val DirectoryPage.layoutLabel: Int get() = when (this) {
    DirectoryPage.Views -> R.string.views_layout
    DirectoryPage.Playlists -> R.string.playlists_layout
}
internal val DirectoryPage.changedLabel: Int get() = when (this) {
    DirectoryPage.Views -> R.string.views_layout_changed
    DirectoryPage.Playlists -> R.string.playlists_layout_changed
}

private val DirectoryStyle.label: Int get() = when (this) {
    DirectoryStyle.Comfortable -> R.string.layout_comfortable
    DirectoryStyle.Compact -> R.string.layout_compact
    DirectoryStyle.Cards -> R.string.layout_cards
}
private val DirectoryOrder.label: Int get() = when (this) {
    DirectoryOrder.Saved -> R.string.layout_order_saved
    DirectoryOrder.Name -> R.string.layout_order_name
    DirectoryOrder.ActiveFirst -> R.string.layout_order_active
}

@Composable
internal fun directoryLayoutSummary(layout: DirectoryLayout): String =
    stringResource(R.string.layout_summary, stringResource(layout.style.label), stringResource(layout.order.label))

/** One View or Playlist. [note] is the short part that compact rows keep. */
internal data class DirectoryItem(val key: String, val route: String, val title: String, val subtitle: String, val note: String = "")

/** Order only affects what this Device shows. The synced order of Views and Playlists is untouched. */
internal fun <T> directoryOrder(items: List<T>, order: DirectoryOrder, name: (T) -> String, active: (T) -> Boolean = { false }): List<T> = when (order) {
    DirectoryOrder.Saved -> items
    DirectoryOrder.Name -> Collator.getInstance().let { collator -> items.sortedWith { a, b -> collator.compare(name(a), name(b)) } }
    DirectoryOrder.ActiveFirst -> items.sortedByDescending(active)
}

/** Cards need about 140dp each for a readable name, more with larger text. */
internal fun directoryColumns(style: DirectoryStyle, width: Dp, fontScale: Float): Int =
    if (style != DirectoryStyle.Cards) 1
    else ((width - 32.dp + 8.dp) / (140.dp * fontScale.coerceAtLeast(1f) + 8.dp)).toInt().coerceIn(1, 4)

/** A row of cards is one list item, named after its first card. */
internal fun <T> directoryRows(items: List<T>, columns: Int): List<List<T>> = items.chunked(columns)

@Composable
internal fun directoryItems(page: DirectoryPage, data: ScreenData, order: DirectoryOrder, selectedRoute: String?): List<DirectoryItem> = when (page) {
    DirectoryPage.Views -> directoryOrder(data.state.views, order, { it.name }).map { view -> key(view.id) {
        DirectoryItem("view:${view.id}", "view:${view.id}", view.name, app.podlist.domain.ViewSummary.distinctSummary(view.name, viewDescription(view, data)))
    } }
    DirectoryPage.Playlists -> directoryOrder(data.state.playlists, order, { it.name }, { it.id == data.state.activePlaylistId }).map { playlist -> key(playlist.id) {
        val route = "playlist:${playlist.id}"
        val short = listOfNotNull(if (playlist.id == data.state.activePlaylistId) stringResource(R.string.active) else null,
            pluralStringResource(R.plurals.entry_count, playlist.entries.size, playlist.entries.size))
        val mode = if (selectedRoute == route) null else stringResource(if (playlist.clearOnPlayed) R.string.clear_on_played else R.string.keeps_entries)
        DirectoryItem(route, route, playlist.name, (short + listOfNotNull(mode)).joinToString(" · "), short.joinToString(" · "))
    } }
}

internal fun LazyListScope.directoryRows(rows: List<List<DirectoryItem>>, style: DirectoryStyle, columns: Int, selectedRoute: String?, open: (String) -> Unit) {
    items(rows, key = { it.first().key }, contentType = { style }) { row -> DirectoryRow(row, style, columns, selectedRoute, open) }
}

@Composable
internal fun DirectoryRow(row: List<DirectoryItem>, style: DirectoryStyle, columns: Int, selectedRoute: String?, open: ((String) -> Unit)?) {
    when (style) {
        DirectoryStyle.Comfortable -> row.forEach { item -> NameRow(item.title, item.subtitle, selected = item.route == selectedRoute, onClick = open?.let { { it(item.route) } }) }
        DirectoryStyle.Compact -> row.forEach { item -> CompactNameRow(item, item.route == selectedRoute, open?.let { { it(item.route) } }) }
        DirectoryStyle.Cards -> Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp).height(IntrinsicSize.Min),
            horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            row.forEach { item -> DirectoryCard(item, item.route == selectedRoute, Modifier.weight(1f).fillMaxHeight(), open?.let { { it(item.route) } }) }
            // Keeps the last card as wide as those above it.
            repeat(columns - row.size) { Spacer(Modifier.weight(1f)) }
        }
    }
}

@Composable
private fun CompactNameRow(item: DirectoryItem, selected: Boolean, open: (() -> Unit)?) {
    Surface(color = if (selected) MaterialTheme.colorScheme.secondaryContainer else Color.Transparent,
        contentColor = if (selected) MaterialTheme.colorScheme.onSecondaryContainer else MaterialTheme.colorScheme.onSurface,
        modifier = Modifier.keyboardOutline().selectionMark(selected).clickable(enabled = open != null) { open?.invoke() }.semantics { this.selected = selected }) {
        FlowRow(Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(horizontal = 16.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceBetween, itemVerticalAlignment = Alignment.CenterVertically) {
            Text(item.title, Modifier.padding(end = 12.dp), style = MaterialTheme.typography.bodyLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (item.note.isNotEmpty()) Text(item.note, style = MaterialTheme.typography.bodyMedium,
                color = if (selected) MaterialTheme.colorScheme.onSecondaryContainer else MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
    ContentDivider()
}

@Composable
private fun DirectoryCard(item: DirectoryItem, selected: Boolean, modifier: Modifier, open: (() -> Unit)?) {
    val shape = MaterialTheme.shapes.medium
    val colors = MaterialTheme.colorScheme
    // The outline, not a tint, separates cards, so they also read on true black.
    Surface(shape = shape, color = if (selected) colors.secondaryContainer else Color.Transparent,
        contentColor = if (selected) colors.onSecondaryContainer else colors.onSurface,
        border = BorderStroke(if (selected) 2.dp else 1.dp, if (selected) colors.primary else colors.outlineVariant),
        modifier = modifier.keyboardOutline().clip(shape).clickable(enabled = open != null) { open?.invoke() }.semantics { this.selected = selected }) {
        Column(Modifier.heightIn(min = 72.dp).padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(item.title, style = MaterialTheme.typography.titleMedium, maxLines = 3, overflow = TextOverflow.Ellipsis)
            if (item.subtitle.isNotBlank()) Text(item.subtitle, style = MaterialTheme.typography.bodyMedium, maxLines = 3, overflow = TextOverflow.Ellipsis,
                color = if (selected) colors.onSecondaryContainer else colors.onSurfaceVariant)
        }
    }
}

@Composable
internal fun DirectoryLayoutSheet(page: DirectoryPage, data: ScreenData, close: () -> Unit) {
    val model = LocalAppModel.current
    val layouts by model.directoryLayouts.collectAsStateWithLifecycle()
    val saved = layouts.getValue(page)
    var style by rememberSaveable(page) { mutableStateOf(saved.style) }
    var order by rememberSaveable(page) { mutableStateOf(saved.order) }
    EditorSheet(stringResource(page.layoutLabel), close, done = { model.setDirectoryLayout(page, DirectoryLayout(style, order)); close() }, doneLabel = R.string.save) {
        DirectoryLayoutEditor(page, DirectoryLayout(style, order), directoryItems(page, data, order, null)) { style = it.style; order = it.order }
    }
}

/** Nothing is applied here: the preview follows the draft and Save commits it. */
@Composable
internal fun DirectoryLayoutEditor(page: DirectoryPage, draft: DirectoryLayout, items: List<DirectoryItem>, change: (DirectoryLayout) -> Unit) {
    if (items.isNotEmpty()) {
        Heading(R.string.layout_preview)
        // The choices below say the same in words, and nothing in the preview can be opened.
        OutlinedCard(Modifier.fillMaxWidth().clearAndSetSemantics {}) {
            BoxWithConstraints {
                val columns = directoryColumns(draft.style, maxWidth, LocalDensity.current.fontScale)
                Column(Modifier.padding(vertical = 4.dp)) {
                    directoryRows(items.take(if (draft.style == DirectoryStyle.Cards) 4 else 3), columns).forEach { row -> DirectoryRow(row, draft.style, columns, null, null) }
                }
            }
        }
    }
    Heading(R.string.layout_style)
    ChoiceRows(DirectoryStyle.entries.map { it to stringResource(it.label) }, draft.style) { change(draft.copy(style = it)) }
    Heading(R.string.layout_order)
    ChoiceRows(page.orders.map { it to stringResource(it.label) }, draft.order) { change(draft.copy(order = it)) }
    ContentTextButton(onClick = { change(DirectoryLayout.Default) }, enabled = draft != DirectoryLayout.Default) { Text(stringResource(R.string.layout_reset)) }
}

@Composable
private fun Heading(text: Int) {
    Text(stringResource(text), Modifier.padding(top = 8.dp).semantics { heading() }, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
}
