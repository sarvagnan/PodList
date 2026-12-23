package app.podlist.domain

import kotlin.test.*
import org.junit.jupiter.api.Test

class ListeningReportingTest {
    @Test fun `Listening coalesce sums matching keys and preserves first-seen order`() {
        val coalesced = Listening.coalesce(listOf(
            ListeningAmount("2026-12-09", "sub-a", 1.5),
            ListeningAmount("2026-12-09", "sub-b", 2.0),
            ListeningAmount("2026-12-09", "sub-a", 3.5),
            ListeningAmount("2026-12-10", "sub-a", 4.0),
            ListeningAmount("2026-12-09", "sub-b", 1.0)
        ))
        assertEquals(
            listOf(
                ListeningAmount("2026-12-09", "sub-a", 5.0),
                ListeningAmount("2026-12-09", "sub-b", 3.0),
                ListeningAmount("2026-12-10", "sub-a", 4.0)
            ),
            coalesced
        )
    }
}
