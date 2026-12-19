package app.podlist

import org.junit.Assert.assertEquals
import org.junit.Test

class DragScrollTest {
    @Test fun scrollSpeedIsIndependentOfRefreshRate() {
        for (hz in listOf(60, 90, 120)) {
            val elapsed = 1_000_000_000L / hz
            assertEquals(1500f, dragScrollPixels(1f, elapsed) * hz, .001f)
            assertEquals(-750f, dragScrollPixels(-.5f, elapsed) * hz, .001f)
        }
    }

    @Test fun stalledFramesAndOutOfBoundsPointersCannotLeapOverRows() {
        assertEquals(48f, dragScrollPixels(2f, 1_000_000_000L), 0f)
        assertEquals(-24f, dragScrollPixels(-2f, 16_000_000L), 0f)
        assertEquals(0f, dragScrollPixels(.5f, 0L), 0f)
    }
}
