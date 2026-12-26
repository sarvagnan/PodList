package app.podlist.data

import app.podlist.domain.Chapter
import app.podlist.domain.ProtocolJson
import kotlinx.serialization.encodeToString
import uniffi.podlist_core_ffi.coreChapterLookupCounts
import uniffi.podlist_core_ffi.coreChapterLookupTime
import java.io.File
import java.io.IOException

/** Finds an Episode's Chapters, and the cover inside its audio if the feed gives it none, and saves them.
 * Fails if nothing was found because a source couldn't be asked: that is not an answer, and the
 * caller tries again at the next play or download. The same rules as `look_up_chapters` in `packages/core`.
 *
 * [askServer] is there when connected: that one reads the publisher's copy, once for every Device.
 * Otherwise [publisher] is read here. A download at [stored] answers for the audio in both. */
internal fun lookUpChapters(
    db: LocalDatabase,
    episodeId: String,
    stored: File?,
    now: Long,
    askServer: (() -> List<Chapter>)? = null,
    publisher: PublisherTransport? = null,
): List<Chapter> {
    val row = db.query(
        """SELECT chapters, chapters_url, chapters_fetched_at, audio_url, audio_updated_at,
               artwork_url IS NOT NULL AND NOT ${PictureInAudio.isOne("artwork_url")} AS has_artwork
           FROM episode WHERE id = ?""", listOf(episodeId),
    // It plays from the server while its row is still on the way.
    ).firstOrNull() ?: throw IOException("The Episode isn't here yet")
    val saved = ProtocolJson.decodeFromString<List<Chapter>>(row["chapters"] as String)
    val settled = coreChapterLookupCounts(row["chapters_fetched_at"] as Long?)
    // A later download can still have Chapters that weren't found without it.
    if (settled && (saved.isNotEmpty() || stored == null)) return saved
    val hasArtwork = row["has_artwork"] == 1L
    val audioUrl = row["audio_url"] as String
    val chaptersUrl = row["chapters_url"] as String?
    var chapters = emptyList<Chapter>()
    var failure: Throwable? = null
    if (askServer != null) {
        // The server's own, with links and pictures that the audio doesn't have.
        if (saved.any { chapter -> chapter.url != null || chapter.artwork?.let { PictureInAudio.at(it.url) == null } == true }) chapters = saved
    } else if (chaptersUrl != null && !settled) {
        runCatching {
            val response = checkNotNull(publisher).get(chaptersUrl, mapOf("Accept" to "application/json"))
            if (response.status !in 200..299) throw IOException("No Chapters: ${response.status}")
            jsonChapters(response.body)
        }.onSuccess { chapters = it }.onFailure { failure = it }
    }
    val tag = if (chapters.isNotEmpty() && hasArtwork) null else runCatching {
        if (stored != null) storedId3Tag(stored, audioUrl) else publisher?.let { publishedId3Tag(audioUrl, it) }
    }.onFailure { failure = it }.getOrNull()
    if (chapters.isEmpty()) chapters = tag?.chapters.orEmpty()
    if (settled && chapters.isEmpty() && tag?.artwork == null) return saved
    if (!settled && chapters.isEmpty() && askServer != null) {
        runCatching(askServer).onSuccess {
            chapters = it
            // None from it doesn't say that a file it can't see has none.
            if (it.isNotEmpty()) failure = null
        }.onFailure { failure = it }
    }
    if (failure != null && chapters.isEmpty()) {
        if (saved.isEmpty() && tag?.artwork == null) throw IOException("Could not read Chapters", failure)
        chapters = saved
    }
    // Catalogue sync may replace the recording while a source is being read.
    val current = db.transaction {
        execute(
            """UPDATE episode SET chapters = ?1, chapters_fetched_at = ?2,
                   artwork_url = CASE WHEN ?3 IS NOT NULL AND (artwork_url IS NULL OR ${PictureInAudio.isOne("artwork_url")})
                       THEN ?3 ELSE artwork_url END
               WHERE id = ?4 AND audio_url = ?5 AND audio_updated_at IS ?6 AND chapters_url IS ?7""",
            listOf(ProtocolJson.encodeToString(chapters), if (failure == null) coreChapterLookupTime(now) else null,
                tag?.artwork?.url, episodeId, audioUrl, row["audio_updated_at"], chaptersUrl),
        )
        query("SELECT changes() AS saved").single()["saved"] == 1L
    }
    if (!current) return emptyList()
    db.notifyChanged()
    return chapters
}
