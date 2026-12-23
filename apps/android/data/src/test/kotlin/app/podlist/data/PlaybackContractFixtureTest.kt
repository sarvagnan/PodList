package app.podlist.data

import java.nio.file.Files
import java.nio.file.Path
import java.util.concurrent.Callable
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.double
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.junit.jupiter.api.Timeout
import uniffi.podlist_core_ffi.CoreClockAnchor
import uniffi.podlist_core_ffi.CoreFailureReason
import uniffi.podlist_core_ffi.CoreLoadRequest
import uniffi.podlist_core_ffi.CorePlaybackAnswer
import uniffi.podlist_core_ffi.CorePlaybackContract
import uniffi.podlist_core_ffi.CorePlaybackEffect
import uniffi.podlist_core_ffi.CorePlaybackInput
import uniffi.podlist_core_ffi.CorePlaybackStatus
import uniffi.podlist_core_ffi.CorePrefetchDecision
import uniffi.podlist_core_ffi.CorePrefetchInput
import uniffi.podlist_core_ffi.CoreSleepRequest
import uniffi.podlist_core_ffi.CoreSleepStatus
import uniffi.podlist_core_ffi.CoreStreamFailure
import uniffi.podlist_core_ffi.CoreTransportEvent
import uniffi.podlist_core_ffi.CoreTransportTime

/** Every field must be there and every one must be read, so the names can't drift. */
private fun <T> JsonObject.read(vararg names: String, block: (JsonObject) -> T): T {
    assertEquals(names.toSet(), keys - "_tag", "fields of $this")
    return block(this)
}

private val JsonObject.tag get() = text("_tag")
private fun JsonObject.present(name: String): JsonElement? = getValue(name).takeUnless { it is JsonNull }
private fun JsonObject.text(name: String) = getValue(name).jsonPrimitive.also { assertTrue(it.isString) }.content
private fun JsonObject.number(name: String) = getValue(name).jsonPrimitive.double
private fun JsonObject.optionalNumber(name: String) = present(name)?.jsonPrimitive?.double
private fun JsonObject.flag(name: String) = getValue(name).jsonPrimitive.boolean
private fun JsonObject.count(name: String) = getValue(name).jsonPrimitive.content.toULong()
private fun JsonObject.child(name: String) = getValue(name).jsonObject

private fun time(json: JsonObject): CoreTransportTime = when (json.tag) {
    "Source" -> json.read("seconds") { CoreTransportTime.Source(it.number("seconds")) }
    "Output" -> json.read("seconds", "anchor") {
        CoreTransportTime.Output(
            it.number("seconds"),
            it.child("anchor").read("output", "source", "rate") { anchor ->
                CoreClockAnchor(anchor.number("output"), anchor.number("source"), anchor.number("rate"))
            },
        )
    }
    else -> error("Unknown time $json")
}

private fun reason(name: String) = when (name) {
    "network" -> CoreFailureReason.NETWORK
    "media" -> CoreFailureReason.MEDIA
    "output" -> CoreFailureReason.OUTPUT
    else -> error("Unknown reason $name")
}

private fun failure(json: JsonElement): CoreStreamFailure = when {
    json is JsonObject -> json.read("status") { CoreStreamFailure.Status(it.count("status").toUShort()) }
    json == JsonPrimitive("connection") -> CoreStreamFailure.Connection
    json == JsonPrimitive("truncated") -> CoreStreamFailure.Truncated
    else -> error("Unknown failure $json")
}

