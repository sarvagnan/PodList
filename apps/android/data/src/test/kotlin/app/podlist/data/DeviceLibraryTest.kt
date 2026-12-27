package app.podlist.data

import app.podlist.domain.*
import kotlinx.serialization.json.*
import java.nio.file.Path
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit.SECONDS
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference
import org.junit.jupiter.api.Test
import java.nio.file.Files
import kotlin.test.*

private const val feedUrl = "https://podcast.test/rss"
private fun xml(guid: String = "g1", duration: String = "100", audio: String = "https://podcast.test/a", extra: String = "") = """<rss xmlns:itunes="urn:itunes" xmlns:podcast="urn:podcast"><channel><title>Café podcast</title><itunes:author>Author</itunes:author><item><guid>$guid</guid><title>Episode</title><description>Résumé</description><pubDate>2026-11-09T00:00:00Z</pubDate><enclosure url="$audio"/><itunes:duration>$duration</itunes:duration><podcast:chapters url="https://podcast.test/chapters"/></item>$extra</channel></rss>"""
private class FeedNetwork : PublisherTransport {
    var body = xml()
    var status = 200
    val statusByUrl = mutableMapOf<String, Int>()
    val requests: MutableList<Pair<String, Map<String, String>>> = java.util.Collections.synchronizedList(mutableListOf())
    override fun get(url: String, headers: Map<String, String>): PublisherResponse {
        requests += url to headers
        return PublisherResponse(statusByUrl[url] ?: status, body, "etag-v1", "yesterday")
    }
}
/** Moves every feed's last check back by the shortest interval, so a single refresh is due again. */
private fun LocalDatabase.feedsDue() = execute("UPDATE feed_state SET checked_at = checked_at - ?", listOf(DeviceLibrary.PollMillis))
class DeviceLibraryTest {
    private fun device(block: (LocalDatabase, DeviceLibrary, FeedNetwork) -> Unit) {
        LocalDatabase(":memory:", standalone = true).use { db ->
            db.ensureState()
            val network = FeedNetwork()
            block(db, DeviceLibrary(db, network) { 1_800_000_000_000 }, network)
        }
    }
    @Test fun `shared polling steps obey the synced interval for every trigger`() {
        val file = Path.of(System.getProperty("podlist.protocol"), "feed-polling.json")
        val steps = ProtocolJson.parseToJsonElement(Files.readString(file)).jsonObject.getValue("steps").jsonArray
        LocalDatabase(":memory:", standalone = true).use { db ->
            db.ensureState()
            var now = 0L
            lateinit var response: PublisherResponse
            val requests = mutableListOf<Map<String,String>>()
            val library = DeviceLibrary(db, PublisherTransport { _, headers ->
                requests += headers.filterKeys { it.startsWith("If-") }.mapKeys { it.key.lowercase() }
                response
            }) { now }
            var subscription = ""
            for ((i, value) in steps.withIndex()) {
                val step = value.jsonObject
                now = step.getValue("now").jsonPrimitive.long
                val interval = step.getValue("intervalMinutes").jsonPrimitive.long
                if (FeedPolling.minutesOf(db.loadState()) != interval) db.record(Change.SetFeedRefreshInterval(interval), now)
                response = PublisherResponse(step.getValue("status").jsonPrimitive.int, xml(), step.getValue("etag").jsonPrimitive.contentOrNull, step.getValue("lastModified").jsonPrimitive.contentOrNull)
                requests.clear()
                val before = db.query("SELECT checked_at FROM feed_state").singleOrNull()?.get("checked_at")
                val due = step.getValue("due").jsonPrimitive.boolean
                when (val trigger = step.getValue("trigger").jsonPrimitive.content) {
                    "subscribe" -> subscription = library.subscribe(feedUrl).id
                    "scheduled" -> library.refresh()
                    "manual" -> {
                        val summary = if (i % 2 == 0) library.refreshAllFeeds() else library.refreshSubscription(subscription)
                        if (!due) assertEquals(listOf(SkippedFeed(subscription, (before as Number).toLong())), summary.skipped, "step $i")
                    }
                    else -> error("Unknown trigger $trigger")
                }
                assertEquals(if (due) 1 else 0, requests.size, "step $i")
                if (due) assertEquals(ProtocolJson.decodeFromJsonElement<Map<String,String>>(step.getValue("headers")), requests.single())
                val expected = step.getValue("expected").jsonObject
                val row = db.query("SELECT * FROM feed_state").single()
                val checked = (row["checked_at"] as Number).toLong()
                val failures = (row["failures"] as Number).toInt()
                assertEquals(expected.getValue("checkedAt").jsonPrimitive.long, checked, "step $i")
                assertEquals(expected.getValue("failures").jsonPrimitive.int, failures, "step $i")
                assertEquals(expected.getValue("etag").jsonPrimitive.contentOrNull, row["etag"])
                assertEquals(expected.getValue("lastModified").jsonPrimitive.contentOrNull, row["last_modified"])
                assertEquals(expected.getValue("backoff").jsonPrimitive.long, FeedPolling.backoffMillis(failures))
                assertEquals(expected.getValue("nextCheckAt").jsonPrimitive.long, FeedPolling.nextCheckAt(checked, failures, interval))
            }
        }
    }
    @Test fun `shared Episode identities survive feed polls`() = device { db, library, network ->
        val poll = ProtocolJson.parseToJsonElement(Files.readString(Path.of(System.getProperty("podlist.protocol"), "episode-identity.json"))).jsonObject.getValue("poll").jsonObject
        network.body = poll.getValue("first").jsonPrimitive.content
        val id = library.subscribe(feedUrl).id
        val before = db.query("SELECT id,guid FROM episode").associate { it["id"] to it["guid"] }
        network.body = poll.getValue("next").jsonPrimitive.content
        db.feedsDue()
        library.refreshSubscription(id)
        for (value in poll.getValue("matches").jsonArray) {
            val match = value.jsonObject
            val row = db.query("SELECT id FROM episode WHERE guid = ?", listOf(match.getValue("guid").jsonPrimitive.content)).single()
            assertEquals(match.getValue("previous").jsonPrimitive.contentOrNull, before[row["id"]])
        }
    }
    @Test fun `Subscribe persists feed identity Back Catalogue and folded metadata`() = device { db, library, _ ->
        val subscription = library.subscribe(feedUrl)
        assertEquals(feedUrl, subscription.feedUrl)
        assertEquals("Café podcast", subscription.title)
        val episode = db.query("SELECT * FROM episode").single()
        assertEquals("g1", episode["guid"])
        assertEquals("https://podcast.test/chapters", episode["chapters_url"])
        assertEquals("resume", episode["description_folded"])
        assertEquals(1, db.evaluate(View("v", "", ViewFilter(text = "cafe resume"), ViewSort.PublishedDesc, null), 0).size)
        assertTrue(db.outbox().isEmpty())
    }
    @Test fun `failed Subscribe leaves no partial Subscription`() = device { db, library, network ->
        network.body = "<html/>"
        assertFails { library.subscribe(feedUrl) }
        assertTrue(db.query("SELECT * FROM subscription").isEmpty())
        assertTrue(db.query("SELECT * FROM episode").isEmpty())
        assertTrue(db.query("SELECT * FROM feed_state").isEmpty())
    }
    @Test fun `Unsubscribe keeps ids settings Entries stars Positions rules and downloads`() = device { db, library, network ->
        val sub = library.subscribe(feedUrl)
        val first = db.query("SELECT id FROM episode").single()["id"] as String
        network.body = xml(extra = "<item><guid>g2</guid><enclosure url='https://podcast.test/b'/></item><item><guid>g3</guid><enclosure url='https://podcast.test/c'/></item>")
        db.feedsDue()
        library.refreshSubscription(sub.id)
        val starred = db.query("SELECT id FROM episode WHERE guid = 'g2'").single()["id"] as String
        db.recordAll(listOf(Change.AddEntry("default", first, Placement.Last), Change.ReportPosition("default", first, 12.0, 100),
            Change.SetStar(starred, true), Change.SetSubscriptionOverrides(sub.id, PlaybackSettingsOverride(speed = 1.5), 0.0),
            Change.SetDownloadRule(DownloadRule(sub.id, "device", DownloadMode.OnEntry, null))), 100)
        db.execute("INSERT INTO download VALUES (?, 1, 50, 100)", listOf(first))
        val state = db.loadState()
        library.unsubscribe(sub.id)
        val visible = db.evaluate(View("v", "", ViewFilter(), ViewSort.PublishedDesc, null), 0)
        assertEquals(setOf(first, starred), visible.map { it["id"] }.toSet())
        assertEquals(3, db.query("SELECT * FROM episode").size)
        assertEquals(state, db.loadState())
        assertEquals(1, db.query("SELECT * FROM download").size)
        val requests = network.requests.size
        val restored = library.subscribe(feedUrl)
        assertEquals(sub.id, restored.id)
        assertEquals(1.5, restored.playbackSettings.speed)
        assertEquals(0.0, restored.playedThreshold)
        assertEquals(requests, network.requests.size)
        assertEquals(3, db.evaluate(View("v", "", ViewFilter(), ViewSort.PublishedDesc, null), 0).size)
        assertTrue(db.outbox().isEmpty())
    }
    @Test fun `refresh retains disappeared Episodes and merges unambiguous changed guids`() = device { db, library, network ->
        val sub = library.subscribe(feedUrl)
        val id = db.query("SELECT id FROM episode").single()["id"]
        network.body = xml(guid = "renamed", duration = "120", audio = "https://podcast.test/redirected")
        db.feedsDue()
        library.refreshSubscription(sub.id)
        assertEquals(id, db.query("SELECT * FROM episode").single()["id"])
        assertEquals("renamed", db.query("SELECT * FROM episode").single()["guid"])
        assertNull(db.query("SELECT * FROM episode").single()["audio_updated_at"])
        network.body = "<rss><channel><title>Empty today</title></channel></rss>"
        db.feedsDue()
        library.refreshSubscription(sub.id)
        assertEquals(1, db.query("SELECT * FROM episode").size)
    }
    @Test fun `reusing an old guid keeps the renamed Episode and its marks in either feed order`() {
        val renamed = "<item><guid>renamed</guid><enclosure url='https://podcast.test/a'/></item>"
        val returned = "<item><guid>g1</guid><enclosure url='https://podcast.test/b'/></item>"
        for (items in listOf(renamed + returned, returned + renamed)) device { db, library, network ->
            val sub = library.subscribe(feedUrl)
            val original = db.query("SELECT id FROM episode").single()["id"] as String
            db.record(Change.SetStar(original, true), 100)
            fun poll(body: String) {
                network.body = body
                db.feedsDue()
                library.refreshSubscription(sub.id)
            }
            poll(xml(guid = "renamed"))
            val both = "<rss><channel><title>Podcast</title>$items</channel></rss>"
            poll(both)
            fun episodes() = db.query("SELECT guid, id, audio_url FROM episode").associateBy { it["guid"] }
            val rows = episodes()
            assertEquals(original, rows.getValue("renamed")["id"])
            assertEquals("https://podcast.test/a", rows.getValue("renamed")["audio_url"])
            assertNotEquals(original, rows.getValue("g1")["id"])
            assertEquals("https://podcast.test/b", rows.getValue("g1")["audio_url"])
            assertTrue(db.loadState().episodeStates.getValue(original).starred)
            poll(both)
            assertEquals(rows, episodes())
        }
    }
    @Test fun `ambiguous guid changes remain separate`() = device { db, library, network ->
        network.body = xml(extra = "<item><guid>g2</guid><title>Episode</title><pubDate>2026-11-09T00:00:00Z</pubDate><enclosure url='https://podcast.test/a'/></item>")
        val sub = library.subscribe(feedUrl)
        network.body = xml(guid = "new")
        db.feedsDue()
        library.refreshSubscription(sub.id)
        assertEquals(3, db.query("SELECT * FROM episode").size)
    }
    @Test fun `audio replacement resets Chapter cache without losing identity`() = device { db, library, network ->
        val sub = library.subscribe(feedUrl)
        val id = db.query("SELECT id FROM episode").single()["id"]
        db.execute("UPDATE episode SET chapters_fetched_at = 50")
        network.body = xml(duration = "131")
        db.feedsDue()
        library.refreshSubscription(sub.id)
        val row = db.query("SELECT * FROM episode").single()
        assertEquals(id, row["id"])
        assertNotNull(row["audio_updated_at"])
        assertNull(row["chapters_fetched_at"])
    }
    @Test fun `refresh sends validators and accepts 304 without replacing metadata`() = device { db, library, network ->
        val sub = library.subscribe(feedUrl)
        val before = db.query("SELECT * FROM episode")
        network.status = 304
        db.feedsDue()
        library.refreshSubscription(sub.id)
        assertEquals("etag-v1", network.requests.last().second["If-None-Match"])
        assertEquals("yesterday", network.requests.last().second["If-Modified-Since"])
        assertEquals(before, db.query("SELECT * FROM episode"))
        assertEquals(0L, db.query("SELECT * FROM feed_state").single()["failures"])
    }
    @Test fun `failed feeds back off while other Subscriptions refresh`() = device { db, library, network ->
        val sub = library.subscribe(feedUrl)
        network.status = 503
        db.feedsDue()
        assertFails { library.refreshSubscription(sub.id) }
        val requests = network.requests.size
        library.refresh()
        assertEquals(requests, network.requests.size)
        assertEquals(1L, db.query("SELECT * FROM feed_state").single()["failures"])
        assertEquals(DeviceLibrary.PollMillis, FeedPolling.backoffMillis(1))
        assertEquals(2 * DeviceLibrary.PollMillis, FeedPolling.backoffMillis(2))
        assertEquals(86_400_000L, FeedPolling.backoffMillis(50))
    }
    @Test fun `manual refresh checks only due feeds and reports when the others were checked`() = device { db, library, network ->
        val backedOff = library.subscribe(feedUrl)
        val updated = library.subscribe("https://podcast.test/updated")
        val unchanged = library.subscribe("https://podcast.test/unchanged")
        val recent = library.subscribe("https://podcast.test/recent")
        val archived = library.subscribe("https://podcast.test/archived")
        library.unsubscribe(archived.id)
        db.execute("UPDATE feed_state SET checked_at = checked_at - ? WHERE subscription_id = ?", listOf(DeviceLibrary.PollMillis, backedOff.id))
        network.statusByUrl[backedOff.feedUrl] = 503
        assertFailsWith<PublisherRefreshFailed> { library.refreshSubscription(backedOff.id) }
        network.requests.clear()
        network.statusByUrl[unchanged.feedUrl] = 304
        db.execute("UPDATE feed_state SET checked_at = checked_at - ? WHERE subscription_id IN (?, ?)",
            listOf(DeviceLibrary.PollMillis, updated.id, unchanged.id))
        network.body = xml(extra = "<item><guid>new</guid><pubDate>2026-11-10T00:00:00Z</pubDate><enclosure url='https://podcast.test/new'/></item>")
        val summary = library.refreshAllFeeds()
        // The backed-off feed and the one just checked wait: no manual bypass.
        assertEquals(setOf(updated.feedUrl, unchanged.feedUrl), network.requests.map { it.first }.toSet())
        assertEquals(RefreshSummary(2, 1, 1, 0, summary.skipped), summary)
        assertEquals(setOf(SkippedFeed(backedOff.id, 1_800_000_000_000), SkippedFeed(recent.id, 1_800_000_000_000)), summary.skipped.toSet())
        assertTrue(network.requests.all { it.second["If-None-Match"] == "etag-v1" })
        assertEquals(2, db.podcastEpisodes(updated.id).size)
        assertEquals(1, db.podcastEpisodes(unchanged.id).size)
        assertEquals(1L, db.query("SELECT failures FROM feed_state WHERE subscription_id = ?", listOf(backedOff.id)).single()["failures"])

        network.requests.clear()
        assertEquals(RefreshSummary(0, 0, 0, 0, listOf(SkippedFeed(updated.id, 1_800_000_000_000))), library.refreshSubscription(updated.id))
        db.record(Change.SetFeedRefreshInterval(1440), 0)
        db.execute("UPDATE feed_state SET checked_at = checked_at - ?", listOf(2 * DeviceLibrary.PollMillis))
        assertEquals(RefreshSummary(0, 0, 0, 0, listOf(SkippedFeed(updated.id, 1_800_000_000_000 - 2 * DeviceLibrary.PollMillis))), library.refreshSubscription(updated.id))
        assertTrue(network.requests.isEmpty())
    }
    @Test fun `manual refresh skips an empty library and refuses an unsubscribed podcast`() = device { _, library, network ->
        val archived = library.subscribe(feedUrl)
        library.unsubscribe(archived.id)
        network.requests.clear()
        assertEquals(RefreshSummary(0, 0, 0, 0), library.refreshAllFeeds())
        assertFailsWith<SubscriptionNotFound> { library.refreshSubscription(archived.id) }
        assertTrue(network.requests.isEmpty())
    }
    @Test fun `new Episodes trigger readers and existing All New planning`() = device { db, library, network ->
        val sub = library.subscribe(feedUrl)
        val device = db.installation().id
        db.record(Change.SetDownloadRule(DownloadRule(sub.id, device, DownloadMode.AllNew, null)), 0)
        var invalidations = 0
        db.onChanged = { invalidations++ }
        network.body = xml(extra = "<item><guid>new</guid><pubDate>2026-11-10T00:00:00Z</pubDate><enclosure url='https://podcast.test/new'/></item>")
        db.feedsDue()
        library.refreshSubscription(sub.id)
        assertEquals(1, invalidations)
        assertEquals(2, db.downloadPlan(device, 1_800_000_000_000).fetch.size)
    }
    @Test fun `a failed Chapters lookup is retried instead of remembered as none`() = device { db, library, network ->
        library.subscribe(feedUrl)
        val id = db.query("SELECT id FROM episode").single()["id"] as String
        network.status = 503
        // Not an answer: playback asks again at the next play.
        assertFailsWith<java.io.IOException> { library.chapters(id) }
        assertNull(db.query("SELECT chapters_fetched_at FROM episode").single()["chapters_fetched_at"])
        network.status = 200
        network.body = """{"chapters":[{"startTime":0,"title":"First"}]}"""
        assertEquals(listOf("First"), library.chapters(id).map { it.title })
    }
    @Test fun `Chapters come directly from podcast JSON and are cached`() = device { db, library, network ->
        library.subscribe(feedUrl)
        val id = db.query("SELECT id FROM episode").single()["id"] as String
        network.body = """{"chapters":[{"startTime":20,"title":"Second","img":"https://test/art"},{"startTime":5,"toc":false},{"startTime":-1,"url":"https://test/link"}]}"""
        val chapters = library.chapters(id)
        assertEquals(listOf(0.0, 20.0), chapters.map { it.start })
        assertEquals(Artwork("https://test/art"), chapters.last().artwork)
        // The feed has no picture for it, so the audio was asked for its cover too.
        assertEquals(listOf("https://podcast.test/chapters", "https://podcast.test/a"), network.requests.takeLast(2).map { it.first })
        val requests = network.requests.size
        assertEquals(chapters, library.chapters(id))
        assertEquals(requests, network.requests.size)
        assertNull(library.audioFallback(id))
        assertEquals("https://publisher/art", library.artwork("https://publisher/art", 128))
    }
    @Test fun `OPML imports deduplicate nested outlines and report partial results`() = device { _, library, network ->
        library.subscribe(feedUrl)
        network.status = 500
        val summary = library.importOpml("""<opml><body><outline text="Group"><outline xmlUrl="$feedUrl"/><outline xmlUrl="https://test/fail"/><outline xmlUrl="$feedUrl"/></outline></body></opml>""")
        assertEquals(0, summary.added)
        assertEquals(1, summary.alreadySubscribed)
        assertEquals("https://test/fail", summary.failed.single().feedUrl)
        assertEquals(listOf(feedUrl), Opml.parse(library.exportOpml()))
        assertFails { library.importOpml("<broken>") }
    }
    @Test fun `pollFeeds fetches multiple due feeds with bounded concurrency and serializes DB writes`() {
        LocalDatabase(":memory:", standalone = true).use { db ->
            db.ensureState()
            val active = java.util.concurrent.atomic.AtomicInteger(0)
            val maxConcurrent = java.util.concurrent.atomic.AtomicInteger(0)
            val barrier = java.util.concurrent.CountDownLatch(3)
            var now = 1_800_000_000_000L
            val library = DeviceLibrary(db, PublisherTransport { url, _ ->
                if (now > 1_800_000_000_000L) {
                    val cur = active.incrementAndGet()
                    maxConcurrent.accumulateAndGet(cur, ::maxOf)
                    barrier.countDown()
                    barrier.await(2, java.util.concurrent.TimeUnit.SECONDS)
                    active.decrementAndGet()
                }
                PublisherResponse(200, xml(guid = "g-${url.substringAfterLast('/')}", audio = "$url/audio.mp3"), "etag-$url", null)
            }) { now }
            val subs = (1..8).map { i -> library.subscribe("https://podcast.test/feed-$i") }
            now += DeviceLibrary.PollMillis + 1_000L
            val summary = library.refreshAllFeeds()
            assertEquals(8, summary.checked)
            assertEquals(8, summary.updated)
            assertEquals(0, summary.failed)
            assertTrue(maxConcurrent.get() in 2..3, "Expected bounded concurrency in 2..3, saw ${maxConcurrent.get()}")
            assertEquals(8, subs.sumOf { db.podcastEpisodes(it.id).size })
        }
    }

