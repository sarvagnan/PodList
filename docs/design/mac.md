# Mac layout (v1)

The selected Mac presentation of the Apple app (phase 2 of the [platform plan](../plans/platform-clients.md)). Shared behaviour is authoritative in [product-behaviour.md](product-behaviour.md); [CONTEXT.md](../../CONTEXT.md) defines the domain language and [client duties](../protocol/client-duties.md) define what the client must do.

Chosen by the owner on 11 Nov 2026 from three mocked variants: **A — Three columns**, **B — Sidebar, list and player bar**, and **C — Views and Playlists side by side**. B was chosen, with one change: the player bar shows the Episode and podcast name above the seek bar, because a Mac window has the room.

The mock-ups were throwaway and are not kept in the repo.

## Look

SwiftUI with AppKit conventions: system font, sidebar material, unified toolbar, the macOS accent convention, and light and dark following the system. Only macOS is built out in this phase; the codebase stays multiplatform so iPhone and iPad follow later.

Owner decision, 15 Nov 2026 (APPEAR-02): respect System Settings › Appearance ›
Accent colour. In Multicolor, use PodList blue through the main bundle's
`AccentColor` asset: Light `#2B50C8`, Dark `#9DB1FF`, Increase Contrast
`#193A9B` / `#B2C1FF`. In every other accent mode, macOS supplies the person's
chosen accent. No app-wide tint overrides it. Native controls own their contrast;
default buttons retain native chrome with an enabled label chosen for contrast
against the resolved accent. Custom accent text and row symbols use semantic
primary if the chosen accent cannot reach 4.5:1 on the reading surfaces; emphasized
rows always inherit the selection foreground. Artwork placeholders and the
non-interactive Welcome mark keep the brand palette as identity. The existing
app icon is unchanged. See [appearance and contrast](../ui-grade/mac-appearance.md).

## Window

`NavigationSplitView` with two columns plus an Inspector, and a player bar along the bottom of the window.

- **Sidebar:** sections **Views**, **Playlists** and **Library**, each listing its items with a count. The Active Playlist is marked. Library holds Subscriptions and Search; Trash sits under Playlists. + buttons create a View or Playlist, or open Add podcasts.
- **Content** shows the selected View, Playlist or Library list. Episode tables have resizable columns for title and podcast, Published, Length and State, plus Add and Play buttons on each row. Views use their saved sort, Playlist Entries follow Playlist order, and Library Search shows newest Episodes first. Click, ⇧-click or ⌘-click to select. Return plays the selected Episode and Space plays or pauses the current one.
- **Inspector:** the selected Episode's detail (Artwork, title, podcast, facts, two rows of icon actions, Chapters, show notes and Playlist memberships). Shown or hidden with ⌘⌥I and the toolbar button, and remembered.
- **Toolbar:** the current list's title and summary, its edit action (Edit View / Playlist settings), Inspector toggle and Search.

## Inspector

Owner decision, 11 Nov 2026: Play Now sits alone in the first row, centred.
It is a 44-point filled accent circle with play.fill. It becomes Pause with pause.fill
while this Episode is playing. It is the only prominent action.
The second row centres five equal 28-point icon buttons with even spacing:
Add to a Playlist, Star, Mark Played, Download and Share.
Star and Played use filled symbols for their active states.
Download shows progress and offers Cancel, Retry or Remove for its current state.
Every action has a tooltip and an accessibility label. Status and Position stay as text.
Episode and context menus keep text labels. Bulk actions stay in the selection toolbar.

Each Playlist membership has its own Resume icon and Position.
Resume makes that Playlist Active and starts at that Entry's Position.
Chapters show their Artwork, falling back to Episode Artwork, then podcast Artwork.
Share uses the Episode page link, then its enclosure. Copy Link uses the same address.
The Podcast page also offers Share podcast and Copy feed address.

## Player bar

Always present at the bottom of the window whenever the Active Playlist has a current Entry, including straight after launch (paused at its Position).

