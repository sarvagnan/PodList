package app.podlist.domain

import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer

@Serializable data class DownloadEpisode(
    val id: String,
    val subscriptionId: String,
    val published: Long,
    val entry: Boolean,
    val played: Boolean,
    val starred: Boolean,
)

@Serializable data class StoredDownload(val episodeId: String, val manual: Boolean)
data class DownloadPlan(val fetch: List<String>, val discard: List<String>, val legacySince: Map<String, Long>)

@Serializable private data class RustRuleFacts(
    val subscriptionId: String,
    val mode: DownloadMode,
    val keepAtMost: Long?,
    val since: Long,
)

@Serializable private data class RustDownloadPlan(
    val fetch: List<String>,
    val discard: List<String>,
)

/** Rules consume State and Library facts, backed by Rust `packages/core`. */
object DownloadPlanner {
    fun activeEntries(state: State) = state.playlists.flatMap { it.entries }.map { it.episodeId }.toSet()

    fun plan(
        deviceId: String,
        rules: List<DownloadRule>,
        episodes: List<DownloadEpisode>,
        stored: List<StoredDownload>,
        legacySince: Map<String, Long>,
        now: Long,
    ): DownloadPlan {
        val mine = rules.filter { it.deviceId == deviceId }
        val legacy = mine.filter { it.mode == DownloadMode.AllNew && it.since == null }
            .associate { it.subscriptionId to (legacySince[it.subscriptionId] ?: now) }
        val ruleFacts = mine.map { r ->
            RustRuleFacts(
                subscriptionId = r.subscriptionId,
                mode = r.mode,
                keepAtMost = r.keepAtMost,
                since = if (r.mode == DownloadMode.AllNew) (r.since ?: legacy.getValue(r.subscriptionId)) else 0L,
            )
        }
        val raw = uniffi.podlist_core_ffi.corePlanDownloadsJson(
            ProtocolJson.encodeToString(ListSerializer(RustRuleFacts.serializer()), ruleFacts),
            ProtocolJson.encodeToString(ListSerializer(DownloadEpisode.serializer()), episodes),
            ProtocolJson.encodeToString(ListSerializer(StoredDownload.serializer()), stored),
        )
        val parsed = ProtocolJson.decodeFromString(RustDownloadPlan.serializer(), raw)
        return DownloadPlan(parsed.fetch, parsed.discard, legacy)
    }
}