    @Test fun `Refresh All includes the result of an in-flight scheduled check`() =
        assertRefreshAllJoinsScheduledCheck()

    @Test fun `Refresh All joins an in-flight check after increasing the interval`() =
        assertRefreshAllJoinsScheduledCheck(newInterval = 60)

    private fun assertRefreshAllJoinsScheduledCheck(newInterval: Long? = null) {
        LocalDatabase(":memory:", standalone = true).use { db ->
            db.ensureState()
            var now = 1_800_000_000_000L
            val fetchStarted = CountDownLatch(1)
            val releaseFetch = CountDownLatch(1)
            val refreshAllScanned = CountDownLatch(1)
            val refreshAllThread = AtomicReference<Thread>()
            val requests = AtomicInteger(0)
            val library = DeviceLibrary(db, PublisherTransport { _, _ ->
                if (requests.incrementAndGet() == 1) {
                    PublisherResponse(200, xml(), "etag-v1", null)
                } else {
                    fetchStarted.countDown()
                    check(releaseFetch.await(5, SECONDS))
                    PublisherResponse(304, "", null, null)
                }
            }) {
                if (Thread.currentThread() === refreshAllThread.get()) refreshAllScanned.countDown()
                now
            }
            db.record(Change.SetFeedRefreshInterval(30), now)
            library.subscribe(feedUrl)
            now += 31 * 60_000L

            val executor = Executors.newFixedThreadPool(2)
            try {
                val scheduled = executor.submit { library.refresh() }
                assertTrue(fetchStarted.await(5, SECONDS))
                newInterval?.let { db.record(Change.SetFeedRefreshInterval(it), now) }
                val manual = executor.submit<RefreshSummary> {
                    refreshAllThread.set(Thread.currentThread())
                    library.refreshAllFeeds()
                }
                // The manual pass holds the feed lock while reading the clock, before it joins the check.
                assertTrue(refreshAllScanned.await(5, SECONDS))
                releaseFetch.countDown()

                assertEquals(RefreshSummary(1, 0, 1, 0), manual.get(5, SECONDS))
                scheduled.get(5, SECONDS)
                assertEquals(2, requests.get())
            } finally {
                releaseFetch.countDown()
                executor.shutdownNow()
            }
        }
    }

