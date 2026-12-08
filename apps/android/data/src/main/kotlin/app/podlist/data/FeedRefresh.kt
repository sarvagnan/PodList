package app.podlist.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** A feed a refresh left alone because the Library's interval (or backoff) hasn't passed. */
@Serializable
data class SkippedFeed(val subscriptionId: String, val checkedAt: Long)

/** [checked] counts only the feeds fetched; [skipped] are those that weren't due (protocol v8). */
@Serializable
data class RefreshSummary(val checked: Int, val updated: Int, val notModified: Int, val failed: Int, val skipped: List<SkippedFeed> = emptyList()) {
    init {
        require(updated >= 0 && notModified >= 0 && failed >= 0)
        require(checked.toLong() == updated.toLong() + notModified + failed)
    }
}

@Serializable
internal sealed interface SubscriptionRefreshResult {
    @Serializable
    @SerialName("Updated")
    data class Updated(val added: Int, val changed: Int) : SubscriptionRefreshResult

    @Serializable
    @SerialName("NotModified")
    data object NotModified : SubscriptionRefreshResult

    /** Protocol v8: not checked because it wasn't due; [checkedAt] is when it last was. */
    @Serializable
    @SerialName("NotDue")
    data class NotDue(val checkedAt: Long) : SubscriptionRefreshResult
}

class SubscriptionNotFound(cause: Exception? = null) : Exception("Subscription not found", cause)
class PublisherRefreshFailed(cause: Exception) : Exception("Could not refresh the publisher feed", cause)
