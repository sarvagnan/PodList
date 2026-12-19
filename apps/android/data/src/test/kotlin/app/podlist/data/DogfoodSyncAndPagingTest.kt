package app.podlist.data

import app.podlist.domain.*
import kotlinx.serialization.encodeToString
import kotlin.test.*

class DogfoodSyncAndPagingTest {
    private fun sub(id: String) = Subscription(
        id = id,
        feedUrl = "https://example.com/$id.xml",
        title = "Podcast $id",
        author = null,
        description = null,
        artwork = null,
        subscribedAt = 1_000L,
        unsubscribedAt = null,
        playbackSettings = PlaybackSettingsOverride(),
        playedThreshold = null,
    )

    private fun ep(id: String, subId: String, published: Long) = Episode(
        id = id,
        subscriptionId = subId,
        guid = "guid-$id",
        title = "Episode $id",
        description = "Long show notes for $id",
        published = published,
        duration = 1800.0,
        audioUrl = "https://cdn.example.com/$id.mp3",
        audioUpdatedAt = null,
        artwork = null,
        chapters = emptyList(),
    )

    @Test fun `evaluatePaged returns bounded rows alongside the true total count`() {
        val db = LocalDatabase(":memory:")
        try {
            val s = sub("s1")
            val episodes = (1..25).map { ep("e$it", "s1", 10_000L + it * 1_000L) }
            db.upsertLibrary(listOf(s), episodes, cursor = 1)
            val view = View("v-all", "All Episodes", ViewFilter(), ViewSort.PublishedDesc, null)
            val page = db.evaluatePaged(view, now = 50_000L, pageLimit = 10)
            assertEquals(10, page.rows.size)
            assertEquals(25, page.totalCount)
            assertEquals("e25", page.rows.first()["id"])

            val limitedView = view.copy(limit = 7)
            val capped = db.evaluatePaged(limitedView, now = 50_000L, pageLimit = 10)
            assertEquals(7, capped.rows.size)
            assertEquals(7, capped.totalCount)
        } finally {
            db.close()
        }
    }

    @Test fun `ViewQuery LastDays binds an integer millisecond cutoff`() {
        val now = 1_700_000_000_000L
        val compiled = ViewQuery.compile(
            ViewFilter(published = PublishedFilter.LastDays(7), played = PlayedFilter.Unplayed),
            ViewSort.PublishedDesc,
            limit = null,
            now = now,
        )
        assertEquals(now - 7L * 86_400_000L, compiled.params.first())
        assertTrue(compiled.params.first() is Long)
    }

    @Test fun `multi-page initial sync defers search and keeps library incomplete until the last page`() {
        val db = LocalDatabase(":memory:")
        try {
            db.setMeta("registered", "true")
            var notifications = 0
            db.onChanged = { notifications++ }
            val s = sub("s1")
            val p1 = LibraryPage(cursor = 10, subscriptions = listOf(s), episodes = listOf(ep("e1", "s1", 1_000L)), more = true)
            val p2 = LibraryPage(cursor = 20, subscriptions = emptyList(), episodes = listOf(ep("e2", "s1", 2_000L)), more = false)
            var libraryIncompleteDuringPage1 = false
            var searchDeferredDuringPage1 = false
            val transport = SyncTransport { method, path, _ ->
                when {
                    method == "GET" && path.startsWith("/api/sync/pull") ->
                        ProtocolJson.encodeToString(PullPage(cursor = 1, snapshot = State.initial(), operations = emptyList()))
                    method == "GET" && path == "/api/library/changes?since=0" ->
                        ProtocolJson.encodeToString(p1)
                    method == "GET" && path == "/api/library/changes?since=10" -> {
                        libraryIncompleteDuringPage1 = !db.hasCompletedLibrarySync()
                        searchDeferredDuringPage1 = !db.searchReady()
                        ProtocolJson.encodeToString(p2)
                    }
                    else -> error("Unexpected request: $method $path")
                }
            }
            SyncClient(db, transport).sync()
            assertTrue(libraryIncompleteDuringPage1, "hasCompletedLibrarySync should remain false while page.more is true")
            assertTrue(searchDeferredDuringPage1, "Multi-page initial sync should defer live FTS5 triggers")
            assertTrue(db.hasCompletedLibrarySync(), "hasCompletedLibrarySync should flip true after the final page")
            assertEquals("20", db.getMeta("catalogueCursor"))
            // Only the pull commit + final library completion notify; no per-page storm.
            assertTrue(notifications <= 2, "Expected <=2 notifications, got $notifications")
        } finally {
            db.close()
        }
    }
}