    @Test fun `overlapping refreshes deduplicate in-flight requests on same library`() {
        LocalDatabase(":memory:", standalone = true).use { db ->
            db.ensureState()
            var now = 1_800_000_000_000L
            val fetchStarted = java.util.concurrent.CountDownLatch(1)
            val releaseFetch = java.util.concurrent.CountDownLatch(1)
            val refreshCalls = java.util.concurrent.atomic.AtomicInteger(0)
            val library = DeviceLibrary(db, PublisherTransport { _, _ ->
                if (now > 1_800_000_000_000L) {
                    refreshCalls.incrementAndGet()
                    fetchStarted.countDown()
                    releaseFetch.await(3, java.util.concurrent.TimeUnit.SECONDS)
                }
                PublisherResponse(200, xml(guid = "g-latest"), "etag-latest", "today")
            }) { now }

            val sub = library.subscribe(feedUrl)
            now += DeviceLibrary.PollMillis + 1_000L

            val executor = java.util.concurrent.Executors.newFixedThreadPool(2)
            try {
                val bulkFuture = executor.submit(java.util.concurrent.Callable { library.refreshAllFeeds() })
                assertTrue(fetchStarted.await(2, java.util.concurrent.TimeUnit.SECONDS))
                val manualFuture = executor.submit(java.util.concurrent.Callable { library.refreshSubscription(sub.id) })
                // Give manualFuture a moment to attach to the in-flight request
                Thread.sleep(50)
                releaseFetch.countDown()

                val bulk = bulkFuture.get(3, java.util.concurrent.TimeUnit.SECONDS)
                val manual = manualFuture.get(3, java.util.concurrent.TimeUnit.SECONDS)
                assertEquals(1, refreshCalls.get())
                assertEquals(1, bulk.updated)
                assertEquals(1, manual.updated)
                assertEquals("etag-latest", db.query("SELECT etag FROM feed_state WHERE subscription_id = ?", listOf(sub.id)).single()["etag"])
            } finally {
                executor.shutdownNow()
            }
        }
    }

