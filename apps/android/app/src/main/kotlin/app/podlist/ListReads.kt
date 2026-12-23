package app.podlist

import app.podlist.data.ListRead
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext

/** Runs a blocking [read] on an IO thread, which stops waiting for the server when the caller is cancelled. */
internal suspend fun <T> readList(read: (ListRead) -> T): T = withContext(Dispatchers.IO) {
    val list = ListRead()
    suspendCancellableCoroutine { caller ->
        caller.invokeOnCancellation { list.cancel() }
        caller.resumeWith(runCatching { read(list) })
    }
}

/**
 * [readList] for a list that can show its first rows before it is complete. [early] gets them in the
 * caller's own context: never once the caller is cancelled, and never after the complete list.
 */
internal suspend fun <T> readList(early: (T) -> Unit, read: (ListRead, (T) -> Unit) -> T): T = coroutineScope {
    val first = Channel<T>(Channel.CONFLATED)
    val showing = launch { for (rows in first) early(rows) }
    try { readList { list -> read(list) { first.trySend(it) } } } finally { showing.cancel() }
}