Chosen by the owner on 4 Dec 2026 from the mocked variants: bar **A**, sleep **B**, Now Playing **E3**. The mockups are at `generatedpages…/podlist-mac-playback-mockups/`, with the source kept on the `prototype/mac-playback-mockups` branch. This replaces the 11 Nov sheet and the 15 Nov separate Now Playing window; the owner chose neither.

From left to right the bar shows **Artwork · back 15 · Play/Pause · forward 30**, then the title and seek area, then **Sleep**, **Speed** and **Up Next**. All three trailing controls use matching fixed-size pills. Up Next shows the queue icon and remaining count. The active Playlist name appears on hover, in the accessibility value and in the expanded queue.

The middle is a set of centred lines (owner, 11 Nov and 4 Dec 2026):
- **Chapter row**, shown only when the Episode has Chapters: **Previous Chapter · current Chapter name · Next Chapter**. It is smaller than the title but readable.
  - Previous Chapter restarts the current Chapter, or goes to the one before if pressed within the first 3 seconds of a Chapter.
  - Each button is disabled at its end of the list.
  - Clicking the Chapter name opens Now Playing on Chapters.
  - Without Chapters, the two titles recenter vertically. The bar and seek track stay fixed.
- **Episode name**, the most prominent text on the bar. It is truncated with an ellipsis only if it doesn't fit the full middle width.
- **Podcast name** in secondary text.
- **Seek bar** with elapsed and remaining time.

**Speed** is a click-to-cycle value (1× → 1.25× → 1.5× → 2× → 1×) with **+** above it and **−** below it. These step 0.25× at a time, within 0.5–3×. The bar has no speed pop-up menu. The speed is saved: for this podcast if it has its own, otherwise for all podcasts (owner, 26 Dec 2026). **Controls › Playback Speed** lists the speeds for all podcasts, then **This Podcast** as a submenu, where **Same as All Podcasts** removes its own.

**Sleep** is a moon with its value, always on the bar.
- Clicking it cycles Off → 15 → 30 → 45 → 60 minutes → End of Chapter → End of Episode → Off.
- **+** adds 5 minutes to the time left, starting a 5-minute timer if Sleep is off. **−** takes off 5 minutes, turns Sleep off at zero, and is disabled while Sleep is off.
- While a timer runs, it shows the time left.
- Other durations (90 and 120 minutes) are in Controls › Sleep Timer.

Clicking either title or the background of the bar toggles Now Playing and preserves the selected tab. Clicking Artwork opens Now Playing. Media keys and the system Now Playing widget control playback.

**While another Device plays**, a line above the bar's controls says so, with its buttons at the end of the line ([rules](playing-across-devices.md)). The bar shows that Device's Episode, Position and Artwork.

| State | Line | Buttons | The bar's own controls |
| --- | --- | --- | --- |
| Playing on Pixel | Playing on Pixel | Control, Move Here | Only Play works. It asks |
| Controlling it | Controlling Pixel | Stop Controlling, Move Here | All work the Pixel |
| It stopped answering | Pixel stopped answering, Last heard at 14:02 | Continue Here | Only Play works. It continues here |
| Playback is on its way | Moving playback here… | Cancel | Pause cancels |
| It was further along | Pixel was at 34:10 | Jump to 34:10, and a close button | This Mac's own player |

- The line is part of the bar and moves up with it in Now Playing. The Library makes room for it.
- **Controls** has the same buttons, in words that stand alone: “Move Playback Here”, “Control Pixel”. So all of it works from the keyboard and with VoiceOver.
- The question on Play is a standard alert on the front window. Return takes the first answer, Escape cancels. With no window to show it on, Play moves playback here.
- “Played on Pixel 2 minutes ago” follows the podcast's name, and only while the bar shows that Episode.
- A Mac counts as on screen for as long as PodList is open, so it stays reachable with its windows closed.

