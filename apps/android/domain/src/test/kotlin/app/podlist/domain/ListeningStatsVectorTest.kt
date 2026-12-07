package app.podlist.domain

import java.nio.file.Files
import java.nio.file.Path
import java.time.Instant
import java.time.ZoneOffset
import kotlinx.serialization.json.*
import org.junit.jupiter.api.Test
import kotlin.test.assertEquals

class ListeningStatsVectorTest {
    @Test fun sharedListeningStats() {
        val file = Path.of(System.getProperty("podlist.protocol"), "listening-stats.json")
        val f = ProtocolJson.parseToJsonElement(Files.readString(file)).jsonObject
        val ids = f.getValue("episodes").jsonArray.map { it.jsonObject.getValue("id").jsonPrimitive.content }.toSet()
        for (row in f.getValue("cases").jsonArray) {
            val v = row.jsonObject
            val now = Instant.parse(v.getValue("localNow").jsonPrimitive.content + "Z")
            val facts = f.getValue("facts").jsonArray.associate { fact ->
                val fields = fact.jsonObject
                val id = fields.getValue("episodeId").jsonPrimitive.content
                val played = Played(now.toEpochMilli() + fields.getValue("offsetMillis").jsonPrimitive.long, ProtocolJson.decodeFromJsonElement(fields.getValue("source")))
                id to EpisodeState(id, played, false)
            }
            val stats = ListeningStats.calculate(ProtocolJson.decodeFromJsonElement(f.getValue("log")), ListeningStats.playedForStoredEpisodes(facts, ids), now, ZoneOffset.UTC)
            val expected = v.getValue("expected").jsonObject
            assertEquals(expected.getValue("streak").jsonPrimitive.int, stats.streak)
            assertEquals(expected.getValue("totals").jsonArray.map { ListeningTotal(it.jsonObject.getValue("seconds").jsonPrimitive.double, it.jsonObject.getValue("finished").jsonPrimitive.int) }, stats.totals)
            assertEquals(expected.getValue("days").jsonArray.map { it.jsonObject.getValue("day").jsonPrimitive.content to it.jsonObject.getValue("seconds").jsonPrimitive.double }, stats.days.map { it.day.toString() to it.seconds })
            assertEquals(expected.getValue("podcasts").jsonArray.map { it.jsonArray[0].jsonPrimitive.content to it.jsonArray[1].jsonPrimitive.double }, stats.podcasts)
        }
    }
}
