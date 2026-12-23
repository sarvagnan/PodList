package app.podlist.data

import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.nio.file.Files
import java.nio.file.Path
import java.util.concurrent.CompletableFuture
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.jupiter.api.Timeout
import uniffi.podlist_core_ffi.CoreBrowserServer
import uniffi.podlist_core_ffi.CoreCancelToken
import uniffi.podlist_core_ffi.CoreEpisodeList
import uniffi.podlist_core_ffi.CoreFfiException
import uniffi.podlist_core_ffi.CoreLibrary
import uniffi.podlist_core_ffi.CoreListChange
import uniffi.podlist_core_ffi.CoreListSource
import uniffi.podlist_core_ffi.CoreListStage
import uniffi.podlist_core_ffi.CoreListUpdate
import uniffi.podlist_core_ffi.CoreReadFailure
import uniffi.podlist_core_ffi.CoreRowRange
import uniffi.podlist_core_ffi.CoreSearchIndexListener
import uniffi.podlist_core_ffi.CoreSearchIndexProgress
import uniffi.podlist_core_ffi.CoreSecretsStore
import uniffi.podlist_core_ffi.CoreSelection
import uniffi.podlist_core_ffi.CoreSyncEnd
import uniffi.podlist_core_ffi.CoreSyncListener
import uniffi.podlist_core_ffi.CoreSyncProgress
import uniffi.podlist_core_ffi.CoreSyncStep
import uniffi.podlist_core_ffi.coreListBlockSize

private const val Count = 700
private const val PageSize = 500

/** A protocol 12 server on 127.0.0.1. A search for [held] waits for [release]. */
private class LibraryServer(private val held: String?) : AutoCloseable {
    val credentials = CopyOnWriteArrayList<String?>()
    /** Where each catalogue page was asked for. */
    val pages = CopyOnWriteArrayList<Int>()
    val waiting = CountDownLatch(1)
    private val release = CountDownLatch(1)
    @Volatile var status = 200
    private val threads = Executors.newCachedThreadPool()
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
        executor = threads
        createContext("/") { exchange ->
            val body = exchange.requestBody.readBytes().decodeToString()
            val reply = reply(exchange.requestURI.path, exchange.requestURI.query, body, exchange.requestHeaders.getFirst("Authorization"))
            val code = if (reply == null) 404 else if (exchange.requestURI.path == "/api/reads/filter") status else 200
            val bytes = reply.orEmpty().toByteArray().takeIf { code == 200 } ?: ByteArray(0)
            exchange.sendResponseHeaders(code, if (bytes.isEmpty()) -1 else bytes.size.toLong())
            exchange.responseBody.use { it.write(bytes) }
        }
        start()
    }
    val origin = "http://127.0.0.1:${server.address.port}"

    private fun reply(path: String, query: String?, body: String, authorization: String?): String? = when (path) {
        "/api/devices" -> body
        "/api/sync/push" -> """{"cursor":2,"accepted":1}"""
        "/api/sync/pull" -> """{"cursor":2,"snapshot":null,"operations":[]}"""
        "/api/library/changes" -> {
            val since = query.orEmpty().removePrefix("since=").toInt()
            val end = minOf(Count, since + PageSize)
            pages += since
            """{"cursor":$end,"more":${end < Count},"subscriptions":[{"id":"pod","feedUrl":"https://example.test/feed",
            "websiteUrl":null,"title":"Podcast","author":null,"description":null,"artwork":null,"subscribedAt":1,"unsubscribedAt":null,
            "playedThreshold":null,"playbackSettings":{}}],"episodes":[${(since until end).joinToString {
            """{"id":"ep-$it","subscriptionId":"pod","guid":"$it","title":"Episode $it","description":"","published":${1_000_000 - it},
                "duration":null,"audioUrl":"https://example.test/a.mp3","websiteUrl":null,"artwork":null,"chapters":[],"audioUpdatedAt":null}"""
            }}]}"""
        }
        "/api/reads/filter" -> {
            credentials += authorization
            val asked = Json.parseToJsonElement(body).jsonObject
            val text = (asked["filter"] as? JsonObject)?.get("text")?.jsonPrimitive?.contentOrNull
            if (held != null && text == held) {
                waiting.countDown()
                release.await(40, TimeUnit.SECONDS)
            }
            val offset = asked.getValue("offset").jsonPrimitive.int
            val end = minOf(Count, offset + asked.getValue("pageSize").jsonPrimitive.int)
            """{"total":$Count,"offset":$offset,"continuation":null,"cursors":{"state":1,"library":$Count},"items":[${(offset until end).joinToString {
                """{"id":"ep-$it","subscriptionId":"pod","title":"Episode $it","podcast":"Podcast","published":${1_000_000 - it},
                    "duration":null,"artworkUrl":null,"played":${it == 1},"starred":false}"""
            }}]}"""
        }
        else -> null
    }

    override fun close() {
        release.countDown()
        server.stop(0)
        threads.shutdownNow()
    }
}

