# Product behaviour

The shared product decisions for every client. [CONTEXT.md](../../CONTEXT.md) defines the domain language and rules; [client duties](../protocol/client-duties.md) specifies synchronization, playback and downloads. Presentation belongs in [web-layout.md](web-layout.md) for web and in each native platform's chosen layout document. Android's first design round is a proposal, not an agreed layout.

## Two equal halves

Finding (Views over the Library) and listening (Playlists with their own playback state) are peers. Neither is subordinate to the other. A View is a saved query, not a stored collection of Episodes. A Playlist is an ordered collection of Entries, not a View. People must be able to find, create and open both, and reach the Library and Settings.

## Views and Search

- A View shows its matching Episodes, count, conditions and ordering. Open Episode detail, Play Now, choose a Playlist for Play Next or Play Last, Star or Unstar, mark Played or Unplayed, and make or remove a Manual Download. Downloads in progress can be stopped; failed downloads can be retried.
- Support selecting multiple Episodes for Play Next, Play Last, Mark Played, Star and Download. Show which Playlist receives Play Next and Play Last; allow another target. Keep the selected Episodes in their displayed order when adding them together.
- Editing exposes all conditions: Published, Podcasts, Mentions (text), Played, Starred, In a Playlist and Length; then Sort and Show (limit). An unrestricted condition is Any. All conditions must match. Conditions are not added or removed.
- Played choices are Any, Unplayed (including in progress), In progress and Played. In progress means a Position exists on an Entry; it is not a separate Episode-level Played fact. Preserve the supported filter semantics in client duties, including the current absence of a positive In a Playlist filter.
- Condition edits apply as made, without Save. Show the live matching count and allow Undo of an edit. Let people rename or delete a View and finish editing. Renaming a View is an explicit step with Save and Cancel, like renaming a Playlist (owner, 10 Nov 2026).
- Search is the same query as an unsaved View, with Mentions filled in. Search titles, podcast names and available show notes. Saving Search as a View asks for a name.
- Distinguish loading from an empty result. With no Subscriptions, offer adding podcasts. With no matches, offer changing the View or Search. With no Views, offer creating one. A missing View gives a way back to Views.

## Play Now, Play Next and Play Last

These target the Active Playlist unless another Playlist is explicitly chosen. An Episode can be an Entry at most once in each Playlist; adding an existing Entry moves it instead of duplicating it.

- **Play Now:** put the Entry just before the Cursor and start it. It becomes the Cursor.

  **Play puts an Episode** in Settings can say “At the top of the Playlist” instead of “Before the current Episode”, the default (owner, 24 Dec 2026). With 1 2 [3] 4 5 and 3 paused, Play on 6 gives 1 2 [6] 3 4 5, or [6] 1 2 3 4 5 at the top. 3 keeps its Position either way. This covers Play in a View, a Podcast, Search and Episode detail, and Play from Shortcuts, MCP and the command-line tool. The choice is the same on all Devices.

  **Playing from a Playlist**, the setting after it, says what starting an Episode from its row in a Playlist does (owner, 25 Dec 2026). With 1 2 [3] 4 5 and Play on 5:

  - “Keeps the order”, the default: 1 2 3 4 [5]
  - “Moves it before the current Episode”: 1 2 [5] 3 4
  - “Moves it to the top”: [5] 1 2 3 4

  3 keeps its Position in each. It covers every way to start the row: its Play button, a double-click, Return, a swipe and Play Now in its menu. A Playlist that isn't the Active one becomes it. With no current Episode there is nothing to go before, so “before the current Episode” keeps the order. The choice is the same on all Devices.

  A row's Play is called Play from Here while it keeps the order, and Play Now while it moves the Episode, since **Play from Here, Up Next, next and previous always keep the order**. Shortcuts, MCP and the command-line tool play an Episode by its id, not from a row, so “Play puts an Episode” covers them.

  Play on the Episode that is already the Cursor leaves it where it is. Play that moves an Episode is one step to Undo. `play-placement.json` and `playlist-play.json` in the shared fixtures have the cases.
- **Play Next:** put the Entry just after the Cursor.
- **Play Last:** put the Entry at the end.

Add to a Playlist lets the person choose a Playlist, with the Active Playlist preselected, then choose Play Next or Play Last. It also allows creating a named Playlist and adding the Episode or selected Episodes in the same action. Explain an empty or duplicate name and preserve the input so it can be corrected.

## Episode detail

Show Artwork, podcast, full Episode title, Published, duration, Played, Starred and download status on this Device. Provide Played/Unplayed, Download, Play Now, Add to a Playlist and Star/Unstar. Give access to Play Next and Play Last. Sharing an Episode link is available in the existing product.

