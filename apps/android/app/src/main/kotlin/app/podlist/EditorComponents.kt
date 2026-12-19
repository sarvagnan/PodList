@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
package app.podlist

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.composed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.clickable
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.ui.semantics.*
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.ui.text.input.ImeAction
import app.podlist.domain.NumberInput
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import android.view.accessibility.AccessibilityManager
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

@Composable
internal fun ValueRow(label: String, value: String, changed: Boolean = false, help: String? = null, enabled: Boolean = true, compact: Boolean = false, disabledReason: String? = null, onClick: () -> Unit) {
    val valueColor = MaterialTheme.colorScheme.onSurfaceVariant
    val shownValue = if (changed) stringResource(R.string.changed_value, value) else value
    // At the keyboard edge even the padding can remain actionable while
    // both text descendants are clipped. Name the whole condition once.
    val condition = if (compact && help == null) Modifier.clearAndSetSemantics {
        text = AnnotatedString(label)
        stateDescription = shownValue
    } else Modifier
    Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).clickable(enabled = enabled, onClick = onClick)
        .then(condition)
        .then(if (disabledReason != null && !enabled) Modifier.semantics { stateDescription = disabledReason } else Modifier)
        .padding(horizontal = 16.dp, vertical = if (compact) 12.dp else 16.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(if (compact) 4.dp else 8.dp)) {
            Text(label, style = MaterialTheme.typography.bodyLarge,
                color = if (enabled) LocalContentColor.current else valueColor)
            Text(shownValue, style = MaterialTheme.typography.bodyMedium, color = valueColor)
            help?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = valueColor) }
        }
    }
    ContentDivider()
}

internal val DraftActionsWidth = 288.dp

@Composable
internal fun BoxWithConstraintsScope.useInlineDraftActions(): Boolean =
    maxHeight < 160.dp && maxWidth >= 520.dp && LocalDensity.current.fontScale <= 1.1f

// Keep the filled primary action trailing and allow secondary actions to wrap.
@Composable
internal fun CommitActions(modifier: Modifier = Modifier, gap: androidx.compose.ui.unit.Dp = 12.dp, content: @Composable FlowRowScope.() -> Unit) {
    val local = LocalSheetSnackbar.current
    Column(modifier.fillMaxWidth()) {
        // Reserve real space above the actions. An overlay padded only by the action height
        // still covers the final option/field, especially when text is enlarged.
        if (local?.snackbar?.currentSnackbarData != null) FeedbackSnackbarHost(local.snackbar)
        FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap, Alignment.End),
            verticalArrangement = Arrangement.spacedBy(12.dp), content = content)
    }
}

/** Primary commits share filled emphasis and a minimum 48 dp target inside CommitActions. */
@Composable
internal fun CommitButton(onClick: () -> Unit, enabled: Boolean = true, content: @Composable RowScope.() -> Unit) {
    PodListButton(onClick = onClick, enabled = enabled, modifier = Modifier.heightIn(min = 48.dp), content = content)
}

@Composable
internal fun ContentTextButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    colors: ButtonColors = ButtonDefaults.textButtonColors(),
    content: @Composable RowScope.() -> Unit
) {
    // Callers supply the 16 dp gutter; the label starts on that keyline.
    PodListTextButton(onClick, modifier.heightIn(min = 48.dp), enabled = enabled,
        colors = colors, flush = true, contentPadding = PaddingValues(vertical = 8.dp), content = content)
}

/** Bordered secondary commands remain recognisable beside headings and explanatory text. */
@Composable
internal fun ContentActionButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    destructive: Boolean = false,
    content: @Composable RowScope.() -> Unit
) {
    val color = if (destructive) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.primary
    PodListOutlinedButton(onClick, modifier.heightIn(min = 48.dp),
        colors = ButtonDefaults.outlinedButtonColors(contentColor = color),
        border = androidx.compose.foundation.BorderStroke(1.dp, if (destructive) color else MaterialTheme.colorScheme.outline),
        content = content)
}