private fun event(json: JsonObject): CoreTransportEvent = when (json.tag) {
    "Buffering" -> json.read { CoreTransportEvent.Buffering }
    "State" -> json.read("position", "duration", "playing") {
        CoreTransportEvent.State(time(it.child("position")), it.optionalNumber("duration"), it.flag("playing"))
    }
    "Interrupted" -> json.read("failure", "retryAfterMillis") {
        CoreTransportEvent.Interrupted(
            failure(it.getValue("failure")),
            it.present("retryAfterMillis")?.jsonPrimitive?.content?.toULong(),
        )
    }
    "Recovered" -> json.read { CoreTransportEvent.Recovered }
    "Failed" -> json.read("reason", "position") {
        CoreTransportEvent.Failed(reason(it.text("reason")), it.present("position")?.let { at -> time(at.jsonObject) })
    }
    "Ended" -> json.read { CoreTransportEvent.Ended }
    else -> error("Unknown event $json")
}

private fun sleepRequest(json: JsonObject): CoreSleepRequest = when (json.tag) {
    "After" -> json.read("seconds") { CoreSleepRequest.After(it.number("seconds")) }
    "ChapterEnd" -> json.read("starts") {
        CoreSleepRequest.ChapterEnd(it.getValue("starts").jsonArray.map { start -> start.jsonPrimitive.double })
    }
    "EpisodeEnd" -> json.read { CoreSleepRequest.EpisodeEnd }
    else -> error("Unknown sleep $json")
}

private fun input(json: JsonObject): CorePlaybackInput = when (json.tag) {
    "Load" -> json.read("episodeId", "playlistId", "position", "speed", "duration", "playedThreshold", "play") {
        CorePlaybackInput.Load(
            CoreLoadRequest(
                it.text("episodeId"), it.text("playlistId"), it.number("position"), it.number("speed"),
                it.optionalNumber("duration"), it.optionalNumber("playedThreshold"), it.flag("play"),
            ),
        )
    }
    "Play" -> json.read { CorePlaybackInput.Play }
    "Pause" -> json.read { CorePlaybackInput.Pause }
    "Tick" -> json.read { CorePlaybackInput.Tick }
    "Flush" -> json.read { CorePlaybackInput.Flush }
    "MarkedUnplayed" -> json.read { CorePlaybackInput.MarkedUnplayed }
    "SetDetails" -> json.read("duration", "playedThreshold") {
        CorePlaybackInput.SetDetails(it.optionalNumber("duration"), it.optionalNumber("playedThreshold"))
    }
    "AdoptPosition" -> json.read("position") { CorePlaybackInput.AdoptPosition(it.number("position")) }
    "Stop" -> json.read { CorePlaybackInput.Stop }
    "Seek" -> json.read("position") { CorePlaybackInput.Seek(it.number("position")) }
    "SetSpeed" -> json.read("speed") { CorePlaybackInput.SetSpeed(it.number("speed")) }
    "SetSleep" -> json.read("sleep") {
        CorePlaybackInput.SetSleep(it.present("sleep")?.let { sleep -> sleepRequest(sleep.jsonObject) })
    }
    "Transport" -> json.read("command", "event") {
        CorePlaybackInput.Transport(it.count("command"), event(it.child("event")))
    }
    else -> error("Unknown input $json")
}

private fun effect(json: JsonObject): CorePlaybackEffect = when (json.tag) {
    "Load" -> json.read("command", "episodeId", "playlistId", "position", "speed", "play") {
        CorePlaybackEffect.Load(
            it.count("command"), it.text("episodeId"), it.text("playlistId"),
            it.number("position"), it.number("speed"), it.flag("play"),
        )
    }
    "Play" -> json.read("command") { CorePlaybackEffect.Play(it.count("command")) }
    "Pause" -> json.read("command") { CorePlaybackEffect.Pause(it.count("command")) }
    "Stop" -> json.read("command") { CorePlaybackEffect.Stop(it.count("command")) }
    "Seek" -> json.read("command", "position") { CorePlaybackEffect.Seek(it.count("command"), it.number("position")) }
    "SetSpeed" -> json.read("command", "speed") { CorePlaybackEffect.SetSpeed(it.count("command"), it.number("speed")) }
    "Retry" -> json.read("delayMillis") { CorePlaybackEffect.Retry(it.count("delayMillis")) }
    "ReportPosition" -> json.read("episodeId", "playlistId", "position", "listenedSeconds") {
        CorePlaybackEffect.ReportPosition(
            it.text("episodeId"), it.text("playlistId"), it.number("position"), it.number("listenedSeconds"),
        )
    }
    "RecordListening" -> json.read("episodeId", "playlistId", "listenedSeconds") {
        CorePlaybackEffect.RecordListening(it.text("episodeId"), it.text("playlistId"), it.number("listenedSeconds"))
    }
    "MarkPlayed" -> json.read("episodeId", "playlistId") {
        CorePlaybackEffect.MarkPlayed(it.text("episodeId"), it.text("playlistId"))
    }
    "Advance" -> json.read("episodeId", "playlistId") {
        CorePlaybackEffect.Advance(it.text("episodeId"), it.text("playlistId"))
    }
    else -> error("Unknown effect $json")
}

