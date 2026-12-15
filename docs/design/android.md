# Android layout (v1)

The phone layout and its adaptations for foldables and tablets. Shared behaviour is authoritative in [product-behaviour.md](product-behaviour.md); [CONTEXT.md](../../CONTEXT.md) defines the domain language and [client duties](../protocol/client-duties.md) define what the client must do.

Chosen by the owner on 9 Nov 2026 from four mocked variants: **A — Separate stacks**, **B — Shared directory**, **C — Last open**, and **D — Recommended mix**, which takes A's navigation and row actions and C's Now Playing sheet. D was then revised in review so that playback is built around its controls and not around names.

Prototype (throwaway, not production code): variant D, on branch `prototype/android-phone-round-1`.

## Look

Material 3 components, Roboto through the system font, PodList blue `#2b50c8` as the seed colour, light and dark following the system. Material roles throughout, with dark surfaces toned independently and not inverted from light. Interactive targets are at least 48 × 48dp. Edge to edge.

## Window size and folds

Use a navigation rail when the window is at least 600dp wide and 320dp tall, except in tabletop posture. Other windows use a bottom bar. Selection and View editing leave the rail in place and disable its destinations. Only the bottom bar hides. The rail layout reserves the system navigation inset below the player.

`ListDetailPaneScaffold` shows the directory and its detail together when Material allows two panes, normally at 840dp of window width. At the root, the detail area asks the reader to choose a View, Playlist or podcast. The directory highlights the parent item through Episode and settings pages and exposes its selected state to accessibility services. An empty directory provides its own creation action and omits the detail prompt. Choosing it again leaves Back history unchanged. Narrowing the window keeps the current detail visible. Widening it brings the directory back alongside it. Each destination keeps its own history.

Below 480dp of window height, show one pane and keep the podcast title in the app bar. When typing in this layout, hide the mini player and give new Playlist and View editors the space used by their app bar. If the keyboard leaves less than 160dp of height, the New Playlist editor places its actions beside Name when at least 520dp wide at up to 110% type. Narrow windows and larger text keep a scrollable stack.

The detail column and the nested Entries, Chapters and Episode pages in Now Playing have a maximum width of 592dp, including 16dp margins on each side. The Library, Podcast and Episode overflow buttons announce which pane they affect. In wide tabletop layouts the directory sits above the separating fold and detail below it. Both use the same centred column so their app bars and content edges align. When the lower pane has less than 320dp of height, the Podcast page puts Search Episodes in the app bar and Show podcast details in its menu so listeners can reach Episodes immediately.

Expanded Now Playing uses the available space inside navigation. With at least 760dp of player width on a flat window, Artwork and controls sit side by side. Smaller flat windows stack them. A separating book hinge divides the two regions at the actual fold. In tabletop posture Artwork stays above the fold while controls scroll below it. Controls and setup forms are capped at 560dp for readability.

## Navigation

- Bottom bar or navigation rail with **Views · Playlists · Library**, three equal destinations. Each keeps its own back stack and place. All three use matching 24dp Material Symbols style vector pairs: outlined when unselected, filled when selected. Selected labels use onSurface and selected icons use onSecondaryContainer.
- Views and Playlists each open on a list of names. Opening one drills in; Back returns to that list. Playlists also lists Trash.
- **Top app bar actions on the three destinations:** + (new View, new Playlist, Add podcasts) and a gear for **Settings**. The gear means app Settings on these roots; the Podcast page also uses it for Subscription settings. Views and Library offer Search in their top bars as well. Show tooltips below top-bar buttons to keep their focus outlines visible.
- A single View or Playlist has Back, its name, and a pencil to edit it (the View's conditions, or the Playlist's settings).

## Episode rows

Artwork, title (wrapping; never truncated to one line), then a metadata line with podcast, Published, duration and only non-default states: In progress with time, Played, Starred and Downloaded. Unplayed stays in the accessibility state, without a visible default-state line. Trailing **Add (+)** then **Play**. List summaries/counts share an 8dp bottom gap before row padding; the Podcast page keeps its reserved loading seam inside that gap.