    @Test fun `stale concurrent refresh response or failure never overwrites newer committed refresh`() {
        val path = Files.createTempFile("device-library-race-", ".sqlite")
        try {
            LocalDatabase(path.toString(), standalone = true).use { db1 ->
                db1.ensureState()
                var now = 1_800_000_000_000L
                val slowStarted = java.util.concurrent.CountDownLatch(1)
                val releaseSlow = java.util.concurrent.CountDownLatch(1)
                var slowResponse = PublisherResponse(200, xml(guid = "g-stale"), "etag-stale", "old")
                val lib1 = DeviceLibrary(db1, PublisherTransport { _, _ ->
                    if (now > 1_800_000_000_000L) {
                        slowStarted.countDown()
                        releaseSlow.await(3, java.util.concurrent.TimeUnit.SECONDS)
                        slowResponse
                    } else {
                        PublisherResponse(200, xml(guid = "g-init"), "etag-v1", "t0")
                    }
                }) { now }

                val sub = lib1.subscribe(feedUrl)
                now += DeviceLibrary.PollMillis + 1_000L

                val executor = java.util.concurrent.Executors.newSingleThreadExecutor()
                try {
                    // 1. Start slow refresh on lib1, then finish a newer refresh on lib2 before lib1 commits stale 200.
                    val slowFuture = executor.submit(java.util.concurrent.Callable { lib1.refreshAllFeeds() })
                    assertTrue(slowStarted.await(2, java.util.concurrent.TimeUnit.SECONDS))

                    LocalDatabase(path.toString(), standalone = true).use { db2 ->
                        val lib2 = DeviceLibrary(db2, PublisherTransport { _, _ ->
                            PublisherResponse(200, xml(guid = "g-newer"), "etag-newer", "t1")
                        }) { now + 500L }
                        assertEquals(1, lib2.refreshSubscription(sub.id).updated)
                    }

                    releaseSlow.countDown()
                    val staleSummary = slowFuture.get(3, java.util.concurrent.TimeUnit.SECONDS)
                    assertEquals(0, staleSummary.updated)
                    val rowAfter200 = db1.query("SELECT * FROM feed_state WHERE subscription_id = ?", listOf(sub.id)).single()
                    assertEquals("etag-newer", rowAfter200["etag"])
                    assertEquals(0L, rowAfter200["failures"])
                    assertEquals("g-newer", db1.query("SELECT guid FROM episode WHERE subscription_id = ?", listOf(sub.id)).single()["guid"])

                    // 2. Now race a slow 503 failure on lib1 against a newer success on lib2.
                    now += DeviceLibrary.PollMillis + 2_000L
                    val failStarted = java.util.concurrent.CountDownLatch(1)
                    val releaseFail = java.util.concurrent.CountDownLatch(1)
                    val lib1Fail = DeviceLibrary(db1, PublisherTransport { _, _ ->
                        failStarted.countDown()
                        releaseFail.await(3, java.util.concurrent.TimeUnit.SECONDS)
                        PublisherResponse(503, "")
                    }) { now }
                    val failFuture = executor.submit(java.util.concurrent.Callable { lib1Fail.refreshAllFeeds() })
                    assertTrue(failStarted.await(2, java.util.concurrent.TimeUnit.SECONDS))

                    LocalDatabase(path.toString(), standalone = true).use { db2 ->
                        val lib2 = DeviceLibrary(db2, PublisherTransport { _, _ ->
                            PublisherResponse(200, xml(guid = "g-newest"), "etag-newest", "t2")
                        }) { now + 500L }
                        assertEquals(1, lib2.refreshSubscription(sub.id).updated)
                    }

                    releaseFail.countDown()
                    val staleFailSummary = failFuture.get(3, java.util.concurrent.TimeUnit.SECONDS)
                    assertEquals(0, staleFailSummary.failed)
                    val rowAfter503 = db1.query("SELECT * FROM feed_state WHERE subscription_id = ?", listOf(sub.id)).single()
                    assertEquals("etag-newest", rowAfter503["etag"])
                    assertEquals(0L, rowAfter503["failures"])
                    assertNull(rowAfter503["last_error"])
                } finally {
                    executor.shutdownNow()
                }
            }
        } finally {
            Files.deleteIfExists(path)
            Files.deleteIfExists(Path.of("$path-wal"))
            Files.deleteIfExists(Path.of("$path-shm"))
        }
    }

