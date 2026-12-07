package app.podlist.data

import app.podlist.domain.*
import java.io.IOException
import java.nio.file.Files
import java.nio.file.Path
import kotlinx.serialization.json.*
import org.junit.jupiter.api.Test
import kotlin.test.*

class SyncVectorTest {
    @Test fun sharedSyncEngineSteps() {
        val file = Path.of(System.getProperty("podlist.protocol"), "sync-engine.json")
        val steps = ProtocolJson.parseToJsonElement(Files.readString(file)).jsonObject.getValue("steps").jsonArray
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.setMeta("deviceId", "device")
            db.setMeta("registered", "true")
            val requests = ArrayDeque<JsonElement>()
            fun record(input: JsonElement) {
                val op = ProtocolJson.decodeFromJsonElement<Operation>(input)
                db.record(op.change, op.recordedAt, op.id)
            }
            val client = SyncClient(db, SyncTransport { _, path, body ->
                val req = requests.removeFirst().jsonObject
                assertEquals(req.getValue("path").jsonPrimitive.content, path)
                req["sent"]?.let { assertEquals(it, ProtocolJson.parseToJsonElement(body!!).jsonObject.getValue("operations")) }
                req["during"]?.let(::record)
                req["failure"]?.jsonPrimitive?.content?.let {
                    if (it == "offline") throw IOException(it)
                    throw SyncCompatibilityFailure(it)
                }
                req.getValue("response").toString()
            })
            for (element in steps) {
                val step = element.jsonObject
                val action = step.getValue("action").jsonPrimitive.content
                if (action == "edit") {
                    db.setMeta("serverProtocolVersion", step.getValue("version").toString())
                    if (step.getValue("refused").jsonPrimitive.boolean) {
                        assertFailsWith<IllegalArgumentException> { record(step.getValue("operation")) }
                    } else record(step.getValue("operation"))
                } else {
                    requests.addAll(step.getValue("requests").jsonArray)
                    if (action == "retry") client.retry()
                    when (val failure = step.getValue("failure").jsonPrimitive.contentOrNull) {
                        null -> client.sync()
                        "offline" -> assertFailsWith<IOException> { client.sync() }
                        else -> assertEquals(failure, assertFailsWith<SyncCompatibilityFailure> { client.sync() }._tag)
                    }
                    assertTrue(requests.isEmpty())
                }
                val expected = step.getValue("expected").jsonObject
                assertEquals(ProtocolJson.decodeFromJsonElement<State>(expected.getValue("confirmed")), db.confirmedState() ?: State.initial())
                assertEquals(ProtocolJson.decodeFromJsonElement<State>(expected.getValue("local")), db.loadState())
                assertEquals(ProtocolJson.decodeFromJsonElement<List<Operation>>(expected.getValue("outbox")), db.outbox())
                assertEquals(expected.getValue("user").jsonPrimitive.long, db.getMeta("userCursor")?.toLong() ?: 0L)
                assertEquals(expected.getValue("library").jsonPrimitive.long, db.getMeta("catalogueCursor")?.toLong() ?: 0L)
            }
        }
    }
}