private fun sleepStatus(json: JsonObject): CoreSleepStatus = when (json.tag) {
    "Until" -> json.read("at") { CoreSleepStatus.Until(it.getValue("at").jsonPrimitive.long) }
    "ChapterEnd" -> json.read("position") { CoreSleepStatus.ChapterEnd(it.number("position")) }
    "EpisodeEnd" -> json.read { CoreSleepStatus.EpisodeEnd }
    else -> error("Unknown sleep status $json")
}

/** The fixture gives only the fields that matter to a step. */
private fun checkStatus(expected: JsonObject, status: CorePlaybackStatus, step: String) {
    for (name in expected.keys) {
        val (wanted, actual) = when (name) {
            "episodeId" -> expected.text(name) to status.episodeId
            "playlistId" -> expected.text(name) to status.playlistId
            "load" -> expected.count(name) to status.load
            "position" -> expected.number(name) to status.position
            "duration" -> expected.optionalNumber(name) to status.duration
            "speed" -> expected.number(name) to status.speed
            "playing" -> expected.flag(name) to status.playing
            "buffering" -> expected.flag(name) to status.buffering
            "finished" -> expected.flag(name) to status.finished
            "ended" -> expected.flag(name) to status.ended
            "failure" -> expected.present(name)?.let { reason(it.jsonPrimitive.content) } to status.failure
            "sleep" -> expected.present(name)?.let { sleepStatus(it.jsonObject) } to status.sleep
            else -> error("Unknown status field $name")
        }
        assertEquals<Any?>(wanted, actual, "$step $name")
    }
}

private fun load(episode: String, position: Double = 0.0, duration: Double? = 100.0) =
    CorePlaybackInput.Load(CoreLoadRequest(episode, "q", position, 1.0, duration, null, true))

private fun said(command: ULong, event: CoreTransportEvent) = CorePlaybackInput.Transport(command, event)

private fun state(command: ULong, seconds: Double, duration: Double? = 100.0) =
    said(command, CoreTransportEvent.State(CoreTransportTime.Source(seconds), duration, true))

