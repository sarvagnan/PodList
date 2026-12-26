# PodList on iPad

Status, 21 December 2026: **proposed, implemented, not yet graded** (`pod-apx.29.1`). The owner chose the iPhone navigation (Tabs, `pod-apx.28.2`). This document records the iPad layout built on that decision. The owner hasn't chosen it yet. The [product behaviour](product-behaviour.md) governs playback and edits. The [iPhone design](iphone.md) governs anything this page doesn't change.

## Layouts considered

| | A. Phone tabs, widened | B. One split view (chosen) | C. Sidebar-adaptable tab bar |
|---|---|---|---|
| Shape | The iPhone's four tabs. Each tab shows its own sidebar beside the list when the window is wide | One sidebar of Search, Views, Playlists and Library, then the list, then Episode details | iPadOS tab bar that turns into a sidebar, with each View and Playlist as a nested tab |
| Narrow windows | Same as iPhone | The same split view collapses into one stack | Tab bar at the bottom |
| Problems | Two levels of navigation, tabs and then a sidebar, take space on a 13-inch screen. Stage Manager windows switch between two different hierarchies | Narrow windows lose the phone's tab bar. The sidebar does the same job | Each Library edit adds or removes tabs. Hard to fit drops, counts and context menus |

**B** follows the HIG's iPad pattern (sidebar, content, detail), and a resize can't drop state. The hierarchy never switches, so sheets, drafts, selection and the single player survive Stage Manager resizing, Split View and rotation. The sidebar keeps the phone's section order. Each section remembers its own place (list, search, scroll anchor, Episode), as each phone tab does.

## Navigation

- **Sidebar:** Search first, then Views, Playlists and Library (Subscriptions), with Getting Started when it's on. Playlists show their Entry count and mark the active one. The toolbar has Settings and an Add menu (New Playlist, New View, Add Podcast, Playlist Trash). Pull to refresh syncs, or checks feeds that are due on a Standalone Device.
- **List:** the chosen View, Playlist, podcast or Search, with the phone's headers (View count and conditions, About This Podcast, Playlist activation), the same toolbar commands (Edit View, Playlist Settings, History and Timeline, Subscription controls), Save as View, and the same empty states. An empty Playlist says Episodes can be dragged into it.
- **Details:** the phone's Episode details, with Close Details. With several Episodes selected, details summarise the selection.
- **Narrow windows** (Slide Over, narrow Split View, small Stage Manager windows) collapse to sidebar → list → details. Back returns to the same list. Selection is kept by ID.
- **Player:** one mini player below all three columns (artwork, title, Playlist, elapsed time, Back 15, Play/Pause, Forward 30). Tap it to open the phone's Now Playing drawer. The audio session is app-wide, so a window opening, closing or resizing never starts another player.

## Selection, keyboard and pointer

- A tap, click or arrow key selects one Episode and shows its details. Shift and Command clicks extend the selection without entering a mode. **Select** (**Edit** in Playlists, which also reorders) adds touch checkmarks.
- With several selected, the phone's selection bar appears below the list: Add to Playlist, Star, Unstar, Mark Played, Mark Unplayed, Download. Each action is one Undo step. A context menu on a selected row applies to the whole selection.
- Rows keep the phone's swipe actions and accessibility actions. A context menu (long press or secondary click) offers the same commands. Sidebar rows offer Open in New Window, Edit View, Play This or Make Active, History and Timeline, and Playlist Settings.
- The iPadOS menu bar and the Command-key overlay list:

| Command | Key |
|---|---|
| Views, Playlists, Library | ⌘1, ⌘2, ⌘3 |
| Search | ⌘F |
| New Playlist, New View, Add Podcast | ⇧⌘N, ⌥⌘N, ⇧⌘K |
| Open in New Window | ⌥⌘O |
| Settings | ⌘, |
| Refresh | ⌘R |
| Play Selected Episode | ⌘↩ |
| Play/Pause | Space (text fields keep Space) |
| Back 15 / Forward 30 seconds | ⌘← / ⌘→ |
| Now Playing | ⌘L |
| Undo / Redo | ⌘Z / ⇧⌘Z, through the system Undo manager the phone already uses |

  ⌘N stays with the system's New Window. Shortcuts follow the Mac app where the commands match (⌘F, ⌘L, ⌘,).

## Windows, drag and drop

- **Open in New Window** opens a View, Playlist or podcast in its own window. Each window restores its own place after Stage Manager changes and relaunch. A window applies the link it opened with only once. The Library, edits and the player are shared, so an edit in one window appears in every other.
- **Drag** one Episode, or a selection of several in list order, onto a Playlist in the sidebar, onto an open Playlist at a position, or onto an empty Playlist. Drops copy: an Episode that's already an Entry keeps its place, and each drop is one Undo step. A drag within the same Playlist moves the Entries. Views, podcasts and Search don't accept drops. A cancelled drag changes nothing. Add to Playlist, Move Up and Move Down are the non-drag alternatives. The drag type `app.podlist.episode` uses the Mac app's JSON shape.
- **OPML** import and export stay in Settings › Playlists and Podcasts, through Files, with the phone's preview before confirmation.

## Parity with iPhone