private val LocalTooltipPosition = staticCompositionLocalOf { TooltipAnchorPosition.Above }

/** Only bars with page actions split at large text sizes; history-only controls stay inline. */
@Composable
internal fun PodListTopAppBar(
    title: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    navigationIcon: @Composable () -> Unit = {},
    actions: @Composable RowScope.() -> Unit = {},
    scrollBehavior: TopAppBarScrollBehavior? = null,
    compactTitle: Boolean = false,
    separateActions: Boolean = true,
    titleVisible: Boolean = true,
    titleText: String? = null,
    buttonSlots: Int = 0,
) = CompositionLocalProvider(LocalTooltipPosition provides TooltipAnchorPosition.Below) {
    val large = LocalDensity.current.fontScale >= 1.5f
    val colors = TopAppBarDefaults.topAppBarColors()
    val fraction = scrollBehavior?.state?.overlappedFraction ?: 0f
    val container = androidx.compose.ui.graphics.lerp(colors.containerColor, colors.scrolledContainerColor,
        androidx.compose.animation.core.FastOutLinearInEasing.transform(fraction))
    Surface(Modifier.fillMaxWidth(), color = container) {
        BoxWithConstraints(modifier.paneContent()) {
            // The same directory can be beside a 592 dp detail or alone on a narrow cover.
            // Reserve history even when Undo is hidden so its arrival cannot move the title.
            // The five Library controls leave only 68dp for the title on a 328dp pane.
            // Keep their order and tap areas, even as the history slot becomes active.
            val narrow = !large && buttonSlots >= 5 && maxWidth < 360.dp
            val titleStyle = if (narrow) MaterialTheme.typography.titleMedium else MaterialTheme.typography.titleLarge
            val fits = if ((large || narrow) && titleVisible && titleText != null) {
                val size = androidx.compose.ui.text.rememberTextMeasurer().measure(
                    titleText, style = titleStyle, softWrap = false)
                with(LocalDensity.current) { size.size.width.toDp() + 48.dp * buttonSlots + 32.dp <= maxWidth }
            } else false
            val split = (large || narrow) && separateActions && titleVisible && !fits
            Column {
                TopAppBar(title = {
                    if (narrow) ProvideTextStyle(titleStyle, title) else title()
                }, navigationIcon = navigationIcon,
                    expandedHeight = when {
                        large && fits -> with(LocalDensity.current) { maxOf(64.dp, 28.sp.toDp() + 16.dp) }
                        large && titleVisible -> with(LocalDensity.current) { 56.sp.toDp() + 16.dp }
                        compactTitle -> 56.dp
                        else -> 64.dp
                    },
                    colors = TopAppBarDefaults.topAppBarColors(containerColor = container, scrolledContainerColor = container),
                    scrollBehavior = scrollBehavior, actions = { if (!split) actions() })
                if (split) Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp),
                    horizontalArrangement = Arrangement.End, verticalAlignment = Alignment.CenterVertically,
                    content = actions)
            }
        }
    }
}

/** Quiet, inset separators keep adjacent list rows distinct without heavy rules. */
@Composable
internal fun ContentDivider() {
    HorizontalDivider(Modifier.padding(horizontal = 16.dp), color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = .55f))
}

@Composable
internal fun EditorSheet(title: String, close: () -> Unit, done: (() -> Unit)? = null, doneEnabled: Boolean = true, doneLabel: Int = R.string.m4_done, immediateChoice: Boolean = false, content: @Composable ColumnScope.() -> Unit) {
    val model = LocalAppModel.current
    FeedbackSheet(modifier = historyShortcuts(model), onDismissRequest = close, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.fillMaxWidth().imePadding()) {
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
                content()
            }
            CommitActions(Modifier.padding(16.dp)) {
                if (immediateChoice) {
                    ContentTextButton(onClick = close) { Text(stringResource(R.string.cancel)) }
                } else {
                    CommitButton(onClick = done ?: close, enabled = doneEnabled) { Text(stringResource(doneLabel)) }
                }
            }
        }
    }
}

