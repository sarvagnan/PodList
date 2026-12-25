package app.podlist.data

import app.podlist.domain.PlayChoices
import app.podlist.domain.ProtocolJson
import app.podlist.domain.SyncProtocol
import java.nio.file.Files
import java.nio.file.Path
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.math.abs
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import uniffi.podlist_core_ffi.CoreLibrary
import uniffi.podlist_core_ffi.CorePlayingButton
import uniffi.podlist_core_ffi.CorePlayingEffect
import uniffi.podlist_core_ffi.CorePlayingEvent
import uniffi.podlist_core_ffi.CorePlayingHost
import uniffi.podlist_core_ffi.CorePlayingItem
import uniffi.podlist_core_ffi.CorePlayingRules
import uniffi.podlist_core_ffi.CorePlayingSleep
import uniffi.podlist_core_ffi.CorePlayingView
import uniffi.podlist_core_ffi.CoreSecretsStore
import uniffi.podlist_core_ffi.coreFoldMentions
import uniffi.podlist_core_ffi.coreIsFinished
import uniffi.podlist_core_ffi.coreParseOpmlBytesJson
import uniffi.podlist_core_ffi.corePlainShowNotes
import uniffi.podlist_core_ffi.coreProtocolVersion
import uniffi.podlist_core_ffi.coreRequiredProtocolVersion
import uniffi.podlist_core_ffi.coreWriteOpmlXml
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

private class InMemoryCoreSecretsStore : CoreSecretsStore {
    private val map = LinkedHashMap<String, String>()

    override fun read(account: String): String? = map[account]

    override fun write(account: String, secret: String) {
        map[account] = secret
    }

    override fun delete(account: String) {
        map.remove(account)
    }
}

class RustCoreBridgeTest {
    @Test
    fun pureDomainFunctionsMatchRustCoreContract() {
        assertEquals(SyncProtocol.Version.toLong(), coreProtocolVersion())
        assertEquals(12L, coreRequiredProtocolVersion(listOf("SetAudioSettings")))
        assertEquals(SyncProtocol.LegacyVersion.toLong(), coreRequiredProtocolVersion(emptyList()))
        assertEquals(SyncProtocol.Version.toLong() + 1L, coreRequiredProtocolVersion(listOf("UnknownFutureOp")))

        assertEquals("cafe resume", coreFoldMentions("Café Résumé"))
        assertEquals("cafe resume", Mentions.fold("Café Résumé"))
        assertEquals("ab", Mentions.fold("a\u0000b"))

        assertTrue(coreIsFinished(580.0, 600.0, 30.0))
        assertFalse(coreIsFinished(120.0, 600.0, 30.0))

        assertEquals("Hello world", corePlainShowNotes("<p>Hello <b>world</b></p>"))
    }

    @Test
    fun playChoicesMatchTheSharedFixture() {
        val file = Json.parseToJsonElement(Files.readString(Path.of(System.getProperty("podlist.protocol"), "play-choices.json"))).jsonObject
        for (case in file.getValue("cases").jsonArray.map { it.jsonObject }) {
            val expected = case.getValue("expected").jsonObject
            fun choices(value: kotlinx.serialization.json.JsonElement) =
                if (value is JsonNull) null else ProtocolJson.decodeFromJsonElement<PlayChoices>(value)
            val settled = PlayChoices.settle(choices(case.getValue("shared")), choices(case.getValue("own"))!!)
            assertEquals(choices(expected.getValue("carry")), settled.carry)
            assertEquals(choices(expected.getValue("now")), settled.now)
            assertEquals(expected.getValue("replaced").jsonArray.size, settled.replaced.size)
        }
    }