| Area | iPad | Notes |
|---|---|---|
| First run, connect, Standalone | Same screens | Shared `PodListPhoneRoot` |
| Getting Started | In the sidebar | |
| Subscriptions, Add Podcast, Unsubscribe | Same controls in the list toolbar | |
| Views: create, edit, Save as View, empty conditions | Same editor sheet | |
| Playlists: create, settings, Trash, History and Timeline, activation | Same sheets | Also from sidebar context menus |
| Entries: reorder, remove, Move Up/Down | Edit mode, context menu, drag | |
| Multi-select and batch actions | Same bar, plus pointer and keyboard selection | |
| Undo and Redo | Same inline status, plus ⌘Z | |
| Search | Its own sidebar place, ⌘F | Query kept per window |
| Episode details, chapters, show notes, share | Same view in the third column | |
| Player, Now Playing, Up Next, sleep, speed | Same drawer | One mini player under all columns |
| Playing on another Device | [Same states and buttons](iphone.md#listening) | The mini player has room for the time too. The menu bar's Controls has the buttons if the drawer is closed |
| Downloads, storage, Download Rules | Settings and Subscription controls | |
| Settings, notifications, listening stats, OPML | Same sheet, with the same list of groups and a page for each | |
| Focus filters | Same Focus history: a Focus selects its View or Playlist, and the previous place returns afterwards | |
| Incoming links, shared links, Spotlight | Same handling. Links select the destination in the sidebar | |
| Widgets, Shortcuts, Siri | Shared app session | Window targeting not yet checked |
| CarPlay | Not applicable to iPad | |

**Intentional differences:** no tab bar (the sidebar replaces it); details sit beside the list rather than pushing over it; multi-selection doesn't need Select with a pointer or keyboard; drag and drop and multiple windows exist only on iPad.

## Implementation

- `apps/apple/Sources/PodListUI/Pad/`: `PadLibrary` (split view, restoration, sheets, player, focused commands), `PadSidebar`, `PadEpisodes` and `PadEpisodeRow`, `PadCommands` (menu bar, drag payload, window link). They reuse the phone's components and navigation model (`PhoneNavigation`, `PhoneTrail`, `PhoneFocusHistory`). `PhoneLibrary` picks them when the idiom isn't phone. The iPhone path is unchanged.
- `apps/apple/Apps/iOS/PodListPhoneApp.swift`: `PadCommands` on the main window group, and a `library` window group keyed by link for Open in New Window. `Info.plist` exports `app.podlist.episode` and enables indirect pointer input.
- The iPad files sit in `PodListUI`, not `Apps/iOS`. The views they reuse are internal to `PodListUI`, and new files in `Apps/iOS` compile only after the Xcode project is regenerated.
- `apps/apple/Apps/PadTour` and `PadTourTests`: an iPad tour host with the menu bar and window group, and UI tests for the split view, keyboard, selection, drag and drop, context menus, relaunch and large text. They need two project targets (below) before they can run.

```yaml
  PodListPadTour:
    type: application
    platform: iOS
    sources: [PadTour, iOS/Assets.xcassets, Shared/Assets.xcassets]
    dependencies:
      - package: PodList
        product: PodListUI
    settings:
      base:
        PRODUCT_NAME: PodListPadTour
        # The tour fixtures load only under this identifier. This host is installed only on iPad simulators.
        PRODUCT_BUNDLE_IDENTIFIER: app.podlist.ios.uitour
        GENERATE_INFOPLIST_FILE: YES
        INFOPLIST_KEY_UILaunchScreen_Generation: YES
        INFOPLIST_KEY_UIApplicationSceneManifest_Generation: YES
        INFOPLIST_KEY_UISupportedInterfaceOrientations_iPad: "UIInterfaceOrientationPortrait UIInterfaceOrientationPortraitUpsideDown UIInterfaceOrientationLandscapeLeft UIInterfaceOrientationLandscapeRight"
        SUPPORTED_PLATFORMS: iphonesimulator
        TARGETED_DEVICE_FAMILY: "2"
        ASSETCATALOG_COMPILER_APPICON_NAME: AppIcon
        SKIP_INSTALL: YES
        OTHER_LDFLAGS: "$(inherited) $(PODLIST_IOS_CORE_LDFLAGS)"
  PodListPadTourTests:
    type: bundle.ui-testing
    platform: iOS
    sources: [PadTourTests]
    dependencies:
      - target: PodListPadTour
    settings:
      base:
        PRODUCT_NAME: PodListPadTourTests
        PRODUCT_BUNDLE_IDENTIFIER: app.podlist.ipad.uitour.tests
        GENERATE_INFOPLIST_FILE: YES
        TEST_TARGET_NAME: PodListPadTour
        SUPPORTED_PLATFORMS: iphonesimulator
        TARGETED_DEVICE_FAMILY: "2"
```

Add the scheme to the `schemes:` list, with `PodListPadTourTests` as its test target.

## Verification

- 21 December 2026: `PodListPhone` built for the iPad Pro 13-inch (M5) simulator (iOS 27.2) with the iPad shell, the app integration and the Info.plist changes. No warnings in the iPad files. Nothing has run on a simulator yet: the shared host was overloaded, so iOS builds and tests moved to the iPhone agent's Boat machines.
- The iPad tour host and tests haven't been compiled yet.
- Still to check (`pod-apx.29.6`): narrow Split View and Slide Over, free Stage Manager resizing, two windows on different lists through a shared edit and relaunch, an external display, a hardware keyboard, pointer hover and secondary click, VoiceOver, large text, cross-window drag and drop, and window targeting for widgets and Shortcuts. iPad mini and 11-inch sizes need their own runs.
