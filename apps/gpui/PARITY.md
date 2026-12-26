# GPUI and the web client

The reference for GPUI is the [web client](../../packages/web). Until 26 December 2026 it was that client's desktop build in Electron, which GPUI has replaced ([ADR 0018](../../docs/adr/0018-gpui-replaces-electron.md)). The native Mac app remains a separate client. This comparison covers the working tree on 21 December 2026.

## Desktop workflows

| Area | GPUI behavior |
| --- | --- |
| Window | One main window. Close hides the window while playback continues. Quit flushes the session. The 225 px sidebar and 400 px inspector can be hidden. Drag the inspector divider between 260 and 440 px, use its arrow keys or double-click to reset. |
| Browsing | Views, Playlists, Podcasts, Downloads, Library, Search and Trash. The sidebar shows unplayed counts. A search can become a View or continue in the Podcast directory. |
| Episode rows | Paged lists, artwork, progress, keyboard selection, ranges, Select All across pages, drag to Playlist and swipe actions. Type a title prefix to jump, then use the left and right arrows for row actions. The inspector renders formatted show notes and opens HTTP and HTTPS links. |
| Views | Edit Published dates, Podcasts, Mentions, Played, Starred, Playlist membership, exact durations, sort and limit. Delete a View with Undo. Trash holds Playlists. |
| Editing | Selection, clipboard, cursor placement, dragging, word movement, keyboard editing and IME composition. Unsaved names and View text fields persist per Library. Pairing prompts and searches are excluded from drafts. |
| Playlists | Entries, History and Listening Timeline, active selection, names, Clear on Played, Trash, Restore and permanent deletion. Rewind previews what changes. Show Restored Entries is available from Edit and the list header after a restoration. |
| Up next | Browse alongside a target Playlist, switch the target and open an Entry without changing the list selection. Move an Entry by dragging its handle or with its arrow keys. The drawer follows the playing Playlist. Edit controls observe the Library's edit state. Connected Libraries accept offline edits for replay. |
| Podcasts | Group subscriptions by Download Rule in a virtualized list with artwork. Choose Rule on one row or tick several Podcasts to change them together. Mark all Played and Unsubscribe both support Undo. Speed, boost, audio and outro changes apply to the playing Podcast. Intro skip takes effect at the next start. |
| Feeds | Refresh one Podcast or all feeds with status, cancellation and retry. Review OPML before importing, see each result and retry just the failures. Preview a directory result and its Episodes before subscribing. |
| Playback | Floating bar, chapter artwork with Episode fallback, seek, skip, rate for all podcasts or this one, Sleep and Now Playing with Chapters, show notes and queue. Chapter Sleep follows the current Chapter after a seek. In the last Chapter it stops at Episode end. |
| Playing across Devices | The bar and Now Playing show what another Device plays, with Control and Move here, Continue here for one that stopped answering, the jump to where it was, and the question on Play. Rows, menus, the keyboard, media keys, MCP and `podlist` all go through the shared rules. While another Device plays and isn't controlled, everything but Play is off. Nothing of it shows with an older server. |
| Settings | A tab for each [shared group](../../docs/design/product-behaviour.md#settings-and-listening-stats). Playback has where Play puts an Episode, Resume with context, loading ahead and Sound. Appearance has theme, contrast, motion and text size. Automation has the MCP server and the command-line tool. Listening statistics cover the week, month and all time, current and longest streaks, recent days and top Podcasts. |
| Devices and migration | Pair a server, list and manage Devices, invite with a link or QR code, revoke access and preview bringing a local Library into a server. Transfer checkpoints support resumption. Device management requires the appropriate server permissions. |
| Desktop integration | Native menus with Cut, Copy, Paste, field-specific Undo and Redo, named Library Undo and Redo, checked playback choices, Saved Views, Podcast, Window and Help. OPML files, drop and PodList links. The opt-in MCP bridge exposes the same 16 tool names and input schemas as the Mac app, with an additional optional Playlist id for play_episode. |

## Differences that matter

- GPUI uses system typography and native controls. It keeps the desktop sidebar and sheet model at narrow widths. At 520 px the web app switches to its phone tab bar. GPUI wraps the player controls and opens the sidebar on demand. At 900 px the inspector opens over the list. At 1440 px it sits beside it.
- The shortcut for New Playlist is ⌘N and New View is ⇧⌘N, following the web shortcut sheet. On Windows and Linux use Ctrl in place of ⌘.
- macOS display preferences can increase contrast and reduce motion automatically. The GPUI preferences also offer these choices on other systems.
- Device management is a modal in the Library window. The SwiftUI client's App Intents, Share extension and Spotlight integration belong to that app. GPUI also has no tray icon, desktop search or second Library window.

## Moving a standalone Library

Bring Over previews the merge before writing to a server. Feed addresses and Episode GUIDs match existing content. The transfer keeps the local Library, copies downloaded files and resumes after interruption. A local SQLite journal records Playlist operations with each save, independently of the sync outbox. Replaying those operations carries History, the Listening Timeline and edit order. Daily listening totals transfer once.

Older standalone databases supply a starting snapshot. Existing Entries, positions and current settings transfer, but the snapshot cannot reconstruct the exact sequence of earlier listens or edits. If an older build writes changes without a journal, the next transfer uses the current snapshot.

## Evidence and limits

Run the [verification commands](README.md#verification) with an isolated profile. The debug test target enables GPUI's selector geometry for simulated mouse, drag and keyboard tests. Release builds omit these selectors. The integration script starts a disposable Node server, exercises the packaged app and MCP bridge, then takes the server connection offline and verifies edits on both sides after reconnecting. The optional render pass draws fixture screens independently of those live session checks.

The 21 December Mac run covered 78 Metal frames. Mac readbacks and web fixture captures were compared at 1440, 900 and 520 px. Different fixture data and the differences above prevent a pixel match. A render pass checks whether the app can draw each state. It does not prove that every control works.

Automated interaction tests cover drag and keyboard reorder, restored Entries, field selection, clipboard actions and Japanese, Chinese and accented text passed to the input handler. These run with simulated input. Still to do: validate the packaged app on each supported OS, including screen-reader speech and focus order, OS input methods, file and link registration, credentials and media keys. The automated checks use temporary data, muted playback and local services. Live accounts and real-world migration have separate risks.