    @Test fun `local edits listening and concrete intentions survive restart with no outbox`() {
        val path = Files.createTempFile("device-library", ".sqlite")
        try {
            lateinit var expected: State
            LocalDatabase(path.toString(), standalone = true).use { db ->
                db.ensureState()
                val library = DeviceLibrary(db, FeedNetwork())
                val sub = library.subscribe(feedUrl)
                val episode = db.query("SELECT id FROM episode").single()["id"] as String
                db.recordAll(listOf(Change.AddEntry("default", episode, Placement.Last),
                    Change.ReportPosition("default", episode, 25.0, 100, listOf(ListeningAmount("2026-11-09", sub.id, 15.0))),
                    Change.MarkPlayed(episode, PlayedSource.Playback("default")), Change.MarkSubscriptionPlayed(sub.id)), 100)
                expected = db.loadState()
                assertEquals(1, expected.playlists.single().history.size)
                assertEquals(1, expected.playlists.single().timeline.size)
                assertEquals(15.0, expected.listeningLog!!["2026-11-09"]!![sub.id])
                assertTrue(db.outbox().isEmpty())
                assertEquals(4, db.query("SELECT * FROM local_operation").size)
            }
            LocalDatabase(path.toString(), standalone = true).use { db ->
                assertEquals(expected, db.loadState())
                assertTrue(db.outbox().isEmpty())
            }
        } finally { Files.deleteIfExists(path) }
    }
}
