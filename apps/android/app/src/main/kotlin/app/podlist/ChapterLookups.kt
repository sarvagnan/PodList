package app.podlist

/** Chapters are looked up when the loaded Episode starts playing, never when it only loads: a
 * lookup can reach its publisher. An answer, even none, stands for the load; a failure is retried
 * at the next play. Used from the playback thread only. */
internal class ChapterLookups {
    private var loaded: String? = null
    private var claimed = false
    fun load(episode: String) { loaded = episode; claimed = false }
    /** At a play start: whether to look the loaded Episode's Chapters up now. */
    fun claim(episode: String): Boolean {
        if (episode != loaded || claimed) return false
        claimed = true
        return true
    }
    fun failed(episode: String) { if (episode == loaded) claimed = false }
}
