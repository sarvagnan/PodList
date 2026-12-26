# Platform clients plan

The original [platform decision](../adr/0011-a-client-per-platform-and-an-online-only-web-client.md) dates from 8 November 2026. Beads tracks platform work under `pod-apx`.

## Release status · 17 December 2026

**V1 covers native Android, native Mac and their sync server.** The current focus is testing everyday use on hardware (`pod-6jf.2`). iPhone work is paused after the [simulator tour](../ui-grade/iphone-tour.md). Its unfinished work remains deferred under `pod-apx.28`.

All 18 [cross-client sync checks](../../scripts/cross-client-sync/README.md) passed on 17 December with a fresh demo Library, an API 36 Android emulator, a Mac VM and Chromium. Playback resumed in all six directions. When Android and Mac listened offline, the newer position won and both devices contributed listening time exactly once. All three clients verified History, listening totals, finished Episodes and streaks before and after Rewind. The run exposed a Mac History pane that could stay on “Loading” after switching tabs. A regression test now covers the fix.

The run also covered Playlist edits from each client, Delete, Restore and Undo, a 500-Episode subscription across two pages, and retrying a queued edit after a protocol refusal. It used controlled network outages and generated audio. Android checked statistics from its synced local database. Web and Mac checked the displayed values. Audio quality, Bluetooth and background playback still need hardware.

Android can queue supported edits offline after a failed connection check and reports incompatible server versions before saving unsupported settings. The server serializes a new subscription's first fetch with concurrent refreshes. Mac and Web reconcile skipped and failed refreshes with the synced Library so that removed podcasts no longer appear in refresh summaries. On Mac, the Episode table skips redundant column and visible-row updates. The [Android upgrade measurement](../../apps/android/README.md#search-index-upgrade) found a long first open for very large Libraries. Testing the upgrade on hardware and keeping the Library usable during indexing are tracked under `pod-anu.4.13`.