- Tap the title or row: Episode detail.
- Play: Play Now in the Active Playlist.
- Add opens a modal bottom sheet naming the Episode or giving the count for a batch. Its content can use up to three quarters of the window height. Choose a Playlist (Active preselected, New Playlist at the end of the list), then **Play Next** or **Play Last**.
- A secondary click opens playback, Add and selection actions at the pointer. Long press starts selection. Ctrl+A selects the whole active list while editing controls retain their own text shortcuts. Selected rows replace Artwork with checkboxes and trailing buttons disappear. A contextual top bar shows the count; a bottom action bar offers Add to Playlist, Mark Played, Star and Download. When all selected Episodes are Played or Starred, that slot offers Mark Unplayed or Unstar.
- After an action: a snackbar with Undo, above the player and navigation.
- Toggle icons show current state: outline Star and download arrow until Starred or downloaded; filled Star or downloaded check once set. Mark Played uses double checks, Mark Unplayed a replay arrow; the green check circle belongs to Subscribed. Labels name the action (Mark Played / Mark Unplayed, Download / Remove download).
- Episode metadata uses bodyMedium (14sp). Selected rows use secondaryContainer and a checkbox; the list itself never becomes a focusable accessibility node.
- On a Podcast page, failed Play/Add acquisition stays inline on the affected Episode with a named Try again action. If the row is offscreen when failure arrives, a snackbar also offers Try again, which retries and reveals that row. Page-load errors stay in the header.
- Podcast and Episode top bars have no title while the full headline is visible; the item’s name appears as soon as the headline starts scrolling under the bar. Titles allow two lines; at enlarged text sizes bars with a visible title place page actions in a separate trailing row. While the headline is visible, Back and actions share one compact row. History-only bars keep their reserved Undo inline without an empty tier. Both rows share the same scrolled container colour. Missing Artwork uses the same initials tile everywhere.

## Playlist

Entries, History and Listening Timeline tabs. The Cursor says Now playing only while playing in the Active Playlist; otherwise it says Current Entry. A leading indicator and subtle tint mark it. Just-moved Entries briefly highlight with the standard secondaryContainer role and fade; selected Entries use secondaryContainer with a checkbox. Each Entry has its own progress and visible Play from here. The drag handle is for dragging, with accessible Move up and Move down actions. Play and the menu stay inline at enlarged sizes, using labelled 48dp icon controls. The Current Entry label aligns with the title text and uses onSurfaceVariant. Titles reserve no empty line. Published, duration and podcast share a metadata line with non-default states, matching Episode rows. Both wrap naturally at large text; row padding is 8dp vertically. A separate 48dp ⋮ button labelled Entry actions opens the secondary-action menu, including Remove from this Playlist and discrete moves.

## Library

Subscriptions grouped by their Download Rule on this Device. A titleMedium/onSurface “Subscriptions” section heading introduces the list. One quiet bodyMedium/onSurfaceVariant line at the top of Subscriptions says **Grouped by Download Rule**. Each populated group has just its domain rule name (**Stream**, **When Episodes become an Entry**, **As Episodes are published**) as a titleSmall/onSurface section header. There is no per-group Download Rule eyebrow. At most one short quiet explanation may follow, but at 200% text each group preamble must remain within two rendered lines total; omit the optional explanation when the rule name wraps. Full rule explanations belong in Subscription settings. Podcasts follow beneath. Empty rules are omitted; an empty Library shows just its empty state and Add podcasts action. Search the Library lives in the top bar, matching Views. Tapping one opens its Podcast page. **Add podcasts** is in the top bar; **Select Subscriptions** follows the groups.

## Mini player

Sits above the navigation bar on every screen whenever the Active Playlist has a current Entry, including straight after launch, when it shows that Entry paused at its Position (owner, 9 Nov 2026). Audio never starts by itself. The bar is 72dp high with a progress line along its bottom edge. The controls stay together in a centred group up to 560dp wide.

Left to right: **Artwork · back 15 · Play/Pause · forward 30 · Playlist**. Controls are 48dp.

- **No names are shown** (owner, 9 Nov 2026): the show or Chapter Artwork identifies what's playing, and the controls matter more. Screen readers still announce the podcast and Episode, and the system media notification shows them.
- Play/Pause uses a tonal icon button throughout, leaving Episode detail’s Play Now as its single filled primary.
- Tapping the Artwork or the bar opens Now Playing.
- The Playlist button opens the Active Playlist, and its accessible label names that Playlist and the number of Entries after the current one.

## Now Playing

A persistent bottom sheet that expands from the mini player and leaves the navigation bar reachable. Playback errors use the snackbar only, with Try again also available on the transport control. Tapping a navigation destination collapses it. Playback continues.