@Composable
internal fun <T> ChoiceRows(choices: List<Pair<T, String>>, selected: T, supporting: ((T) -> String)? = null, enabled: Boolean = true, choose: (T) -> Unit) {
    choices.forEach { (value, label) ->
        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).selectable(selected == value, enabled = enabled, role = Role.RadioButton, onClick = { choose(value) }).semantics(mergeDescendants = true) {}, verticalAlignment = Alignment.CenterVertically) {
            RadioButton(selected == value, onClick = null, enabled = enabled)
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f).padding(vertical = 8.dp)) {
                Text(label)
                supporting?.let { Text(it(value), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant) }
            }
        }
    }
}

@Composable
internal fun NumberField(label: String, value: Double?, integer: Boolean = false, minimum: Double = 0.0, autofocus: Boolean = false, draftKey: String? = null, changed: (Double?) -> Unit) {
    val viewDraftPrefix = LocalViewDraftPrefix.current
    val drafts = LocalFormDrafts.current
    val key = draftKey ?: requireNotNull(viewDraftPrefix) + "/number/$label"
    val initial = value?.let { if (integer) it.toLong().toString() else NumberInput.format(it) }.orEmpty()
    // Raw drafts own the field until finish/discard/Undo, so delayed model echoes cannot replace input.
    var text by rememberDraftText(key, initial)
    val problem = NumberInput.problem(text, minimum, integer)
    val valid = problem == null
    LaunchedEffect(valid) { viewDraftPrefix?.let { drafts.put("$it/invalid/$label", (!valid).toString()) } }
    val model = LocalAppModel.current
    val currentValid by rememberUpdatedState(valid)
    DisposableEffect(Unit) { onDispose { if (!currentValid) model.messages.trySend(AppMessage(R.string.invalid_number_not_applied)) } }
    var fieldValue by rememberDraftFieldValue(key, text)
    OutlinedTextField(fieldValue, { fieldValue = it; text = it.text; val n = NumberInput.parse(it.text); if (it.text.isBlank()) changed(null) else if (n != null && n.isFinite() && n >= minimum && (!integer || n % 1 == 0.0 && n <= Int.MAX_VALUE)) changed(n) },
        label = { Text(label) }, placeholder = { Text(stringResource(R.string.any)) }, singleLine = true,
        isError = !valid, supportingText = if (!valid) ({ InlineError(if (integer) stringResource(when (problem) {
            NumberInput.Problem.WholeNumber -> R.string.number_whole_error
            NumberInput.Problem.Maximum -> R.string.number_maximum_error
            NumberInput.Problem.Minimum -> R.string.number_minimum_error
            else -> R.string.number_integer_error
        }, minimum.toLong(), Int.MAX_VALUE) else stringResource(R.string.m4_number_error, minimum.toLong())) }) else null,
        // Number requests TYPE_CLASS_NUMBER without the decimal-point flag; pasted text is still validated.
        keyboardOptions = KeyboardOptions(keyboardType = if (integer) KeyboardType.Number else KeyboardType.Decimal), modifier = Modifier.fillMaxWidth().then(if (autofocus) FocusedInputModifier() else Modifier))
}

private val speedNumberFormat = ThreadLocal<Pair<java.util.Locale, java.text.NumberFormat>>()

@Composable
internal fun speedSetting(value: Double): String {
    val locale = LocalConfiguration.current.locales[0]
    val number = remember(value, locale) {
        val cached = speedNumberFormat.get()
        val formatter = if (cached != null && cached.first == locale) cached.second else {
            java.text.NumberFormat.getNumberInstance(locale).apply {
                minimumFractionDigits = 1; maximumFractionDigits = 2; isGroupingUsed = false
            }.also { speedNumberFormat.set(locale to it) }
        }
        formatter.format(value)
    }
    return stringResource(R.string.speed_value, number)
}