    @Test
    fun playingDeviceMatchesTheSharedFixture() {
        val file = Json.parseToJsonElement(Files.readString(Path.of(System.getProperty("podlist.protocol"), "playing-device.json"))).jsonObject
        val device = file.getValue("device").jsonObject
        fun id(key: String) = device.getValue(key).jsonPrimitive.content
        val cases = file.getValue("cases").jsonArray.map { it.jsonObject }
        assertTrue(cases.isNotEmpty())
        for (case in cases) {
            CorePlayingRules(id("deviceId"), id("instance")).use { rules ->
                case.getValue("steps").jsonArray.map { it.jsonObject }.forEachIndexed { index, step ->
                    val input = JsonObject(step.filterKeys { it == "event" || it == "news" })
                    val at = step.getValue("at").jsonPrimitive.long
                    val actual = Json.parseToJsonElement(rules.stepJson(at, input.toString())).jsonObject
                    fun check(key: String, actual: JsonElement, expected: JsonElement) =
                        assertTrue(same(actual, expected), "${case["name"]}, step $index, $key:\n$expected\n$actual")
                    for (key in listOf("effects", "requests")) check(key, actual.getValue(key), step.getValue(key))
                    val view = actual.getValue("view").jsonObject
                    for ((key, expected) in step["view"]?.jsonObject.orEmpty()) check(key, view.getValue(key), expected)
                }
            }
        }
    }

    /** Positions are the result of a calculation. */
    private fun same(a: JsonElement, b: JsonElement): Boolean = when {
        a is JsonObject && b is JsonObject -> a.keys == b.keys && a.all { (key, value) -> same(value, b.getValue(key)) }
        a is JsonArray && b is JsonArray -> a.size == b.size && a.zip(b).all { (a, b) -> same(a, b) }
        a is JsonPrimitive && b is JsonPrimitive && !a.isString && !b.isString -> {
            val (one, two) = a.doubleOrNull to b.doubleOrNull
            if (one != null && two != null) abs(one - two) < 1e-6 else a == b
        }
        else -> a == b
    }

    @Test
    fun aPressOnAStandaloneDeviceJustPlaysHere() {
        val effects = LinkedBlockingQueue<CorePlayingEffect>()
        val host = object : CorePlayingHost {
            override fun perform(effect: CorePlayingEffect) {
                effects.add(effect)
            }

            override fun show(view: CorePlayingView) = Unit

            override fun syncWanted() = Unit
        }
        CoreLibrary.openInMemory(InMemoryCoreSecretsStore()).use { library ->
            library.playing(null, "phone", host).use { playing ->
                val item = CorePlayingItem("e", null, 12.0, null, 1.5, CorePlayingSleep.After(60.0))
                playing.send(CorePlayingEvent.Press(CorePlayingButton.PlayEntry(item), canAsk = true, exact = false))
                assertEquals<CorePlayingEffect?>(CorePlayingEffect.Start(item, true), effects.poll(5, TimeUnit.SECONDS))
                assertFalse(playing.view().available)
                playing.stop()
            }
        }
    }

    @Test
    fun opmlRoundTripThroughRustCore() {
        val xml = coreWriteOpmlXml("""[{"title":"Hardcore History","feedUrl":"https://example.com/hh.xml"}]""")
        assertTrue(xml.contains("https://example.com/hh.xml"))

        val parsedJson = coreParseOpmlBytesJson(xml.toByteArray(Charsets.UTF_8))
        val entries = Json.parseToJsonElement(parsedJson).jsonArray
        assertEquals(1, entries.size)
        assertEquals("https://example.com/hh.xml", entries[0].jsonObject.getValue("feedUrl").jsonPrimitive.content)
    }

    @Test
    fun coreLibraryInMemoryEditsAndOpmlExportWorkViaUniFFI() {
        val secrets = InMemoryCoreSecretsStore()
        CoreLibrary.openInMemory(secrets).use { library ->
            val editJson = """{"_tag":"CreatePlaylist","playlistId":"pl_rust_android","name":"Morning Commute","clearOnPlayed":false}"""
            library.recordEditJson("android-test-device", editJson, 1_700_000_000_000L, true)

            val stateJson = library.loadStateJson()
            val state = Json.parseToJsonElement(stateJson).jsonObject
            val playlists = state.getValue("playlists").jsonArray
            val created = playlists.first { it.jsonObject.getValue("id").jsonPrimitive.content == "pl_rust_android" }.jsonObject
            assertEquals("Morning Commute", created.getValue("name").jsonPrimitive.content)

            val opml = library.exportOpmlXml()
            assertTrue(opml.contains("<opml"))
        }
    }
}