**Now Playing is the playback bar pulled up into a sheet.** The owner decided on 6 Nov 2026: "clicking the playback bar to act as a drawer that goes up that we could dismiss … all operations [remain] in the drawer until we dismiss". On 4 Dec 2026 they chose layout E3: "connected as if we're pulling on the playback bar and all of this comes out".
- **Opening:** the bar itself, unchanged, slides up to just below the window toolbar and becomes the top edge of one continuous sheet. The rest of the sheet extends beneath it as it rises. The sheet:
  - is one surface with the same material and width throughout;
  - keeps one shadow, four rounded corners and the same 12-point gap above the bottom of the window in both states;
  - has, at most, a hairline between the bar and its sections;
  - has no gap or separate card between the bar and the sections below it.
- **Closing:** the sheet retracts into the bar at the bottom. Close it with the chevron on the bar, by pressing Escape, or by clicking the bar outside its controls. Closing does not pause. Controls › Now Playing also opens it. Each Library window opens and closes its own sheet and starts with it collapsed.
- **Motion.** The reveal eases out over 180 ms and is immediate with Reduce Motion. The Library reserves the collapsed bar’s height throughout. A trackpad swipe that opens or closes the player consumes its remaining scrolling and momentum.
- **Toolbar:** the window toolbar stays in place. The sidebar and list retain their toolbar insets and scroll positions even while covered. Every bar control stays usable while the sheet is open.
- **Left section:** a **Chapters | Details** switch. Chapters lists the Chapters with the current one highlighted; clicking one seeks. Details shows Episode details and show notes, whose links and timestamps work in place.
- **Right section:** **Up Next** for the Active Playlist, with Play from Here, dragging to reorder and Switch Playlist. Move Up and Move Down are in the row’s context menu and the Episode menu. The bar's queue button opens this section.

Everything opened from Now Playing stays inside the sheet until it is closed.
- The Add sheet opens above it. Adding Next or Last keeps the sheet's context.
- Starting playback from Details or Up Next keeps the sheet open.
- Open Active Playlist closes the sheet and navigates the owning window.

This is the Mac presentation for the shared Episode detail and Entries round trip. Chapter Artwork overrides Episode Artwork, which overrides podcast Artwork.

Downloads appear as a down-arrow in Episode lists and with progress/cancel/retry/remove actions
in the Inspector. A Subscription's Episode list has this Device's Download Rule and optional
All New cap above the table. A cap is positive, or All has no cap.
Older zero caps are repaired to no cap when the Library opens.
Subscriptions support native multi-selection and one batch Download Rule editor. Closing all windows keeps the app in the Dock and playing;
explicit Quit flushes local Position/listening before termination.

## Menus and shortcuts

