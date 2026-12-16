package app.podlist

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.RowScope
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawOutline
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.inset
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp

// Draw over Material's focus tint. Keep the ring inside the container so edge-to-edge
// buttons are not clipped, and use the foreground colour even on inverse surfaces.
@Composable
private fun Modifier.buttonFocus(shape: Shape, color: Color, flush: Boolean = false): Modifier {
    var focused by remember { mutableStateOf(false) }
    return onFocusChanged { focused = it.isFocused }.drawWithContent {
        drawContent()
        if (focused) {
            // ContentTextButton has no horizontal padding. Frame its label from outside.
            val gap = if (flush) (-4).dp else 3.dp
            // Material centres a 40 dp visual button in a 48 dp minimum target.
            val insetY = if (size.height <= 48.dp.toPx()) 7.dp else 3.dp
            inset(horizontal = gap.toPx(), vertical = insetY.toPx()) {
                drawOutline(shape.createOutline(size, layoutDirection, this), color, style = Stroke(2.dp.toPx()))
            }
        }
    }
}

@Composable
internal fun PodListButton(
    onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true,
    content: @Composable RowScope.() -> Unit
) {
    Button(onClick, modifier.buttonFocus(ButtonDefaults.shape, MaterialTheme.colorScheme.onPrimary), enabled, content = content)
}

@Composable
internal fun PodListFilledTonalButton(
    onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true,
    content: @Composable RowScope.() -> Unit
) {
    FilledTonalButton(onClick, modifier.buttonFocus(ButtonDefaults.filledTonalShape, MaterialTheme.colorScheme.onSecondaryContainer),
        enabled, content = content)
}

@Composable
internal fun PodListOutlinedButton(
    onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true,
    colors: ButtonColors = ButtonDefaults.outlinedButtonColors(),
    border: BorderStroke? = ButtonDefaults.outlinedButtonBorder(enabled),
    contentPadding: PaddingValues = ButtonDefaults.ContentPadding,
    content: @Composable RowScope.() -> Unit
) {
    OutlinedButton(onClick, modifier.buttonFocus(ButtonDefaults.outlinedShape, colors.contentColor), enabled,
        colors = colors, border = border, contentPadding = contentPadding, content = content)
}

@Composable
internal fun PodListTextButton(
    onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true,
    colors: ButtonColors = ButtonDefaults.textButtonColors(),
    contentPadding: PaddingValues = ButtonDefaults.TextButtonContentPadding,
    flush: Boolean = false,
    content: @Composable RowScope.() -> Unit
) {
    val shape = if (flush) MaterialTheme.shapes.extraSmall else ButtonDefaults.textShape
    TextButton(onClick, modifier.buttonFocus(shape, colors.contentColor, flush), enabled,
        colors = colors, contentPadding = contentPadding, content = content)
}

@Composable
internal fun PodListDropdownMenu(
    expanded: Boolean, onDismissRequest: () -> Unit, offset: DpOffset = DpOffset.Zero,
    content: @Composable ColumnScope.() -> Unit
) {
    DropdownMenu(expanded, onDismissRequest, offset = offset,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline), content = content)
}