Top to bottom: handle, "Now Playing · {Playlist}" and collapse; Artwork; previous Chapter, Chapter name and number, next Chapter; seek bar with Chapter ticks and elapsed/remaining; **back 15 · Play/Pause · forward 30**, the largest controls on the screen; a two-column grid of equal-width icon-over-label actions for speed, Sleep, **Episode**, **Chapters** and **Entries · N next**. Chapters uses its own chapter-list/bookmark glyph. End of Chapter is offered in Sleep only when the current Episode has Chapters; the last Chapter may stop at the Episode boundary.

In a stacked player, cap Artwork at the smallest of 320dp, 45% of the viewport height and the available width. When Artwork has its own pane, it can use up to 400dp within that pane. Keep the artwork and controls together with a 16dp gap and let controls scroll at enlarged text sizes.

The podcast and Episode names are left out here too. The Chapter name stays, because many podcasts have no Chapter Artwork. The Episode button leads to the full details.

## Back

Predictive back in this order: close any Add sheet, then nested player pages (Episode, Chapters, Entries), then collapse the player, then the normal back stack. Back never pauses or otherwise controls playback.

## Settings

A full screen reached from the gear. Sections include **Playback Settings** (Speed, Skip intro, Skip outro, Volume boost), **Your listening** (Listening stats), **Your podcasts** (Import OPML, Export OPML), **Playlists** (Keep deleted Playlists), **This Device** (Server), **Help** (Getting started). Setting values sit 8dp below their labels at every text size, including OPML. Help explains each section once; choice sheets carry longer explanations. Settings rows use text without leading icons, including OPML, so every label shares the content keyline. Appearance changes update Compose and the native window in place, keeping the same live list index and pixel offset. The application night override remains persisted for the next launch/splash. Keyboard shortcuts appear in Android’s system panel only.

## Agreed for milestone 4

Chosen by the owner on 9 Nov 2026. Prototype (throwaway, not production code): branch `prototype/android-phone-round-2`.

- **Add podcasts:** one editable field that takes a podcast name or a pasted feed address; a new query supersedes a pending search. The field uses IME Search and a trailing 48dp search icon button labelled **Find podcasts** inside the field. There is no separate Find button competing with results; Subscribe is the only filled button on this screen. Other single-field forms retain a filled commit beneath the field. The field’s clear action is the only reset, with no Discard draft command. OPML isn't here; import and export belong in Settings.
- **View editor:** one list with every condition as a row showing its value, each opening a small sheet. The View's name is renamed the same way as a Playlist's: a Name label with the value on its own lines, Rename below, then Cancel and Save. The read-only name uses titleMedium/onSurface below a quiet bodyMedium/onSurfaceVariant Name label. A live count and commit stay pinned in both New View and Edit View, replacing the bottom player and navigation chrome. Create View and Discard draft share the same footer as Done, with at least 24dp between their targets. Discard draft retains the complete form and caret durably and offers “Draft discarded” with Undo; Undo reveals the restored editor. Done during an open Rename keeps the field open and says “Save or cancel the name first”; single-field New Playlist keeps its inline commit. All Discard draft actions, including the server and Add-sheet New Playlist forms, retain a durable snapshot and offer Undo. Discard in the Add sheet keeps it open, with feedback above the commit row. Undo remains reachable.
- **Rewind:** from the Listening Timeline, a bottom sheet lists what goes back, what becomes Unplayed, what returns and what's kept. The Playlist then shows the result with Undo.
- **Playlist settings:** name, Clear on Played and Delete on one page, opened with the pencil. Delete asks nothing first (owner, 9 Nov 2026): the Playlist goes to Trash and the snackbar says "Playlist Commute moved to Trash" with Undo (owner, 10 Nov 2026). Renaming is deliberate (owner, 10 Nov 2026): the name shows as text on its own, wrapping rather than cut off when long, with a Rename button on the line below; Rename turns it into a focused full-width field with Cancel and Save on the line below. Nothing changes until Save, which offers Undo. Save stays unavailable while the name is unchanged, empty or another Playlist's name, and the field says why. An open rename survives leaving the page or the app closing, until Save or Cancel.
- **Podcast page** (owner, 10 Nov 2026): compact header with who makes the podcast, a Search Episodes bar and the Episode count. Pulling down reveals artwork and description. Before subscribing the top bar has Subscribe; once subscribed its actions are gear · green check · overflow (last, disabled while Unsubscribe is armed), and tapping the check turns it into an Unsubscribe button that a second tap confirms, with no dialog (owner, 10 Nov 2026). Gear, check and overflow sit at standard 48dp pitch. The check and pending spinner use the same 48dp slot. Arming hides the gear and expands the Unsubscribe button to the left over its space (and the hidden Undo space when enlarged text needs it); its right edge and overflow stay anchored. Disarming restores the gear at exactly its original position. Keep the Subscribe-to-pending transition synchronous with the tap, and retain the fixed header busy seam so delayed responses never move content. Keyboard shortcuts are never shown in the phone app; Undo (Ctrl+Z) and Redo (Ctrl+Shift+Z) are registered with Android's own Keyboard Shortcuts panel (Meta+/) (owner, 10 Nov 2026).
- **Subscription settings:** opened with the gear on the Podcast page. Unsubscribe isn't here. Unchanged values read Default and name what they inherit.
- **Listening stats:** one scrolling page reached from Settings, with all three periods visible at once, a 30-day chart that can be tapped and a table view. Short stat labels each have a 48dp info button revealing a concise definition beside that stat; Episodes finished also explains Rewind/Unplayed effects. There is no long About section. The selected date, per-screen Episode selections and explicit selection clears persist in the local browsing context; restoration prunes missing Episodes and never transfers a batch to another screen.
- **First run** ([ADR 0012](../adr/0012-a-device-can-work-without-a-server.md)): a Welcome screen offers **Start on this device** or **Connect to a server**. Either leads to the Getting started card above the starter Views on Views. Getting started appears only on the screen the app opens to, not on other Views. It is a skippable introduction with three numbered points: adding podcasts, what Views do and what Playlists hold. The wording stays visible, with no completed states, check marks or “(done)” labels. It hides once the loaded Library has a Subscription, after any open Add flow closes; subscribing never closes that flow or clears its input. Settings can reopen it until dismissed, even with Subscriptions. Loading preserves the last visibility decision and never counts as an empty Library. Android’s landing screen is the Views overview. Individual empty Views keep their short empty state, with **Add podcasts** when the Library is empty. Connecting a Standalone Device shows what will move before offering **Bring it over** or **Not now**, and the offer stays in Settings.
- **OPML:** a **Your podcasts** section in Settings, after Your listening, holds **Import OPML** and **Export OPML**, aligned with the other text-only Settings rows. Both use Android's file picker. Settings also accepts a single dropped content URI for an OPML file. Both import paths show the same preview before confirmation.