Show **In your Playlists** with each Entry's own Position and Resume action. Position is per Entry: the same Episode may have different Positions in different Playlists. Show Chapters with Chapter Artwork, and show notes. Artwork resolves Chapter, then Episode, then podcast. Missing metadata while Library synchronization catches up must not be presented as permanent loss.

## Playlists and Entries

- List Playlists with Entry counts, whether they are Active and whether they use Clear on Played. Create and open a Playlist. Renaming a Playlist is an explicit step with Save and Cancel, never applied while typing (owner, 10 Nov 2026). The Default Playlist always exists and cannot be renamed or deleted.
- A Playlist exposes Entries, History and Listening Timeline. Mark its Cursor, distinguish the Active Playlist from another Playlist and display each Entry's Position. The old layout's NOW/HERE labels are presentation; the underlying distinction must remain available.
- Open an Entry's Episode, Play from here, reorder Entries, remove an Entry, Star/Unstar and mark Played/Unplayed. Reordering is undoable; support discrete move actions as well as the platform's direct manipulation.
- **Play this** on an inactive Playlist switches the Active Playlist and resumes its Cursor (or starts its first Entry if there is no Cursor). An empty Playlist can become Active without starting audio. Switching Playlists resumes their independent playback state.
- Empty Playlists and Playlists past their end must clearly say there is no current Entry. An empty Playlist offers a route to find Episodes. History shows the latest 500 Entries finished through that Playlist's playback. A manual Played mark creates no History. Rewind covers the full 30 days even when playback finished more than 500 Entries.
- Playlist and View names are unique, ignoring case and surrounding spaces: a Playlist's among Playlists not in Trash, a View's among Views (owner, 10 Nov 2026). Creating, renaming or saving Search as a View with a name already in use is refused, saying which name is taken. Restoring a Playlist whose name has since been taken gives it the next free name ("Commute 2") and says so. Duplicates that arrive from another Device offline are kept until someone renames one.
- Playlist settings have their own screen, where people can change the name, Clear on Played and Delete. Clear on Played removes an Entry as soon as its Episode becomes Played, wherever that happened. It is on by default for the Default Playlist; enabling it does not retroactively remove already Played Entries. Star does not prevent Clear on Played.
- Delete sends a Playlist, its History and its Listening Timeline to Trash. Deleting the Active Playlist makes the Default Playlist Active. Trash supports Restore and retains deleted Playlists for 30 days by default, changeable in Settings. Deletion and restoration offer Undo; the deletion message names the Playlist ("Playlist Commute moved to Trash", owner, 10 Nov 2026).

## Listening Timeline and Rewind

The Listening Timeline is a dated and timed record of starts, finishes, partial listening and the person's deliberate edits, kept for 30 days. Every eligible moment offers **Rewind to here**.

Before Rewind, confirm the target Entry and Position, exactly which Episodes become Unplayed again, which Entries return and what is kept. Rewind returns the Cursor and Position to that moment. Episodes that became Played through this Playlist's playback since then become Unplayed again, and their Entries return between their old neighbours as nearly as later edits permit. Episodes started since then lose the Position gained. Deliberate later adds, reorders and manual Played marks are kept. Rewind itself can be undone.

A Device that has just joined a server can Rewind before its first sync finishes. It only knows its own listening then, so the confirmation says that listening on other Devices since that moment is rewound too. Undo works before and after the sync, and puts back everything the Rewind replaced: Played with its original time, History, Entries and Positions (`pod-ya2s.24`). A History item keeps when its Episode finished and which one was next, even if the Episode was marked by hand or Entries moved since. If that can't be put back, for example because the Episode has finished again on another Device, Undo changes nothing and says so (`pod-ya2s.30`). Mark all Played for a whole Podcast is refused until then, without changing anything, because this Device can't tell which Episodes were Played already or when.

Rewind and marking Unplayed do not subtract time from the permanent Listening log. Listening Timeline, History and Listening log are different records.

## Player and Now Playing

Provide Artwork, Play/Pause, back 15 seconds, forward 30 seconds and Position feedback while navigating elsewhere. Show the number of Entries after the current one and provide access to the Active Playlist's upcoming Entries. Stopping or dismissing the expanded presentation does not itself pause playback.

