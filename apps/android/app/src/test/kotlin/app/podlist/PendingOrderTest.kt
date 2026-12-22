package app.podlist

import org.junit.Assert.assertEquals
import org.junit.Test

class PendingOrderTest {
    private val saved = listOf("a", "b", "c", "d")

    @Test fun aDropShowsAtOnceAndHandsOverToTheSavedOrder() {
        val pending = PendingOrder.drop(saved, null, "a", 2)
        assertEquals(listOf("b", "c", "a", "d"), PendingOrder.shown(saved, pending))
        assertEquals(pending.order, PendingOrder.shown(pending.order, pending))
    }

    @Test fun aSecondDropBeforeTheFirstIsSavedNeverSnapsBack() {
        val first = PendingOrder.drop(saved, null, "a", 3)
        val second = PendingOrder.drop(saved, first, "d", 0)
        assertEquals(listOf("d", "b", "c", "a"), second.order)
        // Saves land one after the other, and each one still shows the final order.
        for (committed in listOf(saved, first.order, second.order)) assertEquals(second.order, PendingOrder.shown(committed, second))
    }

    @Test fun anotherDevicesOrderWinsOverAPendingOne() {
        val pending = PendingOrder.drop(saved, null, "a", 3)
        val synced = listOf("d", "c", "b", "a")
        assertEquals(synced, PendingOrder.shown(synced, pending))
        assertEquals(listOf("c", "b", "a", "d"), PendingOrder.drop(synced, pending, "d", 9).order)
    }
}