The [Android app](../../apps/android/README.md#build-and-test) now adapts to phones, tablets and both foldable displays. The [round 41 UI audit](../../UI-GRADE.md#android-round-41--phone-tablet-and-foldable--19-december-2026) passed the Android milestone (`pod-apx.35`). Astra, Opus and Neon each scored all three layouts above 8.0 Overall on the same build. The phone now returns to the Playlist directory after Undo and keeps the keyboard closed on Podcast arrival. The [review brief](../ui-grade/android-round-41/BRIEF.md) covers the hybrid APKsim and emulator run, including the Fold cover at 200% text and in dark mode. Ctrl+F from Now Playing focuses Search and accepts typing on all three layouts. Returning to Entries keeps the keyboard closed. Keyboard Undo returns focus to New Playlist on each layout. Both paused restoration and earlier rows now reuse matching measured durations. A controlled sync interruption and retry now leave queue controls in place on all three layouts (`pod-apx.4.74`). The [functional checks](../../UI-GRADE.md#android-tablets-and-foldables--14-december-2026) cover simulated hinge geometry and emulator playback. Physical folding during playback, TalkBack, lock-screen controls, audio routing and interrupted downloads still need device checks (`pod-apx.4.6`).

The [Android search upgrade](../../apps/android/README.md#search-index-upgrade) now keeps large pre-index Libraries searchable during a resumable background rebuild. On an API 36 emulator, opening a million-Episode database took 4–6 ms across three runs, down from 48.6 seconds. Validate foreground use with playback, sync and low storage on physical hardware under `pod-6jf.2`. The [Mac release timing checks](../../apps/apple/README.md#release-timing-check-on-16-december-2026) distinguish keyboard readiness from sheet presentation. Navigation and Inspector response remain open under `pod-xyp` and `pod-apx.5.148`.

Mac and Android automated tests cover the latest playback, swipe and chapter fixes. Mac release checks still include real publisher transfers, sleep and wake, VoiceOver and media keys. Keep the Web upgrade from an installed PWA behind its separate real-device and HTTPS proxy checks (`pod-apx.2`). Other Apple targets are outside v1.

## What we're building

The table describes the intended clients and integrations. The phases below record the original delivery plan.

| Client | Stack | Screens | Local data, offline | Automation |
|---|---|---|---|---|
| Android | Kotlin, Compose, Material 3, Media3 | Phones, foldables, tablets, desktop windows, Android Auto | Yes | Media3 and app shortcuts, then exported intents, then AppFunctions |
| macOS, iOS, iPadOS | One SwiftUI codebase | iPhones including the foldable Duo, iPads, Mac windows, CarPlay | Yes | App Intents on all three; MCP server on macOS |
| Windows, Linux, other desktops | Rust and [GPUI](../../apps/gpui/README.md) | Desktop windows | Yes | MCP server and command-line tool |
| Web | Existing React screens over server APIs | Any browser window | No, online only | None |

GPUI also runs on the Mac. There we recommend the native app. Until 26 December 2026 the plan had Electron in this row ([ADR 0018](../adr/0018-gpui-replaces-electron.md)).

**Minimum versions** (current release plus the number back that the owner chose; reviewed when a new major version ships):

| Platform | Current | Minimum |
|---|---|---|
| Android | 17 (API 37) | 14 (API 34) |
| iOS, iPadOS, macOS | 27 | 26 |

The server stays the hub whenever there is one, and is optional for the apps with a local database (ADR 0012). It already applies the same domain rules as the clients and keeps the same SQLite schema (`packages/domain`, `SyncStore.ts`).

**Not a concern yet:** how the apps are installed. The owner will probably get developer accounts for both stores; emulators and simulators need neither until then. CarPlay needs an entitlement from Apple, so it waits for the Apple account. There is no switchover either: PodList has no users yet, so no phone needs moving from the PWA to the app.

## Repository layout

Everything stays in this repository, with the native apps in `apps/android` and `apps/apple`. They are ordinary Gradle and Xcode projects outside the pnpm workspace.

Comparable projects are split on this:

| Separate repository per platform | One repository |
|---|---|
| Signal, Element X, Pocket Casts, Bitwarden (mobile apps apart; web, desktop and CLI together), Home Assistant, Nextcloud, Audiobookshelf | Immich (server, web, mobile and generated OpenAPI), Firefox (desktop, Android and iOS) |

Separate repositories mostly suit separate teams with their own contributors and release schedules. PodList has one owner, and what ties its clients together is the contract: the vectors, schema and domain rules. In one repository, a protocol change and the matching change in every client land in one commit and are checked together. Across repositories, the vectors would need versioning and publishing, and each client would drift until someone updated it.

The usual costs of one repository are handled by each client having its own build and release tags, and by CI running only what a change touches. **The exception is `packages/domain`: any change there runs every client's vector tests.** Splitting a client out later is cheap, because `git filter-repo` keeps its history.

## What already exists

- **The sync contract:** clients push operations and pull everyone else's (`/sync/push`, `/sync/pull`), and pull catalogue changes (`/library/changes`).
- **The rules a native client must reimplement:** about 840 lines of TypeScript (`State`, `PlaylistRules`, `PlayedRules`, `TimelineRules`, `ViewQuery`, `Listening`).
- **[Shared conformance vectors](../../packages/domain/protocol)** cover sync, View filtering, listening and server replay (ADR 0007).
- **The product design:** about 10,000 lines of React and `docs/design/product-behaviour.md`. These describe what the product does. They are not a layout for the native apps to copy.
- **Toolchains on this Mac:** Xcode 27.2 with an iPhone Duo simulator, and the Android SDK with API 37 and emulator profiles for phones, foldables, tablets and resizable desktop windows.

## Platform conventions

Native apps are only worth their cost if they feel native, so each one follows its own platform. What the clients share is **what the product does**. What differs is **how it's presented**.

**Shared across every client:** the domain language (`CONTEXT.md`), the rules and sync, the features, and behaviour decisions such as Unsubscribe asking first and still offering Undo afterwards.

**Each platform decides for itself:** navigation, components, gestures, type, and where each action lives.

| | Android | iPhone | iPad | Mac |
|---|---|---|---|---|
| Follows | Material 3 | Human Interface Guidelines | Human Interface Guidelines | Human Interface Guidelines |
| Navigation | Bar on compact windows, rail on wider ones; predictive back | Tab bar and navigation stacks | Sidebar, split view | Sidebar and window toolbar |
| Row actions | Long press to select, contextual bar, swipe | Swipe actions, long-press context menu | Those, plus pointer hover and right-click | Right-click, full menu bar, keyboard shortcuts |
| Undo | Snackbar with Undo | Inline confirmation, shake to undo | Inline confirmation, ⌘Z | Edit menu, ⌘Z |
| Sheets and panels | Bottom sheets, side sheets | Sheets with detents | Popovers and sheets | Popovers, separate Settings window |
| System integration | Edge to edge, media notification, Android Auto | Dynamic Type, lock screen, CarPlay | Stage Manager, external keyboard | Media keys, multiple windows |

Shared behaviour lives in `docs/design/product-behaviour.md`, and each platform has its own layout document, starting with `web-layout.md`. Each platform's first screens are mocked and chosen the same way the web layout was.

**Look (owner, 8 Nov 2026):** native apps use platform components and system fonts (Roboto, San Francisco), keep PodList's blue as the accent, and have dark mode from the start. Inter and Space Grotesk remain web decisions. The web dark theme is not designed yet; that is an open design item, not a decision to stay light (corrected 12 Nov 2026).

Each client gets its own UI grading, as its own target. The brief names that platform's guidelines, so Platform fit means fit with Material or the HIG, and the flow runs cover every screen size below.

## Screen sizes

The available window and fold posture determine the [Android layout](../design/android.md). The Apple targets share domain and data code.

**Android** is one adaptive app:

- **Phones:** compact windows, single pane.
- **Foldables:** the outer and inner screens, keeping your place when folding or unfolding. Tabletop posture puts the artwork above the fold and the controls below it on Now Playing.
- **Tablets:** portrait and landscape, with list and detail side by side at expanded width, built on `NavigationSuiteScaffold` and `ListDetailPaneScaffold`.
- **Split screen and desktop windows:** any size, with keyboard, mouse and right-click.
- **Android Auto:** through Media3.

Android 17 ignores orientation and resizing locks on large screens, so this is required anyway when targeting API 37. Phase 1 is checked on phone profiles; phase 3 adds the foldable, tablet and resizable ones.

**Apple** is one SwiftUI codebase:

- **iPhone:** from the smallest supported size to the Pro Max.
- **iPhone Duo:** a 5.4-inch outer and a 7.6-inch inner screen, keeping your place on folding. The inner screen uses the wider layout.
- **iPad:** every size, in freely resizable windows.
- **Mac:** resizable windows.
- **CarPlay:** an audio scene in the iPhone app (pod-apx.21), which runs once the entitlement is granted.

Layouts collapse through `NavigationSplitView` and size classes. Phase 2 is checked on Mac windows; phase 3 adds the small iPhone, Duo and iPad targets.

## Phases

### 0. Make the contract complete (first, and everything depends on it)

Native clients are only as correct as this contract.

- Audit the vectors against every `Operation.Change`; add what's missing.
- Add vectors for View filtering and sorting, which are SQL in TypeScript today, and for how listening time is measured.
- Publish the HTTP API as a generated OpenAPI file next to the JSON Schema.
- Write down the client's duties: Device registration, sync triggers, Position reporting, the Played threshold, and direct streaming with server fallback (ADR 0009).

### 1. Android phone

Each milestone is usable on its own.

1. Project in `apps/android`, native SQLite with the shared schema, the rules passing every vector.
2. Android layout document and chosen mock-ups; sync and read-only Library, Views and Playlists.
3. Playback (Media3: background, lock screen, Android Auto), downloads and Download Rules.
4. Every remaining screen, including Rewind and Listening stats; app shortcuts.
5. Parity check and regrade as an Android phone target. Exported intents follow; AppFunctions once out of preview.

### 2. Mac desktop

The same milestones in SwiftUI, in `apps/apple`. The project is set up as one multiplatform codebase, but only macOS is built out here.

1. Project, native SQLite, the rules passing every vector.
2. Mac layout document and chosen mock-ups; sync and read-only Library, Views and Playlists in resizable windows.
3. Playback (background, media keys, Now Playing), downloads and Download Rules.
4. Every remaining screen; native menus and keyboard shortcuts; App Intents; the MCP server.
5. Parity check and regrade as a Mac target.

### 3. The other screen sizes

Android foldables and tablets came first in this phase (`pod-apx.32`).

- Android now uses the same navigation stacks across phones, tablets and foldables. Desktop pointer, keyboard and window behaviour still need separate evaluation.
- Apple has [initial builds](../../apps/apple/README.md#iphone-ipad-apple-tv-and-carplay) for iPhone, iPad, Apple TV and CarPlay. CarPlay requires an entitlement for use in a vehicle.

Each new size gets its layout document, mock-ups and regrade.

### 4. Web client goes online-only

- A data-layer seam in `packages/web` with server-backed reads. Everything in `app/data.ts` moves behind it.
- New server read APIs. The server can run the same View compiler, so these are small: Views, filters, counts, Episode detail, stats, State.
- Live updates from the server so open tabs stay current.
- Many tabs, with Play in one stopping the others (`BroadcastChannel`).
- Remove the service worker, install manifest and tab lock from the web build.

The online client is implemented. Rollout still requires validating migration of pending offline work from the old PWA (`pod-apx.2`).

### 5. GPUI for other desktops

Windows and Linux packages, and the MCP server. [GPUI](../../apps/gpui/README.md) has both and replaces Electron ([ADR 0018](../adr/0018-gpui-replaces-electron.md)). Checking them on real Windows and Linux machines is separate work (`pod-apx.45`).

## Risks

- **Four UI codebases.** Every future feature is built up to four times, and each platform's layout document has to be kept current.
- **Rule drift between languages.** Vector coverage is the defence, which is why phase 0 comes first.
- **Scale.** Two full native apps, each across many screen sizes, are far more work than anything done so far on this project.
- **The tailnet.** Native apps reach the server over Tailscale as the PWA does (ADR 0004), so Tailscale is needed on each device for sync.

## Not on the roadmap

Watches and Vision Pro remain out of scope. The initial Apple TV target is covered in phase 3.
