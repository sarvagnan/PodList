package app.podlist.data

import uniffi.podlist_core_ffi.coreFoldMentions

/** Unicode 17 folding backed by the shared portable Rust core (`packages/core-ffi`). */
object Mentions {
    fun fold(text: String): String = coreFoldMentions(text)
}
