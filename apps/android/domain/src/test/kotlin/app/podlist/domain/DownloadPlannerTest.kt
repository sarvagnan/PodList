package app.podlist.domain

import kotlin.test.*
import java.nio.file.Files
import java.nio.file.Path
import kotlinx.serialization.json.*
import org.junit.jupiter.api.Test

class DownloadPlannerTest {
    private fun episode(id: String, published: Long = 100, entry: Boolean = false, played: Boolean = false, starred: Boolean = false) = DownloadEpisode(id, "s", published, entry, played, starred)
    private fun rule(mode: DownloadMode, device: String = "phone", cap: Long? = null, since: Long? = 100) = DownloadRule("s", device, mode, cap, since)
    @Test fun sharedDownloadPlans() {
        val fixture = ProtocolJson.parseToJsonElement(Files.readString(Path.of(System.getProperty("podlist.protocol"), "downloads.json"))).jsonObject
        val entries = DownloadPlanner.activeEntries(ProtocolJson.decodeFromJsonElement(fixture.getValue("state")))
        val episodes = fixture.getValue("episodes").jsonArray.map { row ->
            val e = row.jsonObject
            val id = e.getValue("id").jsonPrimitive.content
            DownloadEpisode(id, e.getValue("subscriptionId").jsonPrimitive.content, e.getValue("published").jsonPrimitive.long,
                id in entries, e.getValue("played").jsonPrimitive.boolean, e.getValue("starred").jsonPrimitive.boolean)
        }
        val stored = fixture.getValue("stored").jsonArray.map { row ->
            StoredDownload(row.jsonObject.getValue("episodeId").jsonPrimitive.content, row.jsonObject.getValue("manual").jsonPrimitive.boolean)
        }
        for (row in fixture.getValue("cases").jsonArray) {
            val rule = ProtocolJson.decodeFromJsonElement<DownloadRule>(row.jsonObject.getValue("rule"))
            val plan = DownloadPlanner.plan(fixture.getValue("deviceId").jsonPrimitive.content, listOf(rule), episodes, stored, emptyMap(), 200)
            val expected = row.jsonObject.getValue("expected").jsonObject
            assertEquals(ProtocolJson.decodeFromJsonElement<List<String>>(expected.getValue("fetch")), plan.fetch)
            assertEquals(ProtocolJson.decodeFromJsonElement<List<String>>(expected.getValue("discard")), plan.discard)
        }
    }
    @Test fun `legacy activation is preserved then retired when leaving All New`() {
        val first = DownloadPlanner.plan("phone", listOf(rule(DownloadMode.AllNew, since = null)), listOf(episode("new", 150)), emptyList(), mapOf("s" to 100L), 200)
        assertEquals(listOf("new"), first.fetch)
        assertEquals(mapOf("s" to 100L), first.legacySince)
        assertEquals(emptyMap(), DownloadPlanner.plan("phone", listOf(rule(DownloadMode.Never)), emptyList(), emptyList(), first.legacySince, 300).legacySince)
        assertEquals(emptyList(), DownloadPlanner.plan("phone", listOf(rule(DownloadMode.AllNew, since = 250)), listOf(episode("new", 150)), emptyList(), first.legacySince, 300).fetch)
    }
}