Now Playing provides the resolved Artwork, Episode title and podcast name (only the compact phone collapsed mini player omits names), current Chapter title, previous/next Chapter, seeking with Chapter boundaries, elapsed/remaining time, back 15, Play/Pause, forward 30, speed and sleep timer. Sleep supports a duration, end of Chapter or end of Episode, and cancellation. A speed picked in the player is saved for all podcasts, with this podcast as the second choice (owner, 26 Dec 2026). On Android, the web and the GPUI desktop app these are the tabs **All podcasts** and **This podcast**. On the Mac, iPhone and iPad they are the first list of the speed menu and its **This Podcast** submenu. A quick control without a list, like the Mac bar's **+** and **−**, changes the speed that is in use: this podcast's own if it has one, otherwise the one for all podcasts. A podcast that has a speed of its own keeps it when the speed for all is changed, and the web and GPUI pickers say so; there, **Same as all podcasts** removes it. While another Device is controlled there is only the speed, for that Device to apply.

From Now Playing, open Chapters, Episode detail and the Active Playlist's Entries, including Play from here, reorder and Switch Playlist. Adding from Episode detail works without losing the listening context. Starting playback from one of these keeps the listening context in Now Playing. The owner decided on 6 Nov 2026 that, on both phone and desktop, clicking the playback bar opens Now Playing as a drawer that rises and can be dismissed, and that everything opened from it stays inside the drawer until it is dismissed. Each platform decides the drawer's layout and dismissal gestures: the web's nested drawer is specified in web-layout.md, and the Mac's pull-up sheet, whose top edge is the playback bar itself, in mac.md.

One Device plays at a time. The others show it, and can control it or move playback to themselves: [playing across Devices](playing-across-devices.md).

Played uses the Subscription's threshold or 30 seconds before the end by default. Continue the remaining audio after reaching that threshold; advance at the actual end or configured outro boundary, unless the sleep timer stops playback. Use the client duties for source fallback, Position reporting and errors. On offline clients, a stored download on this Device is preferred; direct streaming must still work when the server is unreachable but the podcast host is reachable. Preserve Position and speed on source fallback, and offer Retry on failure.

## Library and Subscriptions

- The Library groups Subscriptions by their Download Rule on this Device. Open a Subscription's Episodes and settings. Support changing multiple Subscriptions' Download Rules together.
- Add podcasts through Search (a podcast directory) or a feed address resolved directly without an index. These are methods of adding Subscriptions, distinct from Search over the Library. Explain invalid addresses and server failures, with a way to retry. Opening a result shows its Podcast page; each result can also be subscribed to directly.
- The Podcast page shows a podcast's Episodes before or after subscribing, with a search within them. Pulling down reveals its artwork and description. Episodes can be played or added before subscribing; each comes in on its own as Orphaned (ADR 0013). A subscribed podcast shows a green check, which is also how to Unsubscribe, and a gear for its settings.
- OPML import and export live in Settings, because they usually happen once (owner, 9 Nov 2026). Explain partial import results, with a way to retry.
- Choosing or dropping an OPML file only selects it. The file is read and summarised first (its name and how many podcasts it lists, and how many are already in the Library), and nothing is subscribed until the person presses **Import**. They can choose a different file or cancel before then (owner, 12 Nov 2026). While importing, show progress as a count (“Importing 12 of 40”) and each podcast's result: added, already in the Library, or failed with its reason; failed ones can be retried. Say plainly that leaving Settings does not stop the import: it carries on, and its progress stays visible in Library until it finishes. Where the app cannot continue after its window or tab closes (the web app), say so; importing the same file again finishes the rest, because podcasts already in the Library are skipped (owner, 12 Nov 2026).
- A Subscription exposes its Episodes, Mark all Played, Unsubscribe, Download Rule for this Device, Played threshold in seconds and Playback Settings overrides. New Subscriptions start at Stream. Overrides inherit global defaults until changed; they are never per Playlist.
- Download Rules apply per Subscription and Device: Stream, when Episodes become an Entry, or as they are published, optionally capped. Manual Downloads are independent of rule cleanup. A Starred Episode's stored downloads are never automatically discarded. For exact selection and retention, use client duties; the short Download Rule definition in CONTEXT.md is not an unconditional deletion rule.
- Distinguish no Subscriptions, no Episodes yet, loading, failed downloads and unavailable server actions. Offline clients retain usable local data, pending edits and downloads when the server cannot be reached and expose synchronization failure without inventing a successful server change. Until the first sync finishes, a Device shows the Played and Starred marks the server has told it about, also after an offline restart. It says when a mark isn't known instead of showing the Episode as Unplayed, and says that a list filtered by those marks isn't checked yet (`pod-ya2s.23`).

### Unsubscribe

No confirmation dialog (owner, 10 Nov 2026). Unsubscribe takes two taps on the same control: tapping the subscribed control (the green check on the Podcast page) turns it into an Unsubscribe button, and tapping that unsubscribes. The button turns back into the check after a few seconds, or on any other interaction, scroll, Back or leaving the page. Afterwards stay on the Podcast page and let the person navigate back (owner, 10 Nov 2026). Episodes leave the Library except Orphaned Episodes that remain Entries or Starred. Downloads stay on their Devices. After success still offer Undo; Redo repeats the action. Undo re-subscribes to the same feed.