Undo in the top bar; Redo on the snackbar after Undo and Ctrl+Shift+Z. The reversal snackbar says “Undone: <action>”.

Success confirmations lead with the past-tense action and identify what changed: `Moved “The quiet edge…” in “Default”`, `Subscribed to Long listening`, `Created View “Night skies”`, and `Renamed Playlist to “Commute”`. Named Episode, View and Playlist titles are quoted where needed to distinguish them from the sentence. The owner-required “Playlist <name> moved to Trash” stays exact. Subscribe is filled on both the Podcast page and directory results. Rename, Delete, Mark all Played and Show table/chart use outlined Material buttons with standard padding, aligned to the content keyline; destructive actions use the error colour. Ordinary list dividers are inset and lightly toned with outlineVariant. Top bars keep one Undo slot at a fixed width before other actions, invisible and unfocusable while snackbar Undo is visible; overflow appears only for real page commands and stays last. Opening a modal dismisses earlier snackbars; new global/background messages wait until all modals close. Feedback belongs to the sheet where its action began and reserves layout space above the commit row, including when actions wrap. It never overlays option rows, fields or Done.

Loading indicators in lists keep a permanent footprint, including the Podcast header’s 4dp indicator inside the shared 8dp heading-to-row gap, so existing rows stay put. Empty states share one message and optional tonal recovery action. View condition rows use a 4dp label/value gap and 12dp vertical padding; their live-edit helper belongs under “Show Episodes where”, and Delete helpers sit 8dp below the button. Playlist tabs scroll at enlarged text sizes, with “Listening Timeline” visible and spoken.

Show notes retain publisher headings, paragraphs, numbered/bulleted lists, bold, italic and accessible links using app typography. Only http, https and mailto links are actionable. Never render remote images, scripts, embedded content or publisher styling.

## OPML import (12 Nov 2026)

Choose or drop a file to select it. Show its name, podcast count and how many are already in the Library. Allow another file or Cancel. Show unreadable-file errors without Import. Import starts only after pressing Import.

Show “Importing 12 of 40” and each podcast’s result: Added, Already in the Library, or Failed with a reason. Retry failed podcasts. Skip duplicates. Import and export live in Settings.

Closing Add podcasts or leaving Settings does not stop importing. Keep progress visible in Library, with access to results and retry. Say to keep the app running. Save confirmed work locally. Resume unfinished imports on next launch, skipping podcasts already in the Library.