The native menu bar follows [Apple’s menu-bar structure](https://developer.apple.com/design/human-interface-guidelines/the-menu-bar): standard menus cover application settings, files, editing, presentation and windows; object menus cover Episodes, Playlists, Podcasts and saved Views. Every persistent object command remains reachable from a menu (MENU-02). Sheet buttons, transient recovery controls and Settings configuration helpers stay on their own surfaces.

The usual shortcuts are shown in the menus: ⌘N New View, ⇧⌘N New Playlist, ⌘Z / ⇧⌘Z Undo and Redo, Space playback, ⌘→ / ⌘← skip, ⌘, Settings and ⌥⌘I Inspector. Settings uses the standard Settings window, with one tab for each [shared group](product-behaviour.md#settings-and-listening-stats). Moving commands preserves their shortcuts, focused object, validation and busy state.

### Final menu map (round 5, MENU-01/MENU-02)

| Menu | Commands and groups |
| --- | --- |
| PodList | Standard About, Settings…, Services, Hide and Quit. **Connection** submenu: Check and Connect, Start on This Mac, Disconnect, Bring Library from this Mac…, Retry Bring Over. **Automation** submenu: Copy Configuration, Retry MCP Server. Commands use the existing operation validation; server options and MCP configuration remain in Settings › Server and Automation. |
| File | New Window, New View…, New Playlist…, Open in New Window; Import OPML…, Export OPML…, Cancel Import, Retry Failed Imports, Show Import Results; standard Close / Close All. Open in New Window opens the current destination. |
| Edit | Standard text editing, named Undo/Redo, Cut/Copy/Paste and Select All; Search Library and Clear Search. Text editing keeps native Undo and keyboard behavior. |
| View | Sidebar, Inspector, Text Size, Show/Hide Description, **Listening Stats › Show Daily Table**, and standard full-screen controls. |
| Podcast | Subscriptions, Add Podcasts…, Search Podcasts, Open Subscription, Back to Library, Refresh Library; Subscribe/Unsubscribe, Mark All Played, Refresh Episodes, Subscription Settings…, Edit Download Rules…; Share Podcast…, Copy Feed Address, Copy PodList Link. |
| Saved Views | Open View, All Views, Create View from Search…, Edit View…, Rename View…, Copy PodList Link, Delete View. New View… remains in File. |
| Episode | Show Episode Details; Play Now, Play Next/Last in the Active Playlist, Play Now/Next/Last in a chosen Playlist (including New Playlist…), Add to a Playlist…, Resume in Playlist, Play Chapter; Download, Cancel Download, Retry Download, Remove Download; Share Episode…, Copy Link, Copy PodList Link, Star/Unstar, Mark Played/Unplayed; Play from Here, Move Up/Down, Remove from Playlist. |
| Playlist | Open Playlist; Entries, History, Listening Timeline; Clear on Played, Restore, Delete Permanently…, Rewind to Here…; Trash, Play This Playlist, Copy PodList Link, Playlist Settings…, Rename Playlist…, Delete Playlist. New Playlist… remains in File. |
| Controls | Play/Pause, Resume Playback, Pause Playback, Go to Time…, Back 15 Seconds, Forward 30 Seconds, Stop; while another Device plays: Control, Move Playback Here, Stop Controlling, Continue Playback Here; speed, sleep, Previous/Next Chapter, Go to Chapter; Now Playing, Open Active Playlist, Back to Now Playing, Retry Playback. |
| Window | Standard window management and window list, including **Listening Stats**. Now Playing is part of the Library window (the pull-up sheet), not a separate window. `Window › Listening Stats` remains the UI tour’s route; it comes from its Window scene, without a duplicate custom command. Getting Started and PodList Help windows also retain their standard scene entries. |
| Help | Standard Help search, PodList Help, Getting Started. |

### What changed from round 3

| Before | After and reason |
| --- | --- |
| File › Connection | PodList › Connection: connection and server actions belong with application settings. |
| File › Add Podcasts… / Refresh Library | Podcast › Add Podcasts… / Refresh Library: these act on podcast subscriptions and their feeds. |
| View › Back to Library / Clear Search | Podcast › Back to Library / Edit › Clear Search: object navigation and search editing do not change presentation. |
| Podcast › Show/Hide Description | View › Show/Hide Description: this changes presentation. |
| View › Show Daily Table | View › Listening Stats › Show Daily Table: a presentation option grouped by the window it affects. |
| File › Current Dialog | Removed the entire submenu: Done, Cancel, Save, Cancel Rename, Create Playlist/View, Play Now/Next/Last, Apply, Rewind, Bring Over, Not Now, Go and Delete Permanently were mirrors of sheet buttons. The sheet’s buttons, Return, Esc and ⌘. suffice. The persistent entry points remain in File and the object menus, including Playlist › Delete Permanently… and Rewind to Here…. |
| File › OPML Import | Removed the Import and Choose a File… button mirrors. File › Import OPML… opens the workflow. Cancel Import, Retry Failed Imports and Show Import Results remain beside Import/Export because an import outlives its sheet. Cancel is enabled only while importing (until cancellation is requested); Retry only with failures and no running import; Show Results with progress, a pending selection or results. Unavailable commands stay visible and dimmed. |
| Recovery helpers | Persistent operations keep named menu commands: File › Retry Failed Imports; PodList › Connection › Retry Bring Over; PodList › Automation › Retry MCP Server; Controls › Retry Playback. They use application state even when their original sheet is closed or Settings has focus. Generic Retry and Dismiss Getting Started remain message-local or dismissal controls with no menu mirror. Episode › Retry Download, Cancel Download and Remove Download retain their existing validation. |
| View › Copy Configuration | PodList › Automation › Copy Configuration, enabled while MCP is enabled: copying the persistent client configuration is an application settings command. Retry MCP Server is enabled only for an enabled server with an error; Retry Bring Over only for an unfinished transfer while idle; Retry Playback only for a playback error. |

Supplemental actions declare their menu destination independently of the surface publishing their handlers. Unit tests enforce that destination policy and the dialog-button and message-local helper exclusions; the standard XCUITest tour checks the actual menu hierarchy and persistent-command coverage when capturing menus. The round-5 corrections preserve the round-4 removal of Current Dialog and OPML Import submenus.

Playlist and Subscription Settings journal their complete staged values synchronously in the existing library-scoped `editing.drafts` store. Reopening the same object's settings after a window close or relaunch restores that draft, including unfinished Playlist rename input and a saved-but-unapplied name. No draft is applied by closing a window. Explicit Cancel discards it; successful outer Save clears it; a failed Save retains it for retry. Subscription drafts are also scoped to this Device's Download Rule. Journaling the original settings snapshot preserves the existing rule of applying only fields the user changed, even after sync. This fits the existing draft model without interrupting quit with a save prompt.

All task sheets share a reading surface constrained to the sheet width minus 48 pt, with a 24 pt inset on each edge and wrapping titles. Playlist and Subscription Settings use stacked fields and wrapping consequence copy rather than columns Forms; New Playlist, Add to Playlist and Go to Time use the same stacked labels. The other scaffold callers (View editor, Rewind, import results, bulk Download Rules, bring-over preview and Getting Started) share that width constraint; the View editor uses a width-respecting Form style without changing its fields. Content scrolls vertically at enlarged text sizes while the footer stays available.

## Carried over from the other clients

Delete Playlist asks nothing and offers Undo; Unsubscribe takes two clicks on the same subscribed control, with no timer; pointer or focus leaving, a click elsewhere, navigation or window deactivation disarms it; renaming is an explicit Rename with Cancel and Save; Playlist and View names are unique; drafts survive quitting. Exact Mac presentation of each is settled while building milestone 2 and recorded here.

## Milestone 4a editing presentation

File > New Playlist uses ⌘⇧N. New View uses ⌘N. New Window uses ⌘⌥⇧N. Episode actions are available in the Episode menu, row context
menus, the selection toolbar and Inspector; the Add sheet preselects the Active Playlist,
with New Playlist as its last choice. Podcast-page Add uses this same sheet before or after subscribing.
Each fresh Add sheet preselects the current Active Playlist.
An unfinished Add draft keeps an explicitly chosen target and any New Playlist name.
A successful Add clears that draft; an old target alone is not an open draft. Playlist settings is a sheet with the full name on its
own lines and Rename/Cancel/Save beneath it; New Playlist, Add and open Rename drafts are
kept per server when a sheet closes or the app quits. Delete has no confirmation: the status
says “Playlist <name> moved to Trash” and offers the named Undo action.

Playlist Entries, History and Listening Timeline use a segmented control. Entries use native
table row dragging with insertion boundaries, with Move Up/Down (⌘⌥↑/↓) and Remove (⌘⌫) in
the Episode menu. Rewind opens a summary sheet before committing. Edit > Undo/Redo names the
latest domain edit across Playlists, Views and Subscription changes.
These edits share one session history. Failed reversals stay available for retry.
Editable text retains native text Undo. One 32-point status row is always reserved.
It shows feedback and named Undo/Redo actions without moving the content below it.
Long messages stay on one line; their full text is available on hover and to VoiceOver.
Every screen that shows edit feedback uses this row. Rewind shows only its own summary,
errors and buttons. Trash includes Restore and its retention period.


## Minor parity decisions

The Views section offers All Views and New View. A missing View returns to All Views.
An empty Views page offers New View. Empty results distinguish loading, no Subscriptions
and no matches. They offer Add podcasts, Edit View or Clear Search as appropriate.
The Playlists section has New Playlist. Each Playlist shows Clear on Played on or off.

The Podcast page uses one Search Episodes field in the toolbar. It searches only that
podcast and keeps a separate draft for each feed. The table keeps Library order for a subscribed
podcast and feed order for other podcasts, then appends any Episodes from the other source.
It has resizable columns and Add and Play on each row. A subscribed podcast has its Download Rule above the table.
No Episodes yet offers Refresh. No matches offers Clear Search.
Episode, Entry and Podcast tables disable alternating row backgrounds, including filler rows.

Return plays the selected Episode, like a double-click. In a Playlist both do what **Playing
from a Playlist** in Settings says: keep the order, unless chosen otherwise. Play from Here
and Up Next always keep it. Space plays or pauses. Editable text keeps its spaces.
Selection, opening detail, changing sections, Undo and Rewind previews never start playback.
Audio callbacks cannot start a paused player. A late end notification after Pause is ignored.
Automatic advance continues only while playback is requested.
View editing and deletion are in the Views menu. Download is in the Episode menu.
Podcast Add and Play use the same named Undo history before and after Subscribe.
Getting started appears only on the screen the app opens to, not on other Views. It is a skippable introduction with three numbered points: adding podcasts, what Views do and what Playlists hold. The wording stays visible, with no completed states, check marks or “(done)” labels. It hides once the loaded Library has a Subscription, after any open Add flow closes; subscribing never closes that flow or clears its input. Settings can reopen it until dismissed, even with Subscriptions. Loading preserves the last visibility decision and never counts as an empty Library. The first View is its landing screen; other empty Views keep their short empty state and offer **Add podcasts** when the Library is empty.

Library readers refresh after each committed sync page. A sync pass starts after a trigger
or a one-minute timeout, then a fixed two-second settling window. Each pass restarts the
timeout. Triggers during a pass request one more pass. The Listening Timeline hides samples,
finishes and edits older than 30 days from the current date. History and the Listening log stay.

The Podcast header, Unsubscribe disarming, keyboard focus, table appearance, resizing,
VoiceOver and system integration still need live check.

The View editor keeps conditions live and rename explicit, with its own Cancel and Save.
Empty Mentions and length fields have borders and say Any or No limit. Empty Show says All.
Done keeps the live changes and clears the sheet's drafts. Cancel waits for pending writes,
restores the View as it was when this sheet opened, and clears its drafts, including rename.
Cancel also removes this sheet session's edits from Undo and Redo. Other edits remain.
Cancelling a new View discards its draft without creating a View.
If a restore fails, the sheet stays open with its drafts so Cancel can be tried again.
Quitting without Done or Cancel keeps unfinished drafts for the next launch.


## Standalone Library and publisher refresh

Connecting a Standalone Device from Settings checks the server and loads its Library before
showing **Bring this Mac’s Library over?**. The preview names the server and counts added and
matched Subscriptions and Episodes, added Playlists, Entries and Positions, Played/Starred
marks, Listening log time, Views and completed downloads. Subscriptions match by feed address;
Episodes match by feed address and guid. Default merges into the server's Default Playlist.
Other Playlists and Views retain their own identities; name conflicts receive numeric suffixes.
State edits replay in their original order using the shared merge rules, including newer Position
timestamps. Saved settings and this Mac's Download Rules come too. Retained metadata for removed
Subscriptions travels with their Orphaned Episodes and permanent Listening log.

**Not now** opens the server Library and writes no transfer job. The source Library and audio
stay on this Mac. **Bring Library from this Mac…** remains in Settings for a later offer.
Disconnect and choose Start on this Mac to return to the separate source Library.

**Bring over** saves an immutable source snapshot and resumable checkpoints in this server's
local database. Publisher-independent metadata import uses the existing
`POST /api/subscriptions/bring-over`; no server API was added. Per-feed checkpoints survive
failure, including a response lost after the server accepted it. State Operations enter the
existing outbox atomically with the mapping checkpoint, keeping stable ids for deduplication.
The original source Device is registered before its Operations are pushed. Stored audio is
copied into the server Library's DownloadStore and kept as Manual Downloads, so merged rules
cannot immediately discard it. Original files remain intact. Settings shows saved counts,
partial failures and **Retry bring-over**. Accepted jobs resume on launch and ordinary sync
triggers; completed jobs never replay again. An older server without the metadata API reports
the exact missing API and keeps State pending, rather than silently losing vanished Episodes.

Standalone publisher feeds use the generic `PodList/1.0` User-Agent. ETag and Last-Modified,
check time, failure count and last error persist in `feed_state`. A 304 preserves cached metadata
and validators and clears failures. A successful replacement stores its new validators, including
clearing absent ones. Every check obeys the shared rule in feed-polling.json: a feed waits the
Library's synced **Check Feeds** interval (30 minutes unless set, never shorter) after a check, and
after failures the server's 30-minute, one-hour, two-hour exponential waits, capped at one day, if
longer. These waits survive restart. Only a new Subscription's first fetch is exempt. Each feed
fails independently and keeps its cached Episodes. A concurrent Unsubscribe stays removed when the
fetch returns. Settings › Playlists and Podcasts offers **Check feeds** and **Refresh Now**; Refresh Now,
Refresh All Feeds, a podcast's Refresh and Try again check only the feeds that are due and say when
the others were last checked ("Checked 12 minutes ago."). Periodic checks run
while the app lives, with foreground/network recovery triggers. Sleep/wake timing, real publisher
responses and the preview's layout/VoiceOver still need a live Mac check.

On macOS 27 or later, use the native trackpad pull to refresh at the top of a
View's or podcast's Episode list, or the Subscriptions list. Pull down and
release when the refresh control is ready to run **Refresh All Feeds**. The
Library status area shows progress, **Cancel Feed Refresh**, and then the result
for a few seconds, or **Retry**. The **Podcast** menu offers **Refresh All Feeds**
on all supported macOS versions.


## Agents and automation

Milestone 4c automation, with the owner’s decisions of 11 Nov 2026 recorded below.

App Intents and the Mac MCP tools share `AutomationActions` in PodListUI.
It resolves ids in the open Library. It uses the existing Episode and Playlist editing
model for every edit, including Play Now. These edits have the same named Edit > Undo
steps as the UI. Playback commands go through PlaybackController. Automation works on
a Standalone Device and on a server connection, including while the server is offline.

The actions are Play, Pause, Toggle, Back 15, Forward 30, Now Playing, Play Episode Now,
Add Episodes, Add Current Episode, list Views, list Playlists, list Episodes, Search,
Star/Unstar and Mark Played/Unplayed. Add uses the Active Playlist unless a Playlist is
chosen. Play Next and Play Last keep the supplied Episode order. Now Playing returns the
Episode, podcast, Position in seconds and Active Playlist. Lists return stable ids, counts
and pages of up to 200 results; the default page has 100. View results and Search use the
same Library rules as the UI. Playlist results keep Entry order and per-Entry Positions.
Agents cannot change connections, Empty Trash, Delete Playlist or Unsubscribe.

Episode and Playlist App Entities support lookup and text queries in Shortcuts.
App Shortcuts offer Play, Pause and Add Current Episode. Intents open the app so they use
the live session and its Undo history. Listing Episodes accepts a Playlist or a View id
from List Library. The development app bundle includes extracted App Intents metadata.
The bare SwiftPM executable alone does not register actions with Shortcuts.

By the owner’s decision of 11 Nov 2026, the MCP server is opt-in and off by default.
Settings > Automation has a plain toggle, with an explanation that any app running as
this user on this Mac can read the Library and control playback. The preference is stored
in this Mac’s UserDefaults, outside Library State, and is not synced. App Intents and
Shortcuts remain available by default, independently of MCP.

Enabling MCP starts one listener immediately. Disabling it stops the listener, closes
open connections and removes the socket; Quit does the same while retaining the preference.
When enabled, the Automation pane shows the bridge path and a copyable MCP client config.
Closing every window leaves the enabled listener running in the Dock. It uses a Unix socket
at `~/Library/Application Support/PodList/Automation/mcp.sock`. Its directory has mode 0700;
the socket has mode 0600. Both ends check the peer's user id. A lock prevents a second
app from taking the live socket. Startup removes a stale socket after a crash, including
when MCP is disabled, without disturbing another app’s live listener. There is no TCP listener.

An MCP client starts `podlist-mcp`, a transparent stdio bridge. The app must already be
running with MCP enabled. Without a listener the bridge reports that PodList is not
running or MCP is turned off in PodList Settings; the missing socket cannot distinguish
those cases reliably. The development bundle includes the bridge beside the app executable.

By the owner’s decision of 11 Nov 2026, only MCP **2026-07-28** is supported. The older
handshake protocol is heavier and is not wanted. There is no per-connection handshake
state: every request supplies its protocol version and client capabilities in `params._meta`,
with optional client identity. `initialize` is rejected with code -32022, the requested
revision and the sole supported revision, and a message explaining that PodList requires
MCP 2026-07-28. `notifications/initialized` and `ping` have no handlers. Other unsupported
revisions receive `UnsupportedProtocolVersionError` with the same single supported revision.

The server implements `server/discover`, `tools/list` and `tools/call` over newline-delimited
JSON-RPC 2.0 without external packages. Discovery advertises supported versions, capabilities
and identity. Every result includes `resultType: "complete"` and server identity in `_meta`.
Discovery and the deterministic, name-sorted tool catalog use a five-minute `ttlMs` freshness
hint and `cacheScope: "private"`. Tools advertise JSON Schema inputs and return concise
structured results. Failed actions return tool errors; malformed protocol parameters,
unknown tools and unknown methods return JSON-RPC errors. No application errors use the
spec-reserved -32020 through -32099 range. Messages are capped at 1 MiB, connections at eight,
and blocked writes time out after five minutes. Idle connections stay open.

Protocol references: [versioning](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning),
[stdio](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio),
[discovery](https://modelcontextprotocol.io/specification/2026-07-28/server/discover) and
[schema](https://modelcontextprotocol.io/specification/2026-07-28/schema).

## OPML import (12 Nov 2026)

Choose or drop a file to select it. Show its name, podcast count and how many are already in the Library. Allow another file or Cancel. Show unreadable-file errors without Import. Import starts only after pressing Import.

Show “Importing 12 of 40” and each podcast’s result: Added, Already in the Library, or Failed with a reason. Retry failed podcasts. Skip duplicates. Import and export live in Settings.

Closing Add podcasts or leaving Settings does not stop importing. Keep progress visible in Library, with access to results and retry. Say to keep the app running. Save confirmed work locally. Resume unfinished imports on next launch, skipping podcasts already in the Library.

## Library integration and round 16 polish (17 Nov 2026)

Copy PodList Link in Episode, Playlist, Views and Podcast commands uses the stable
`podlist://episode/<id>`, `podlist://playlist/<id>`, `podlist://view/<id>` and
`podlist://podcast/<encoded-feed-url>` routes. They use the most recent Library window,
open one when needed, and only navigate. Unknown/removed items explain that they may
belong to another Library. OPML document opening keeps its import preview.

The Add to PodList Service validates one selected HTTP(S) feed address and stages Add
Podcasts. It does not Subscribe. Spotlight indexes Library Episodes, Subscriptions and
Playlists on snapshot changes, removing stale items and clearing on disconnect or
Library replacement. Writes are allowed only in release or `app.podlist.uitour.*` builds;
intent donations remain release-only. App links, indexing and registration are checked
in the disposable VM system mode, independently of the visual tour.

Custom accent text uses the brand reading palette under Multicolor (#9DB1FF in Dark);
selection keeps the deep #3652D0 Dark fill. Other system accents retain the contrast
fallback. Current Entry shares its title edge and row height with other Entries; its
marker sits beside the podcast caption. Timeline Rewind appears on hover/selection,
with a persistent row accessibility action and context/menu commands. Glass sheet
footers are limited to New View/Edit View. Form labels use first baselines and popups
fill their common control column. Show Notes › Show in Window opens a bounded reading
window; Esc closes it. The sidebar Search count and redundant Podcast page subtitle
are omitted. Add to a Playlist consistently uses `text.line.last.and.arrowtriangle.forward`.
