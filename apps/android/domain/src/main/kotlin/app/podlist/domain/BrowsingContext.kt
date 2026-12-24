package app.podlist.domain

import kotlinx.serialization.Serializable

@Serializable
data class ScrollAnchor(val key: String? = null, val index: Int = 0, val offset: Int = 0)

@Serializable
data class PodcastBrowsing(val query: String = "", val expanded: Boolean = false)

// Global Settings has a root, a page for each group every client shares, in order
// (docs/design/product-behaviour.md), and Listening stats under Help. A null page shows
// the main destination, whose stack stays untouched for the entire visit.
@Serializable
enum class SettingsPage(val route: String) {
    Root("settings"), Playback("settings-playback"), Playlists("settings-playlists"),
    Appearance("settings-appearance"), Server("server"), Automation("settings-automation"),
    Help("settings-help"), ListeningStats("listening-stats");

    /** Where Back goes. Null leaves Settings. */
    val parent: SettingsPage? get() = when (this) {
        Root -> null
        ListeningStats -> Help
        else -> Root
    }

    companion object {
        val groups = listOf(Playback, Playlists, Appearance, Server, Automation, Help)

        fun fromRoute(route: String?): SettingsPage? = when (route) {
            "appearance", "getting-started" -> Root // old snapshots
            else -> entries.firstOrNull { it.route == route }
        }
    }
}

@Serializable
data class BrowsingContext(
    val destination: String = "Views",
    val stacks: Map<String, List<String>> = emptyMap(),
    val scrolls: Map<String, ScrollAnchor> = emptyMap(),
    val playlistTabs: Map<String, Int> = emptyMap(),
    val searchText: String = "",
    val statsTable: Boolean = false,
    val podcasts: Map<String, PodcastBrowsing> = emptyMap(),
    // Keys include the destination and route: a batch must never leak into another screen.
    val selections: Map<String, Set<String>> = emptyMap(),
    val statsDay: String? = null,
    val settingsPage: SettingsPage? = null
) {
    fun validated(views: Set<String>, playlists: Set<String>, subscriptions: Set<String>, episodes: Set<String>, draftViews: Set<String> = emptySet()): BrowsingContext {
        fun exists(route: String): Boolean {
            val id = route.substringAfter(':')
            return when (route.substringBefore(':')) {
                "view", "view-edit" -> id in views
                "playlist", "playlist-settings" -> id in playlists
                "subscription", "subscription-settings" -> id in subscriptions
                "episode" -> id in episodes
                "podcast" -> id.isNotBlank()
                "new-view" -> id in views || id in draftViews
                "search", "select-subscriptions", "add-podcasts", "trash", "new-playlist" -> true
                else -> false
            }
        }
        // Older versions stored Settings under each tab. Only reopen it if it
        // was actually on screen. Never resurrect a different tab's Settings.
        val knownTabs = stacks.filterKeys { it in setOf("Views", "Playlists", "Library") }
        val legacyPage = SettingsPage.fromRoute(knownTabs[destination]?.lastOrNull())
        val validStacks = knownTabs.mapValues { (_, stack) ->
            stack.filter { SettingsPage.fromRoute(it) == null }.takeWhile(::exists)
        }
        return copy(
            destination = destination.takeIf { it in setOf("Views", "Playlists", "Library") } ?: "Views",
            stacks = validStacks,
            settingsPage = settingsPage ?: legacyPage,
            scrolls = scrolls.mapValues { (_, anchor) -> anchor.copy(index = anchor.index.coerceAtLeast(0), offset = anchor.offset.coerceAtLeast(0)) },
            playlistTabs = playlistTabs.filterKeys { it in playlists }.mapValues { (_, tab) -> tab.coerceIn(0, 2) },
            selections = selections.filterKeys { key ->
                key.substringAfter('/') in validStacks[key.substringBefore('/')].orEmpty()
            }.mapValues { (key, ids) -> ids.intersect(if (key.endsWith("/select-subscriptions")) subscriptions else episodes) }.filterValues { it.isNotEmpty() },
            statsDay = statsDay?.takeIf { runCatching { java.time.LocalDate.parse(it) }.isSuccess }
        )
    }

    fun visiting(destination: String, route: String?): BrowsingContext {
        val stack = stacks[destination].orEmpty()
        val index = stack.indexOf(route)
        val next = when { route == null -> emptyList(); index >= 0 -> stack.take(index + 1); else -> stack + route }
        return copy(stacks = stacks + (destination to next))
    }
}

fun restoredScrollIndex(anchor: ScrollAnchor, keys: List<String>): Int =
    keys.indexOf(anchor.key).takeIf { it >= 0 } ?: anchor.index.coerceIn(0, (keys.size - 1).coerceAtLeast(0))