@Composable
internal fun CheckRow(label: String, checked: Boolean, inset: Boolean = false, changed: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().background(if (checked) MaterialTheme.colorScheme.secondaryContainer else androidx.compose.ui.graphics.Color.Transparent).padding(horizontal = if (inset) 16.dp else 0.dp).heightIn(min = 48.dp).toggleable(checked, role = Role.Checkbox, onValueChange = changed).semantics(mergeDescendants = true) {}, verticalAlignment = Alignment.CenterVertically) {
        Checkbox(checked, null); Spacer(Modifier.width(12.dp)); Text(label, Modifier.weight(1f))
    }
}

@Composable
internal fun SwitchRow(label: String, checked: Boolean, help: String? = null, changed: (Boolean) -> Unit) {
    ListItem(colors = ListItemDefaults.colors(containerColor = androidx.compose.ui.graphics.Color.Transparent), modifier = Modifier.fillMaxWidth().toggleable(checked, role = Role.Switch, onValueChange = changed).semantics(mergeDescendants = true) {},
        headlineContent = { Text(label) }, supportingContent = help?.let { { Text(it) } }, trailingContent = { Switch(checked, null) })
    ContentDivider()
}

@Composable
internal fun FocusedInputModifier(
    once: Boolean = false,
    focusRequest: MutableState<Long?>? = null,
    initialFocusHandled: MutableState<Boolean>? = null,
    onExplicitFocus: () -> Unit = {},
): Modifier {
    val focus = remember { FocusRequester() }
    val browsing = LocalBrowsingState.current
    val route = LocalBrowsingRoute.current
    val firstVisit = initialFocusHandled ?: if (once) rememberSaveable { mutableStateOf(false) } else remember { mutableStateOf(false) }
    // A shortcut can navigate before Now Playing finishes collapsing. Leave
    // that request pending until the visible field actually accepts focus.
    val covered = LocalPlayerExpanded.current
    val token = focusRequest?.value
    val keyboard = androidx.compose.ui.platform.LocalSoftwareKeyboardController.current
    LaunchedEffect(covered, token) {
        if (covered) return@LaunchedEffect
        val visited = once && route in browsing?.focusedRoutes.orEmpty()
        if (token == null && (firstVisit.value || visited)) return@LaunchedEffect
        if (focus.requestFocus()) {
            firstVisit.value = true
            if (once) browsing?.focusedRoutes?.add(route)
            if (token != null && focusRequest.value == token) {
                onExplicitFocus()
                focusRequest.value = null
                keyboard?.show()
            }
        }
    }
    // Restoring a pane can focus its first text field even without a new
    // request. Once a draft has opened, require a tap on a remounted Name.
    val remounted = remember(initialFocusHandled) { initialFocusHandled?.value == true }
    val activation = if (remounted) Modifier.touchActivatedField(focus, covered)
        else Modifier.focusProperties { canFocus = !covered }
    return activation.focusRequester(focus).then(textFieldHistoryShortcuts())
}

@Composable
internal fun Modifier.touchActivatedField(key: Any, covered: Boolean = false): Modifier {
    val input = LocalInputModeManager.current
    val accessibility = LocalContext.current.getSystemService(AccessibilityManager::class.java)
    var touched by remember(key) { mutableStateOf(false) }
    return pointerInput(key) {
        awaitEachGesture {
            awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            touched = true
        }
    }.focusProperties {
        canFocus = !covered && (touched || input.inputMode == InputMode.Keyboard || accessibility?.isEnabled == true)
    }.onFocusChanged { if (!it.isFocused) touched = false }
}

internal fun Modifier.keyboardOutline() = composed {
    var focused by remember { mutableStateOf(false) }
    onFocusChanged { focused = it.isFocused }
        .then(if (focused) Modifier.border(2.dp, MaterialTheme.colorScheme.primary, MaterialTheme.shapes.small) else Modifier)
}