/** The real Rust library, through the generated Kotlin. */
@Timeout(60)
class PlaybackContractFixtureTest {
    /** Also run by Rust, TypeScript and Swift. */
    @Test
    fun sharedFixture() {
        val path = Path.of(System.getProperty("podlist.repo"), "packages/core/tests/fixtures/playback-contract.json")
        val fixture = Json.parseToJsonElement(Files.readString(path)).jsonObject
        assertEquals(1, fixture.getValue("contractVersion").jsonPrimitive.int)
        val cases = fixture.getValue("cases").jsonArray.map(JsonElement::jsonObject)
        var steps = 0
        for (case in cases) CorePlaybackContract().use { contract ->
            case.getValue("steps").jsonArray.map(JsonElement::jsonObject).forEachIndexed { index, step ->
                val name = "${case.text("name")} [$index]"
                val at = step.getValue("at").jsonPrimitive.long
                if ("prefetch" in step) {
                    val decision = step.read("at", "prefetch", "decision") {
                        it.child("prefetch").read("bufferedTo", "skipOutro", "metered") { facts ->
                            contract.prefetch(
                                at,
                                CorePrefetchInput(facts.number("bufferedTo"), facts.number("skipOutro"), facts.flag("metered")),
                            )
                        }
                    }
                    assertEquals(CorePrefetchDecision.valueOf(step.text("decision").uppercase()), decision, name)
                } else {
                    assertEquals(setOf("at", "input", "effects"), step.keys - "status", name)
                    val answer = contract.apply(at, input(step.child("input")))
                    assertEquals(step.getValue("effects").jsonArray.map { effect(it.jsonObject) }, answer.effects, name)
                    assertEquals(answer.status, contract.status(), name)
                    if ("status" in step) {
                        val expected = step.present("status")?.jsonObject
                        if (expected == null) assertNull(answer.status, name)
                        else checkStatus(expected, checkNotNull(answer.status) { name }, name)
                    }
                }
                steps += 1
            }
        }
        println("Playback contract fixture: ${cases.size} cases, $steps steps")
        assertTrue(cases.size >= 34 && steps >= 301, "only ${cases.size} cases and $steps steps")
    }

    /** JSON can't carry these, but a player can say them. */
    @Test
    fun numbersThatAreNotNumbersChangeNothing() = CorePlaybackContract().use { contract ->
        contract.apply(0, load("a", 40.0))
        val before = contract.apply(1, state(1u, 40.0)).status
        val nothing = CorePlaybackAnswer(emptyList(), before)
        for (bad in listOf(Double.NaN, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY)) {
            assertEquals(nothing, contract.apply(2, CorePlaybackInput.Seek(bad)))
            assertEquals(nothing, contract.apply(2, CorePlaybackInput.SetSpeed(bad)))
            assertEquals(nothing, contract.apply(2, CorePlaybackInput.AdoptPosition(bad)))
            assertEquals(nothing, contract.apply(2, state(1u, bad)))
        }
        // Media3 gives C.TIME_UNSET for a duration it doesn't know.
        val unset = CoreTransportEvent.State(CoreTransportTime.Source(40.0), Long.MIN_VALUE / 1e6, true)
        assertEquals(before, contract.apply(2, said(1u, unset)).status)
        // A number that was never given can't shut out the real ones.
        assertEquals(nothing, contract.apply(2, said(ULong.MAX_VALUE, CoreTransportEvent.Ended)))
        assertEquals(41.0, contract.apply(1_001, state(1u, 41.0)).status?.position)
        val failed = CoreTransportEvent.Failed(CoreFailureReason.MEDIA, CoreTransportTime.Source(Double.NaN))
        val status = contract.apply(1_002, said(1u, failed)).status
        assertEquals(CoreFailureReason.MEDIA to 41.0, status?.failure to status?.position)
    }

    @Test
    fun contractsAreSeparateAndEndWhenClosed() {
        val (one, two) = CorePlaybackContract() to CorePlaybackContract()
        one.apply(0, load("a"))
        assertNull(two.status())
        assertEquals(CorePlaybackAnswer(emptyList(), null), two.apply(0, CorePlaybackInput.Play))
        one.close()
        assertFailsWith<IllegalStateException> { one.apply(0, CorePlaybackInput.Play) }
        assertEquals(1, two.apply(0, load("b")).effects.size)
        two.close()
    }