/** Only what the test put there. Browsing may read it and nothing else. */
private class Secrets(private val sessions: Map<String, String>) : CoreSecretsStore {
    override fun read(account: String) = sessions[account]
    override fun write(account: String, secret: String) = throw CoreFfiException.Message("read only")
    override fun delete(account: String) = throw CoreFfiException.Message("read only")
}

private class Phone(token: String? = null, held: String? = null) : AutoCloseable {
    private val directory: Path = Files.createTempDirectory("podlist-rust-browser")
    val server = LibraryServer(held)
    private val secrets = token?.let { mapOf(server.origin to """{"token":"$it","serverId":"test"}""") }.orEmpty()
    private val address = CoreBrowserServer(server.origin, "PodList test", true)
    var library = openLibrary()
        private set
    var browser = library.browser(address)
        private set

    private fun openLibrary() = CoreLibrary.open(directory.resolve("podlist.sqlite").toString(), Secrets(secrets))

    /** As a new process would find it. */
    fun restart() {
        browser.close()
        library.close()
        library = openLibrary()
        browser = library.browser(address)
    }

    fun open(query: String) = browser.open(CoreEpisodeList.Search(query), 0uL, CoreListSource.AUTOMATIC)

    /** Send every request, and return the last update. */
    fun settle(first: CoreListUpdate): CoreListUpdate {
        var last = first
        val requests = ArrayDeque(first.requests)
        while (requests.isNotEmpty()) {
            last = browser.apply(browser.load(requests.removeLast()), 0uL)
            requests += last.requests
        }
        return last
    }

    fun star(id: String) =
        library.recordEditJson("android", """{"_tag":"SetStar","episodeId":"$id","starred":true}""", 5, false)
    fun sync() = library.syncServerAs(server.origin, "Android", "android", "PodList test", true)
    fun syncInPages(listener: Pages = Pages()) = library.syncInPages(address, "Android", "android", listener.cancel, listener)

    override fun close() {
        browser.close()
        library.close()
        server.close()
        directory.toFile().deleteRecursively()
    }
}

private class Steps(private val stopAfter: Int = Int.MAX_VALUE) : CoreSearchIndexListener {
    val cancel = CoreCancelToken()
    val waiting = mutableListOf<ULong>()
    override fun progressed(progress: CoreSearchIndexProgress) {
        waiting += progress.waiting
        if (waiting.size == stopAfter) cancel.cancel()
    }
}

/** [onPage] runs inside the sync, after each page is saved. */
private class Pages(private val onPage: Pages.(CoreSyncProgress) -> Unit = {}) : CoreSyncListener {
    val cancel = CoreCancelToken()
    override fun progressed(progress: CoreSyncProgress) {
        if (progress.step == CoreSyncStep.CATALOGUE) onPage(progress)
    }
}

@Timeout(60)
class RustBrowserTest {
    @Test fun `the server's list hands over to this Device's own without moving`() = Phone("secret-a").use { phone ->
        val shown = phone.settle(phone.open(""))
        assertEquals(CoreListStage.SERVER, shown.list.stage)
        assertEquals(CoreListChange.REPLACED, shown.change)
        assertEquals(Count.toULong(), shown.list.total)
        assertTrue(shown.list.importing)
        assertEquals("ep-0", shown.blocks.single().rows.first().id)
        phone.star("ep-1")
        val edited = phone.browser.want(1uL).blocks.single().rows[1]
        assertTrue(edited.played && edited.starred)

        assertEquals(1, phone.browser.want(400uL).requests.size)
        phone.sync()
        val done = phone.settle(phone.browser.refresh())
        assertEquals(CoreListStage.COMPLETE, done.list.stage)
        assertEquals(CoreListChange.KEPT, done.change)
        assertEquals(shown.list.generation, done.list.generation)
        assertEquals(listOf(400uL / coreListBlockSize() * coreListBlockSize()), done.blocks.map { it.offset })
        val picked = phone.browser.select(done.list.generation, listOf(CoreRowRange(600uL, 602uL)))
        assertEquals(listOf("ep-600", "ep-601"), assertIs<CoreSelection.Ready>(picked).episodeIds)
        assertEquals(setOf<String?>("Bearer secret-a"), phone.server.credentials.toSet())

        Phone().use { stranger ->
            stranger.settle(stranger.open(""))
            assertEquals(setOf<String?>(null), stranger.server.credentials.toSet())
        }
    }