@Composable
internal fun Modifier.selectionMark(selected: Boolean): Modifier {
    if (!selected) return this
    val color = MaterialTheme.colorScheme.primary
    return drawWithContent {
        drawContent()
        val x = if (layoutDirection == LayoutDirection.Ltr) 2.dp.toPx() else size.width - 2.dp.toPx()
        drawLine(color, Offset(x, 8.dp.toPx()), Offset(x, size.height - 8.dp.toPx()), 4.dp.toPx())
    }
}

@Composable
internal fun ActionIcon(icon: Int, label: String, modifier: Modifier = Modifier, enabled: Boolean = true, action: () -> Unit) {
    ActionTooltip(label) {
        IconButton(onClick = action, enabled = enabled, modifier = modifier.size(48.dp).iconControlSemantics(label, enabled, action)) { Icon(androidx.compose.ui.res.painterResource(icon), null) }
    }
}

private val LocalActionTooltip = staticCompositionLocalOf<(() -> Unit)?> { null }

/** A separately focusable button with no decorative semantic children.
 * Clearing resets Material's later clickable semantics, including its merge boundary. Put
 * that boundary BEFORE the clear so tooltip, sheet and episode-row ancestors cannot absorb
 * this button (and lose its role). Clearing descendants also keeps the Android bridge from
 * moving the label/role onto synthetic children. Restore the click and focus actions below.
 */
@Composable
internal fun Modifier.iconControlSemantics(label: String, enabled: Boolean = true, action: () -> Unit): Modifier {
    val focus = remember { FocusRequester() }
    var isFocused by remember { mutableStateOf(false) }
    val tooltip = LocalActionTooltip.current
    return keyboardOutline().focusRequester(focus).onFocusChanged { isFocused = it.isFocused }
        .semantics(mergeDescendants = true) {}
        .clearAndSetSemantics {
            contentDescription = label
            role = Role.Button
            if (enabled) {
                focused = isFocused
                requestFocus { focus.requestFocus() }
            } else disabled()
            onClick { if (enabled) action(); enabled }
            if (enabled && tooltip != null) onLongClick { tooltip(); true }
        }
}

@Composable
internal fun ActionTooltip(label: String, content: @Composable () -> Unit) {
    val state = rememberTooltipState()
    val scope = rememberCoroutineScope()
    val showTooltip = remember(scope, state) { { scope.launch { state.show() }; Unit } }
    TooltipBox(positionProvider = TooltipDefaults.rememberTooltipPositionProvider(LocalTooltipPosition.current), tooltip = { PlainTooltip { Text(label) } }, state = state) {
        CompositionLocalProvider(LocalActionTooltip provides showTooltip) { content() }
    }
}

@Composable
internal fun DetailAction(icon: Int, label: String, action: () -> Unit) {
    ListItem(colors = ListItemDefaults.colors(containerColor = androidx.compose.ui.graphics.Color.Transparent), modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable(onClick = action),
        leadingContent = { Icon(androidx.compose.ui.res.painterResource(icon), null) }, headlineContent = { Text(label) })
}

@Composable
internal fun ProgressModifier(label: Int): Modifier {
    val name = stringResource(label)
    return Modifier.semantics { contentDescription = name }
}

@Composable
internal fun SearchClearButton(text: String, clear: () -> Unit) {
    if (text.isNotEmpty()) ActionIcon(R.drawable.ic_close, stringResource(R.string.clear_search), action = clear)
}

/** Field supporting slots and other inline failures share one tone, size and announcement. */
@Composable
internal fun InlineError(message: String, modifier: Modifier = Modifier) {
    Text(message, modifier.padding(vertical = 4.dp).errorAnnouncement(), color = MaterialTheme.colorScheme.error,
        style = MaterialTheme.typography.bodySmall)
}

/** Loading draws inside a permanent seam, so existing content keeps its position. */
@Composable
internal fun LoadingLine(loading: Boolean, label: Int, modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth().height(4.dp)) {
        if (loading) LinearProgressIndicator(Modifier.fillMaxWidth().then(ProgressModifier(label)))
    }
}
