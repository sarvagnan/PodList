package app.podlist

/** Chapters are looked up when the loaded Episode starts playing, never when it only loads: a
 * lookup can reach its publisher. An answer, even none, stands for the load; a failure is retried
 * at the next play. Used from the playback thread only. */
internal class ChapterLookups {
    private var loaded: String? = null
    private var claimed: Request? = null
    fun load(episode: String) { loaded = episode; claimed = null }
    /** A replacement can have the same Episode ID. Only the current request can allow a retry. */
    internal inner class Request {
        fun failed() { if (claimed === this) claimed = null }
    }
    fun claim(episode: String): Request? {
        if (episode != loaded || claimed != null) return null
        return Request().also { claimed = it }
    }
}