The server retains Subscription and Episode ids, settings (Played threshold and Playback Settings overrides), all Devices' Download Rules, Played and Starred states, Entries and Positions. Re-subscribing reveals those retained records again. A failed server call keeps the Undo or Redo step available and explains that it can be retried. Do not silently queue Subscribe or Unsubscribe as an offline State edit.

## First run

Apps with a local database open without needing a server: people can start as a Standalone Device or connect to a server (ADR 0012). Connecting a Standalone Device later offers to bring its Library over, showing what will move first. Declining keeps the two separate.

First run then shows a skippable introduction on the screen the app opens to with three points: adding podcasts; what Views do; what Playlists hold. They explain the app; they are not tasks, so nothing is ticked (owner, 12 Nov 2026). For a fresh Library without Views, create the starter Views once: **New this week** (Published in the last seven days, Unplayed), **Under 30 minutes** (Unplayed, up to 30 minutes, shortest first), and **Starred**. The Default Playlist is ready from the start.

Other Views show their own short empty state, with **Add podcasts** when the Library is empty and the existing empty-View wording otherwise.

The introduction goes away by itself once the Library has a Subscription, but not while an Add flow is open: adding the first Subscription never dismisses an open Add flow or erases input, and the introduction leaves when that flow closes. It can also be skipped. Settings can reopen Getting started; a reopened introduction stays until dismissed. Never mistake a temporarily loading Library for a fresh one.

## Settings and Listening stats

Every client groups Settings the same way, with the same names in the same order (owner, 24 Dec 2026):

| Group | Settings |
| --- | --- |
| **Playback** | Play puts an Episode, Playing from a Playlist, Speed, Skip intro, Skip outro, Resume with context, Load next Episode early. Then **Sound**: Volume boost, Normalize volume, Enhance speech, Trim silence, Mono audio |
| **Playlists and Podcasts** | Keep deleted Playlists, Check feeds, OPML import and export |
| **Appearance** | Theme, True black, contrast, motion and text size, Episode swipes |
| **Server** | The server connection, Devices, bringing a Library over |
| **Automation** | What can control PodList from outside it on this client, and the switches for it |
| **Help** | Getting started, Listening stats, keyboard shortcuts |

A client shows only the settings it has, and leaves out a group with nothing in it. The Mac has one tab per group. The GPUI desktop client and wide web windows have one pane per group. Phones and narrow web windows list the groups, and each opens its own page. A link or command that is about one setting opens its group.

Automation says only what is true on that client. The Mac has the MCP server, the command-line tool, Shortcuts and Siri. GPUI has the MCP server and the command-line tool. iPhone and iPad have Shortcuts, Siri, widgets and controls. Android has launcher shortcuts and media controls. The browser has none, so it has no Automation group ([ADR 0011](../adr/0011-a-client-per-platform-and-an-online-only-web-client.md)).

The setting is **Keep deleted Playlists**. Trash is the place they go.

Playback Settings are Library defaults, inherited by each Subscription unless overridden. Play puts an Episode, Playing from a Playlist and Resume with context are the same on all Devices too (owner, 26 Dec 2026, [playing across devices](playing-across-devices.md)); they have no override per Subscription. While the server is older than protocol 13, each Device keeps its own choice, and Settings says so. Load next Episode early and everything in Appearance belong to one Device and aren't synced.

Listening stats shows time listened, Episodes finished, top podcasts, daily listening and the current Listening streak, including this week, this month and all-time totals. Time listened comes from the permanent Listening log, including partial listening. Episodes finished counts playback-source Played facts; manual marks do not count, and Rewind or marking Unplayed can reduce that count. See client duties for date boundaries and retained Episode rows. An empty Listening log explains how to begin.

## Source reconciliation

Split from ui-layout.md on 8 Nov 2026 without changing the selected web layout. Its presentation decisions, prototype provenance and outstanding web design notes remain in web-layout.md. This document also makes existing screen behaviour explicit from routes and components.

The former “Not yet designed” note for global Playback Settings is stale: the Settings screen exists. The former checklist and ticked-step behaviour is superseded by the 12 Nov 2026 introduction rule above. The former toast/keyboard instructions were web presentation, not requirements for native clients. The Now Playing drawer is not web-only: it is the owner's 6 Nov 2026 decision for phone and desktop (see Player and Now Playing above); an earlier version of this note wrongly treated it as web presentation, which let the Mac drift to a sheet and then a separate window. The platform plan already requires native dark mode; the old open dark-theme item applies to web. No Android variant has been selected yet.
