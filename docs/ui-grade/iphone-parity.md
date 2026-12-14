# iPhone parity baseline

14 December 2026 · PodListPhone at `e4624365be03` · `pod-apx.28.1`

The iPhone can browse a populated Library and play an Episode. A listener starting with an empty Library cannot yet build a saved View or manage multiple Playlists from the phone. Those two journeys are the first measure of product parity.

This review compares the [product contract](../design/product-behaviour.md), [offline client duties](../protocol/client-duties.md) and [platform plan](../plans/platform-clients.md) with the iPhone target. It records the starting point for grading. The Mac tour, shared Swift tests and simulator builds do not establish an iPhone grade. Issue numbers below are children of `pod-apx.28` unless fully qualified.

## Evidence

On an iPhone 18 Pro simulator running iOS 27.2, an isolated copy of the build connected to the local demo server. Playing a second Episode and choosing Undo Play Now returned to the original Episode paused at 12:34. Repeating from active playback returned to that Episode at 12:42 and it advanced to 12:50. The [shared regression test](../../apps/apple/Tests/PodListUITests/PlaybackControllerTests.swift#L315) also exercises Redo. The demo audio is silent. This checks displayed state and progress, not audible output or handling of interruptions.

Other findings below come from inspecting the phone entry points and their shared implementations. A visible control is evidence of an available action. A complete journey still needs a flow test.

## What a listener can do

| Journey | Current phone behavior and limit | Evidence | Beads |
| --- | --- | --- | --- |
| Start and connect | Server and Standalone choices exist. No phone controls for switching Libraries, previewing a migration, or reopening the introduction. | [Welcome](../../apps/apple/Sources/PodListUI/Compact/CompactViews.swift#L48), [phone settings](../../apps/apple/Sources/PodListUI/Compact/PhoneLibrary.swift#L158) | .4, .5 |
| Find an Episode | Browse existing Views, Playlists and Subscriptions. The [page size](../../apps/apple/Sources/PodListUI/LibraryBrowse.swift#L147) is 200 and the only [range read](../../apps/apple/Sources/PodListUI/LibraryBrowse.swift#L216) starts at zero. There is no phone Search, View editor or batch selection. | [Sidebar and list](../../apps/apple/Sources/PodListUI/Compact/PhoneLibrary.swift#L218) | .3, .6, .8 |
| Queue an Episode | Play from a Playlist or Play Now elsewhere. Add to Playlist preselects the active target and always appends. No Next or new Playlist choice. Row actions include Star, Played, Download and edit reversal. | [Commands](../../apps/apple/Sources/PodListUI/Compact/PhoneEpisodeCommands.swift#L20), [picker](../../apps/apple/Sources/PodListUI/Compact/PhoneEpisodeActions.swift#L69) | .7, .8, pod-uom, pod-amn |
| Inspect an Episode | The screen shows artwork, title, metadata, notes and Play. Missing per-Playlist positions, chapter navigation and the remaining direct actions. | [Details](../../apps/apple/Sources/PodListUI/Compact/PhoneLibrary.swift#L284) | .9 |
| Manage listening | Existing Playlists open as lists. Creation, settings, reordering, removal, Trash, History, Timeline and Rewind have no dedicated phone surfaces. | [Phone navigation](../../apps/apple/Sources/PodListUI/Compact/PhoneLibrary.swift#L25) | .10, .11 |
| Control playback | The mini player opens a sheet with seek, skips, times and play/pause. Speed, sleep, chapters, Up Next, switching and retry need controls. Keep detail and queue navigation inside the drawer. | [Player](../../apps/apple/Sources/PodListUI/Compact/CompactViews.swift#L145), [shared controller](../../apps/apple/Sources/PodListUI/PlaybackController.swift#L274) | .12, .16 |
| Manage podcasts | Standalone can add by URL. Sidebar pull refreshes Standalone feeds or syncs a connected Library. The phone lacks directory search, full podcast pages, per-feed controls and unsubscribe. | [Root actions](../../apps/apple/Sources/PodListUI/Compact/PhoneLibrary.swift#L45) | .13, pod-7hh |
| Listen offline | Shared transfers and manual row commands exist. The phone lacks a rule editor, storage management and adequate progress and failure feedback. | [Download setup](../../apps/apple/Sources/PodListUI/ApplicationModel.swift#L419), [transfer recovery](../../apps/apple/Sources/PodListData/AudioDownloadTransport.swift#L31) | .14, pod-al1, pod-jld |
| Change preferences | Swipe and feed interval controls exist. Missing playback defaults, Subscription overrides, retention, OPML, Listening stats and Getting started. | [Settings](../../apps/apple/Sources/PodListUI/Compact/PhoneLibrary.swift#L158) | .13, .15 |
| Use iOS services | The app declares background audio and a CarPlay scene. System metadata and transport commands are wired. Mac App Intents do not make the iOS target discoverable. | [Scene](../../apps/apple/Apps/iOS/PodListPhoneApp.swift), [media commands](../../apps/apple/Sources/PodListUI/SystemPlayback.swift#L34), [targets](../../apps/apple/Apps/project.yml) | .16–.21, pod-apx.7, pod-apx.12, pod-apx.25 |

## Acceptance runs

Use a disposable Library and seeded server. Capture the visible result, accessibility tree and persisted state after relaunch. Record the build, fixture, OS, device, appearance and text size with each run.

1. **First run and sync.** Start offline, subscribe by feed, create a View, preview bringing the Library to a server, cancel and then accept. Confirm Device identity, pending edits, cursors and Library isolation across restart. Interrupt a push and reconnect. A second client sees each edit once. The shared [sync client](../../apps/apple/Sources/PodListData/SyncClient.swift#L134) handles protocol work. Exercise it through the app lifecycle.
2. **Finding and queueing.** Find a show-note match, save a filtered View, change its order and limit, scroll past 200 and select across pages. Add Next in a different Playlist without switching playback. Repeat with Last and a new Playlist. Check that a duplicate moves once, Undo restores the order and a reload keeps the selection coherent.
3. **Independent listening.** Give the same Episode different positions in two Playlists. Switch, seek, interrupt, resume and finish. Check the threshold separately from advancing at the actual end. Verify speed and sleep scope, chapter boundaries, per-Entry positions, History, Rewind preview and permanent Listening totals on both Devices.
4. **Library and audio.** Import OPML with a duplicate and a failing feed. Recover the failed item. Exercise rule-driven and manual downloads, app suspension, offline replay, direct streaming with the server unavailable, fallback and retry. Check that unsubscribing takes two taps on the same control, preserves retained Episodes and supports Undo.
5. **Phone experience.** Run on small and large phones, narrow and wide layouts, and through transitions. Check VoiceOver actions, Voice Control, Dynamic Type, contrast, Reduce Motion, light and dark appearance, keyboard dismissal, target sizes and performance on a large Library. Recheck long lists during incoming edits.
6. **Hardware and distribution.** Record signed-build coverage for Lock Screen, Control Center, Bluetooth, headphone disconnection, Siri, calls, AirPlay, widgets, background transfers and power use. Track CarPlay entitlement and vehicle tests separately. Mark unavailable hardware explicitly.

The [grading process](../../UI-GRADE.md#method) uses the same evidence for independent assessments. Track the build, flow evidence and grading rounds in .21, .22 and .23. Keep iPad, CarPlay and Apple TV findings distinct.
