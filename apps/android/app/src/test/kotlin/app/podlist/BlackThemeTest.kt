package app.podlist

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class BlackThemeTest {
    private fun contrast(a: Color, b: Color): Float {
        val (light, dark) = listOf(a.luminance(), b.luminance()).sortedDescending()
        return (light + .05f) / (dark + .05f)
    }

    @Test fun pagesNavigationAndPlayerAreBlack() = with(BlackColors) {
        for (surface in listOf(background, this.surface, surfaceDim, surfaceContainerLowest, surfaceContainer)) assertEquals(Color.Black, surface)
    }

    @Test fun textAndControlsKeepTheirContrastOnEverySurface() = with(BlackColors) {
        for (surface in listOf(background, surfaceContainerLow, surfaceContainerHigh, surfaceContainerHighest, surfaceBright)) {
            for (text in listOf(onSurface, onSurfaceVariant, primary, error)) assertTrue("$text on $surface", contrast(text, surface) >= 4.5f)
        }
        assertTrue("Controls outlined on black", contrast(outline, background) >= 3f)
        for ((text, fill) in listOf(onPrimary to primary, onSecondaryContainer to secondaryContainer, onErrorContainer to errorContainer)) {
            assertTrue("$text on $fill", contrast(text, fill) >= 4.5f)
        }
    }
}
