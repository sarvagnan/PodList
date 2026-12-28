package app.podlist.data

import kotlin.test.Test
import kotlin.test.assertEquals
import uniffi.podlist_core_ffi.coreMatchingPodcasts

class NoteChaptersTest {
    @Test fun timedLinesBecomeChaptersWithinTheRecording() {
        val chapters = noteChapters("<p>0:00 Intro<br/>1:12 Topic<br/>2:00 Credits</p>", 110.0)
        assertEquals(listOf(0.0, 72.0), chapters.map { it.start })
        assertEquals(listOf("Intro", "Topic"), chapters.map { it.title })
    }

    @Test fun podcastTitleMatchesReturnSubscriptionIndexesInRelevanceOrder() {
        assertEquals(listOf(1, 0), coreMatchingPodcasts("cafe", listOf("Late Café", "Café", "News")))
    }
}
