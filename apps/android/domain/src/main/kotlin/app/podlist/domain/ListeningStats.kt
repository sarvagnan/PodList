package app.podlist.domain

import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonPrimitive
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter

@Serializable data class ListeningTotal(val seconds: Double, val finished: Int)
data class ListeningDay(val day: LocalDate, val seconds: Double)

@Serializable private data class RustListeningDay(val day: String, val seconds: Double)
@Serializable private data class RustListeningStats(
    val totals: List<ListeningTotal>,
    val days: List<RustListeningDay>,
    val streak: Int,
    val podcasts: List<JsonArray>,
)

private val localDateTimeFormatter = DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm:ss")

data class ListeningStats(val totals: List<ListeningTotal>, val days: List<ListeningDay>, val streak: Int, val podcasts: List<Pair<String, Double>>) {
    companion object {
        fun playedForStoredEpisodes(facts: Map<String, EpisodeState>, ids: Set<String>): List<Played> =
            facts.values.filter { it.episodeId in ids }.mapNotNull { it.played }

        /** Logged days keep their original Device calendar; Played timestamps use this Device's zone. Backed by Rust `packages/core`. */
        fun calculate(log: ListeningLog, played: List<Played>, now: Instant, zone: ZoneId): ListeningStats {
            val zonedNow = now.atZone(zone)
            val today = zonedNow.toLocalDate()
            val weekStartMs = today.minusDays(today.dayOfWeek.value - 1L).atStartOfDay(zone).toInstant().toEpochMilli()
            val monthStartMs = today.withDayOfMonth(1).atStartOfDay(zone).toInstant().toEpochMilli()
            val logSerializer = MapSerializer(String.serializer(), MapSerializer(String.serializer(), Double.serializer()))
            val raw = uniffi.podlist_core_ffi.coreListeningStatsWithBoundsJson(
                ProtocolJson.encodeToString(logSerializer, log),
                ProtocolJson.encodeToString(ListSerializer(Played.serializer()), played),
                zonedNow.toLocalDateTime().format(localDateTimeFormatter),
                now.toEpochMilli(),
                weekStartMs,
                monthStartMs,
            )
            val parsed = ProtocolJson.decodeFromString(RustListeningStats.serializer(), raw)
            return ListeningStats(
                totals = parsed.totals,
                days = parsed.days.map { ListeningDay(LocalDate.parse(it.day), it.seconds) },
                streak = parsed.streak,
                podcasts = parsed.podcasts.map { pair ->
                    pair[0].jsonPrimitive.content to pair[1].jsonPrimitive.double
                },
            )
        }
    }
}
