package app.podlist

import android.content.res.Resources
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.Stable
import app.podlist.data.RefreshSummary
import app.podlist.domain.FeedRefreshNotice
import app.podlist.domain.FeedRefreshNotice.SpanUnit
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

@Immutable
internal sealed interface FeedRefreshTarget {
    data object All : FeedRefreshTarget
    data class Podcast(val id: String) : FeedRefreshTarget
}

@Immutable
internal sealed interface FeedRefreshState {
    data object Idle : FeedRefreshState
    data class Refreshing(val target: FeedRefreshTarget) : FeedRefreshState
    data class Finished(
        val target: FeedRefreshTarget,
        val summary: RefreshSummary? = null,
        val refreshError: Exception? = null,
        val syncError: Exception? = null
    ) : FeedRefreshState {
        val succeeded: Boolean get() = refreshError == null && syncError == null && (summary?.failed ?: 0) == 0
    }
}

@Stable
internal class FeedRefresh {
    private val _state = MutableStateFlow<FeedRefreshState>(FeedRefreshState.Idle)
    val state = _state.asStateFlow()

    suspend fun run(
        target: FeedRefreshTarget,
        refresh: suspend () -> RefreshSummary?,
        sync: suspend () -> Unit = {}
    ): FeedRefreshState.Finished? {
        val previous = _state.value
        if (previous is FeedRefreshState.Refreshing || !_state.compareAndSet(previous, FeedRefreshState.Refreshing(target))) {
            return null
        }
        try {
            val summary = try {
                refresh()
            } catch (error: CancellationException) {
                throw error
            } catch (error: Exception) {
                return finish(FeedRefreshState.Finished(target, refreshError = error))
            }
            val syncError = try {
                sync()
                null
            } catch (error: CancellationException) {
                throw error
            } catch (error: Exception) {
                error
            }
            return finish(FeedRefreshState.Finished(target, summary, syncError = syncError))
        } catch (error: CancellationException) {
            _state.value = FeedRefreshState.Idle
            throw error
        }
    }

    private fun finish(result: FeedRefreshState.Finished): FeedRefreshState.Finished {
        _state.value = result
        return result
    }
}

/** The "Check feeds" choice for an interval in minutes. */
internal fun feedCheckLabel(minutes: Long): Int = when (minutes) {
    60L -> R.string.feed_check_hour
    120L -> R.string.feed_check_2_hours
    360L -> R.string.feed_check_6_hours
    720L -> R.string.feed_check_12_hours
    1440L -> R.string.feed_check_daily
    else -> R.string.feed_check_30_minutes
}

/** What a finished manual refresh says when some feeds weren't due (feedRefreshMessage.ts). */
internal fun feedRefreshNoticeText(resources: Resources, notice: FeedRefreshNotice): String {
    fun within(span: FeedRefreshNotice.Span?) = span?.let {
        resources.getQuantityString(when (it.unit) {
            SpanUnit.Minute -> R.plurals.feeds_within_minutes
            SpanUnit.Hour -> R.plurals.feeds_within_hours
            SpanUnit.Day -> R.plurals.feeds_within_days
        }, it.count, it.count)
    } ?: resources.getString(R.string.feeds_within_last_minute)
    return when (notice) {
        FeedRefreshNotice.Refreshed -> resources.getString(R.string.feeds_refreshed)
        is FeedRefreshNotice.CheckedAgo -> notice.ago?.let {
            resources.getQuantityString(when (it.unit) {
                SpanUnit.Minute -> R.plurals.feed_checked_minutes_ago
                SpanUnit.Hour -> R.plurals.feed_checked_hours_ago
                SpanUnit.Day -> R.plurals.feed_checked_days_ago
            }, it.count, it.count)
        } ?: resources.getString(R.string.feed_checked_just_now)
        is FeedRefreshNotice.AllWithin -> resources.getString(R.string.feeds_all_checked_within, within(notice.within))
        is FeedRefreshNotice.SomeWithin -> resources.getQuantityString(R.plurals.feeds_refreshed_count, notice.refreshed, notice.refreshed) + " " +
            resources.getQuantityString(R.plurals.feeds_others_checked_within, notice.others, notice.others, within(notice.within))
    }
}