    @Test fun `typing cancels the search before, and its late answer changes nothing`() = Phone(held = "p").use { phone ->
        val first = phone.open("p").requests.single()
        val slow = CompletableFuture.supplyAsync { phone.browser.load(first) }
        assertTrue(phone.server.waiting.await(20, TimeUnit.SECONDS))
        phone.star("ep-2")
        val shown = phone.settle(phone.open("po"))
        assertTrue(first.isCancelled())
        // Free although the server still hasn't answered.
        val late = phone.browser.apply(slow.get(5, TimeUnit.SECONDS), 0uL)
        assertEquals(CoreListChange.STALE, late.change)
        assertEquals(shown.list, late.list)
        assertTrue(shown.blocks.single().rows[2].starred)

        val old = phone.browser.load(phone.open("a").requests.single())
        val new = phone.browser.load(phone.open("ab").requests.single())
        assertEquals(CoreListChange.REPLACED, phone.browser.apply(new, 0uL).change)
        assertEquals(CoreListChange.STALE, phone.browser.apply(old, 0uL).change)
    }

    @Test fun `a failure keeps the rows and can be retried`() = Phone().use { phone ->
        val shown = phone.settle(phone.open(""))
        for ((status, failure) in listOf(401 to CoreReadFailure.PairingRequired, 503 to CoreReadFailure.Refused(503u.toUShort()))) {
            phone.server.status = status
            val failed = phone.settle(phone.browser.want(300uL))
            assertEquals(failure, failed.failure)
            assertEquals(shown.list, failed.list)
        }
        phone.server.status = 200
        val retried = phone.settle(phone.browser.want(300uL))
        assertNull(retried.failure)
        assertEquals("ep-256", retried.blocks.single().rows.first().id)
        val page = phone.browser.want(600uL).requests.single()
        phone.browser.unwant(600uL)
        assertTrue(page.isCancelled())
    }

    @Test fun `an import can be searched from its first page, stopped, and continued after a restart`() = Phone().use { phone ->
        val seen = CopyOnWriteArrayList<Any>()
        val stopped = phone.syncInPages(Pages { progress ->
            seen += progress
            val here = phone.browser.open(CoreEpisodeList.Search("episode 499"), 0uL, CoreListSource.DEVICE)
            seen += phone.settle(here).list.total
            // The rest is found on the server, whose rows are shown until this Device has them all.
            seen += phone.settle(phone.open("episode 699")).list.stage
            cancel.cancel()
        })
        assertEquals(CoreSyncEnd.Cancelled, stopped)
        val first = CoreSyncProgress(CoreSyncStep.CATALOGUE, PageSize.toULong(), PageSize.toULong())
        assertEquals(listOf(first, 1uL, CoreListStage.SERVER), seen.toList())

        phone.restart()
        assertEquals(CoreSearchIndexProgress(PageSize.toULong(), PageSize.toULong(), false), phone.library.searchIndexProgress())
        val shown = phone.settle(phone.open(""))
        assertEquals(CoreListStage.SERVER, shown.list.stage)
        assertEquals(CoreSyncEnd.Complete, phone.syncInPages())
        // It goes on after the page it has. The next one was also read ahead before it stopped.
        val pages = phone.server.pages.toList()
        assertEquals(0, pages.first())
        assertEquals(setOf(PageSize), pages.drop(1).toSet())
        val done = phone.settle(phone.browser.refresh())
        assertEquals(CoreListStage.COMPLETE, done.list.stage)
        assertEquals(CoreListChange.KEPT, done.change)
        assertEquals(shown.list.generation, done.list.generation)
    }

    @Test fun `indexing reports progress, stops when asked and goes on after a restart`() = Phone().use { phone ->
        assertEquals(CoreSyncEnd.Complete, phone.syncInPages())
        val all = Count.toULong()
        assertEquals(CoreSearchIndexProgress(all, all, true), phone.library.searchIndexProgress())
        val some = Steps(stopAfter = 1)
        val left = phone.library.indexSearch(some.cancel, some).waiting
        assertEquals(listOf(left), some.waiting)
        assertTrue(left > 0uL && left < all)
        phone.restart()
        assertEquals(left, phone.library.searchIndexProgress().waiting)
        assertEquals(1uL, phone.settle(phone.open("episode 699")).list.total)
        val rest = Steps()
        assertEquals(0uL, phone.library.indexSearch(rest.cancel, rest).waiting)
        assertEquals(0uL, rest.waiting.last())
        assertEquals(rest.waiting.sortedDescending(), rest.waiting)
    }
}
