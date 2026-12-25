package app.podlist.data

import app.podlist.domain.PlayChoices
import app.podlist.domain.ProtocolJson
import app.podlist.domain.SyncProtocol
import java.nio.file.Files
import java.nio.file.Path
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import uniffi.podlist_core_ffi.CoreLibrary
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
