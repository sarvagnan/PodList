package app.podlist.data

import app.podlist.domain.*

/** A successful State AND Library read is required before deciding whether a Library is fresh. */
fun LocalDatabase.initializeGettingStarted() = transaction {
    val ready = getMeta("starterViewsMade") != null || (getMeta("userCursor") != null && getMeta("catalogueCursor") != null)
    if (!ready || getMeta("gettingStartedChecked") != null) return@transaction
    val fresh = query("SELECT id FROM subscription WHERE unsubscribed_at IS NULL LIMIT 1").isEmpty()
    if (fresh && getMeta("gettingStartedHidden") != "true") {
        if (getMeta("starterViewsMade") == null) {
            if (loadState().views.isEmpty()) recordAll(listOf(
                View("starter-new-this-week", "New this week", ViewFilter(published = PublishedFilter.LastDays(7), played = PlayedFilter.Unplayed), ViewSort.PublishedDesc, null),
                View("starter-under-30", "Under 30 minutes", ViewFilter(played = PlayedFilter.Unplayed, maxDuration = 1800.0), ViewSort.DurationAsc, null),
                View("starter-starred", "Starred", ViewFilter(starred = true), ViewSort.PublishedDesc, null)
            ).map { Change.SaveView(it) }, System.currentTimeMillis())
            setMeta("starterViewsMade", "true")
        }
        setMeta("gettingStartedBegun", "true")
    }
    setMeta("gettingStartedChecked", "true")
}

/** True if onboarding evaluation may need to write metadata or starter views. */
fun LocalDatabase.needsGettingStartedMutation(addFlowOpen: Boolean = false): Boolean = readTransaction {
    if (getMeta("gettingStartedChecked") == null) return@readTransaction true
    if (getMeta("gettingStartedHidden") == "true") return@readTransaction false
    if (getMeta("gettingStartedReopened") == "true") return@readTransaction false
    !addFlowOpen && getMeta("gettingStartedBegun") == "true"
}

/** Read-only visibility check safe to call inside a deferred read transaction (never writes). */
fun LocalDatabase.readGettingStartedVisible(addFlowOpen: Boolean = false): Boolean {
    if (getMeta("gettingStartedHidden") == "true") return false
    if (getMeta("gettingStartedReopened") == "true") return true
    val begun = getMeta("gettingStartedBegun") == "true"
    val ready = getMeta("starterViewsMade") != null || (getMeta("userCursor") != null && getMeta("catalogueCursor") != null)
    if (!ready || !begun || addFlowOpen) return begun
    return query("SELECT id FROM subscription WHERE unsubscribed_at IS NULL LIMIT 1").isEmpty()
}

/** Reopened help is explicit; automatic help waits for Add (including its Podcast pages). */
fun LocalDatabase.gettingStartedVisible(addFlowOpen: Boolean = false): Boolean = transaction {
    initializeGettingStarted()
    if (getMeta("gettingStartedHidden") == "true") return@transaction false
    if (getMeta("gettingStartedReopened") == "true") return@transaction true
    val begun = getMeta("gettingStartedBegun") == "true"
    val ready = getMeta("starterViewsMade") != null || (getMeta("userCursor") != null && getMeta("catalogueCursor") != null)
    if (!ready || !begun || addFlowOpen) return@transaction begun
    val subscribed = query("SELECT id FROM subscription WHERE unsubscribed_at IS NULL LIMIT 1").isNotEmpty()
    if (subscribed) setMeta("gettingStartedBegun", "false")
    !subscribed
}

fun LocalDatabase.reopenGettingStarted() = transaction {
    setMeta("gettingStartedHidden", "false")
    setMeta("gettingStartedBegun", "true")
    setMeta("gettingStartedReopened", "true")
}

fun LocalDatabase.hideGettingStarted() = transaction {
    setMeta("gettingStartedHidden", "true")
    setMeta("gettingStartedReopened", "false")
}