    @Test
    fun manyThreadsNeverShareANumberOrAdvanceTwice() = CorePlaybackContract().use { contract ->
        contract.apply(0, load("a"))
        contract.apply(0, state(1u, 0.0))
        val threads = Executors.newFixedThreadPool(8)
        fun together(work: (Int) -> List<CorePlaybackEffect>): List<CorePlaybackEffect> {
            val start = CountDownLatch(1)
            val running = (0 until 8).map { thread -> threads.submit(Callable { start.await(); work(thread) }) }
            start.countDown()
            return running.flatMap { it.get(30, TimeUnit.SECONDS) }
        }
        try {
            val seeks = together { thread ->
                (0 until 100).flatMap { contract.apply(1, CorePlaybackInput.Seek((thread + it) / 2.0)).effects }
            }.filterIsInstance<CorePlaybackEffect.Seek>()
            assertEquals((2uL..801uL).toList(), seeks.map { it.command }.sorted())

            // An end from before the last seek only starts the player again.
            val late = together { contract.apply(2, said(it.toULong() + 1u, CoreTransportEvent.Ended)).effects }
            assertTrue(late.isNotEmpty() && late.all { it is CorePlaybackEffect.Play }, "$late")
            val newest = contract.apply(3, CorePlaybackInput.Seek(90.0)).effects
                .filterIsInstance<CorePlaybackEffect.Seek>().single().command
            contract.apply(3, state(newest, 90.0))
            val ends = together { (0 until 50).flatMap { contract.apply(4, said(newest, CoreTransportEvent.Ended)).effects } }
            assertEquals(1, ends.count { it is CorePlaybackEffect.Advance })

            // A callback that loses the race against Stop finds nothing to change.
            contract.apply(5, load("b"))
            assertEquals(listOf(CorePlaybackEffect.Stop(newest + 2u)), contract.apply(6, CorePlaybackInput.Stop).effects)
            assertEquals(emptyList(), together { contract.apply(7, state(newest + 1u, 50.0)).effects })
            assertNull(contract.status())
        } finally {
            threads.shutdownNow()
        }
    }

    /** The smallest adapter that keeps its promises: one queue, and stores before it advances. */
    @Test
    fun anAdapterStoresPlayedBeforeItAdvances() = CorePlaybackContract().use { contract ->
        val serial = Executors.newSingleThreadExecutor()
        val store = Executors.newSingleThreadExecutor()
        val log = CopyOnWriteArrayList<String>()
        val advanced = CountDownLatch(1)
        fun send(at: Long, input: CorePlaybackInput) {
            serial.execute {
                for (effect in contract.apply(at, input).effects) when (effect) {
                    is CorePlaybackEffect.MarkPlayed -> store.submit {
                        Thread.sleep(50)
                        log += "stored ${effect.episodeId}"
                    }.get()
                    is CorePlaybackEffect.Load -> log += "load ${effect.episodeId} ${effect.command}"
                    is CorePlaybackEffect.Seek -> log += "seek ${effect.command}"
                    is CorePlaybackEffect.Play -> log += "play ${effect.command}"
                    is CorePlaybackEffect.Advance -> {
                        log += "advance ${effect.episodeId}"
                        send(at, load("b"))
                        advanced.countDown()
                    }
                    else -> Unit
                }
            }
        }
        try {
            // Without a duration Played is only known at the end, in the same answer as Advance.
            send(0, load("a", duration = null))
            send(100, state(1u, 0.0, null))
            send(200, CorePlaybackInput.Seek(50.0))
            send(210, CorePlaybackInput.Seek(100.0))
            // From before both seeks, so the player has to start again.
            send(220, said(1u, CoreTransportEvent.Ended))
            send(230, state(2u, 50.0, null))
            // One number, in the order they happened: the seek landed, then the audio ended.
            send(300, state(4u, 100.0, null))
            send(310, said(4u, CoreTransportEvent.Ended))
            send(320, said(4u, CoreTransportEvent.Ended))
            assertTrue(advanced.await(10, TimeUnit.SECONDS))
            serial.submit {}.get(10, TimeUnit.SECONDS)
            assertEquals(listOf("load a 1", "seek 2", "seek 3", "play 4", "stored a", "advance a", "load b 5"), log.toList())
            assertEquals("b" to 5uL, contract.status()?.let { it.episodeId to it.load })
        } finally {
            serial.shutdownNow()
            store.shutdownNow()
        }
    }
}
