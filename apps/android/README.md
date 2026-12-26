# PodList for Android

An ordinary Gradle project, outside the pnpm workspace. `:domain` is pure Kotlin/JVM
and owns wire models, Played/Position/listening accounting, sleep and advancement
policy, and download planning. `:data` owns bundled SQLite, the shared schema and
View compiler, atomic edits, HTTP transport, sync, publisher feed parsing/refresh,
iTunes directory search, OPML, audio metadata and atomic private-file commits. `:app` connects these to Compose, Media3 and WorkManager.
Android 14 (API 34) is the minimum.

The owner-approved compact phone layout D uses Material 3, system fonts, edge to
edge, PodList blue (`#2b50c8`) and system dark mode. Views, Playlists and Library keep
independent navigation stacks through `NavigationSuiteScaffold` and the predictive
`NavigableListDetailPaneScaffold` wrapper around `ListDetailPaneScaffold`. Browsing
context (destination, stacks, Playlist tab, Search, stats presentation and scroll
anchors) is stored per local Library, restored on cold launch and validated against
retained objects. Missing routes fall back through their stack without starting audio.

The [adaptive layout](../../docs/design/android.md#window-size-and-folds) uses
the same destination stacks on a phone, a foldable and a tablet. Resizing keeps
the current detail open. Expanded windows show its directory alongside it,
with the parent still selected when you open an Episode. Compact-height phones
use a single pane. In short landscape windows New Playlist and New View put
their actions beside the name field when there is room above the keyboard.
Compose handles orientation and window-size changes in the running Activity
so the player, loaded Episodes and editor selection survive the turn.
Opening or closing a foldable keeps the current route and its Back history.
Near the end of an Episode list, the taller display can add up to 64dp below
the last row to keep the reading position steady. For larger changes the list
fills the available space and restores the original position on return,
unless the listener scrolled or the results changed.
Wide tabletop windows place the
directory above the hinge and detail below it in matching columns. A short lower pane moves podcast
search into the app bar. When the destinations fit above the hinge, the rail
frees the lower pane for Episodes. The rail keeps its space during selection
and View editing, except while a compact-height keyboard is open.
Now Playing separates Artwork and controls across a book or tabletop hinge.
On a flat display they sit side by side when the player has at least 760dp.

The 72dp mini player shows Artwork, back 15, Play/Pause, forward 30 and Active
Playlist. Its 48dp controls form a centred group up to 560dp wide. The progress
line clears the system navigation area. The expanded player and wide mini
player show the Episode and podcast names. The compact mini player keeps
them in its accessible description. The persistent player sheet lives inside the navigation content
bounds, keeping the bottom destinations reachable. It has Chapter navigation,
Chapter ticks, 80dp skip and 112dp wide Play controls, global and per-podcast speed, sleep,
and nested Episode, Chapters and Entries pages. Show notes opens Episode details
and displays the date and duration under the action label. These pages use the same 592dp
maximum column width as other detail pages. The loaded Episode uses the player’s
media duration when available. Each Playlist keeps its own Position. Back closes Add, then a player
page, then the player, then the destination stack, without controlling audio.

When neither the feed nor the player knows the duration, Now Playing shows
elapsed time and “Duration unknown”. The seek slider appears once a length is available.
While scrubbing, elapsed and remaining time preview the requested position.
Release sends one seek for the Episode where the gesture began. Media3 uses
the MP3's native seek information when available and builds a frame index
as it reads otherwise unseekable MP3 streams. Seeking past that index can
require reading the intervening audio. If the prepared stream still cannot
seek, the player keeps its place and suggests downloading the Episode.

A secondary click on an Episode opens its action menu. Long press starts
selection and Ctrl+A selects all rows in that list. The Add sheet identifies
the Episode or batch and offers New Playlist, Play Next and Play Last with the
Active Playlist preselected. New Playlist + Add commits atomically to the
outbox. Entries support Play from here (or Play now, when Settings > Playback >
Playing from a Playlist moves the Episode), drag/discrete moves and Switch Playlist;
Add and move offer Undo. While dragging, neighbouring Entries move aside to preview
the order. Dropping saves one move and cancelling restores the previous order.
Swipe an Entry partway left to reveal Add and Remove. Swipe fully left and
release to remove it from this Playlist with Undo. Drag back before release to
cancel removal. The same gestures are available in Now Playing. Other
Episode lists use the swipe actions chosen in Settings.
Playlists include Entries, History and Listening Timeline.
Episode detail includes Artwork, metadata, show notes, Chapters, Played/Star,
Manual Download, In your Playlists and each Entry's Resume action. Library's + opens
Add podcasts for directory search or a pasted feed address. Results keep the input
and remain open after Subscribe. Pencils open the View editor, Playlist settings and
Subscription settings; gears always open app Settings.

The agreed round-2 View editor has all seven condition rows, Sort and Show, each
opening a Material bottom sheet. Published ranges use the native Material date
picker. Valid edits apply immediately; reversed ranges retain the input and explain
the error without recording invalid Operations. The matching count and Undo stay
above the player. Search uses the same SQLite View compiler and can become a named
View. Playlist creation validates blank and duplicate names; Delete, Trash Restore,
Clear on Played and selection actions offer Undo. The Default Playlist exposes only
Clear on Played.

Subscription settings contains this Device's Download Rule, its optional positive
cap, Played threshold and individual Playback Settings overrides. Default values
show what they inherit; changed values carry a neutral “Changed” label. Pending server overrides
also affect local playback before sync. Mark all Played offers Undo. Unsubscribe
explains Orphaned Episodes and stored downloads, shows a working status during the
request, then offers Undo, Redo and retry.

Listening Timeline groups stretches, finishes and deliberate edits, newest first.
Rewind previews the target Entry/Position, Unplayed Episodes, restored Entries and
kept edits in the agreed summary sheet. Rewind and Undo serialize behind the player's
final sample and reload the target paused; they leave the permanent Listening log
alone. Existing shared Rewind vectors still exercise the reducer.

The gear opens Settings with the mini player and navigation bar or rail still available.
No tab is highlighted. Choosing a tab leaves Settings and restores that tab's page.
Back from a group returns to Settings, Back from Listening stats returns to Help, then
Back restores the page that opened Settings.

Settings lists Playback, Playlists and Podcasts, Appearance, Server, Automation and Help,
the groups every client shares. Each opens a page. On a wide window the list stays beside
it. An OPML file dropped anywhere in Settings opens under Playlists and Podcasts.
Listening stats shows all three periods, the current Listening streak, 30 daily
bars, a table and top podcasts. All 30 bars fit in one overview; tap a day or use
the 48dp previous/next day controls for details, with the table as an alternative. Period tiles
stack at large font scales. OPML uses Android OpenDocument/CreateDocument and LibrarySource's server
or Standalone Device implementation; partial imports list failures and retry just
those addresses. Imports, exports and their results survive Activity rotation. The launcher exposes Views, Playlists and Library shortcuts.

Long press selects Episode rows in a View, Search, Subscription or Playlist. Checkboxes
replace Artwork, trailing actions disappear, and the contextual app bar exposes Add,
Mark Played, Star and Download. Bulk Next/Last preserves displayed order. Library also
provides Select Subscriptions for changing this Device's Download Rules together.

## Playback and downloads

`PlaybackService` is a Media3 foreground `MediaLibraryService`. ExoPlayer handles
background audio, becoming noisy and wake locks. `PlaybackFocus` handles audio focus. MediaSession supplies
lock-screen/media notifications with Episode and podcast names, back 15 / forward
30 commands, and an Android Auto tree of Playlists → Entries. Library subscriptions
are invalidated after local State/Library changes. Media buttons can resume the
saved Active Playlist. No new emulator or Android Auto checks have been performed for Standalone Device support.

Compose screens collect UI state while their lifecycle is at least STARTED.
When the Activity stops, the player stops updating its progress bar and Sleep
countdown. The service continues playback, timer enforcement and listening
reports. On return, the UI reads the latest position and library revision.

`ScreenData.read` takes ownership of the fresh rows from one database snapshot.
Subscription overrides and refresh timestamps are applied before the rows leave
the database. Keep these results private to the read until publication. The
constructor and `copy` still snapshot rows supplied by other callers.

Playback decisions come from the Rust contract that every client shares
(`packages/core/src/domain/playback_contract.rs`). `PlaybackCoordinator` sends it each command and
each thing the player says, one at a time, and carries out its numbered answers. It stores the final
Position and Played before asking for the next Entry. The contract decides which player events still
count, the 15-second and explicit reports, Played, the end of an Entry, Sleep, and when to prefetch.
`Media3Transport` runs its commands on ExoPlayer and marks each player event with the newest command
taken, so late events from before a seek or load are ignored. It keeps the publisher/proxy fallback,
the buffering timeout and Skip outro's end. `PlaybackPolicy` selects the Entry to load, its intro
Position, Subscription overrides and Artwork.

### One Device plays at a time

The rules and the live connection are the shared library's `CorePlaying`
([what an app has to do](../../docs/design/playing-across-devices.md#what-an-app-has-to-do)).

- **`PlayingDevices`** holds the connection to them. Every way to play sends a press there: rows, the
  player's buttons, shortcuts, and through the session's `ForwardingPlayer` the notification,
  headphones, a car and an assistant, which can't be asked a question. Only the answer `Start` reaches
  `PlaybackService.startSound`, the one place where sound starts. In a build with
  `-PpodlistRustLibrary=false`, and until Rust has the Library, `Alone` answers every press with Start at
  once, and nothing about other Devices shows.
- **Speed.** An answer comes from memory, without asking the server first. `Start` for what is
  already loaded doesn't wait for a database write either: that cost 0.3 s on the first Play after a
  launch. Android's audio log says how long a tap takes: the numbers are in pod-apx.31.3.
- **When it is connected** is up to the library: on screen, while something plays, and for a minute after
  a pause. It needs no permission and no other foreground service type. In the background it depends on
  the playback service, so the app says nothing about other Devices there while it is paused.
- **Moves.** `PlaybackPreparation` gets the Episode ready in a second, silent ExoPlayer that shares the
  stream cache. The real player then loads it at the exact place the other Device stopped.
- **Audio focus.** Media3 would go on by itself when a call ends, and by then playback may have moved. So
  the service asks for focus itself, keeps it during a short interruption, and then sends
  `WantsToResume`. It stays in the foreground meanwhile, or Android wouldn't let it start again.
- **Headphones that are pulled out.** ExoPlayer pauses for "becoming noisy", which Android says only while
  something plays. `PlaybackOutputs` watches the audio devices for the rest of the time, so nothing starts
  on the speaker after a call or when playback moves here.
- **Controlling.** `OtherDevicePlayer` takes the real player's place in the media session. What is picked
  in a car or by voice then goes to that Device. Media3 sets the item first and asks to play next, but not
  always when something plays already, so in that case setting it is the press. `PlayingDevices.view` has
  Play or Pause as it was pressed last until that Device has done it, so the app, the notification and a
  car all show it, and the next press means the opposite.
- **Another Library, or pairing again.** Ending a connection waits up to a second for the server, so that
  happens on its own thread. From the moment a Library closes, no answer of the rules reaches the
  player (`PlayingDevices.leaving`). Pairing again with the same server makes a new connection, because
  one keeps the token it started with.
- **Play choices** are in the shared State. `AppModel.carryPlayChoices` brings what this Device had chosen
  there once, after a complete sync, unless another Device chose first. A choice that the server
  refuses because it is too old, as far as the app knows, makes the next sync ask for its version again. If it was
  updated, that choice is the newest and counts for all Devices.
- **A saved speed** that changes elsewhere applies to what is loaded. One that came along when playback
  moved here stays until then.

`PlayingDevicesTest` runs the real service with the rules' answers written out, and
`ServerConnectionTest` the app with a server that was updated or paired with again. The rules have
their own fixture (`playing-device.json`, in `RustCoreBridgeTest`).

Another Device's Position is adopted while paused without echoing an Operation. A newly observed
Played fact also switches the loaded Episode to listening-only reporting.
The speed slider previews the rate and remaining time while dragging and changes
playback once on release. Presets and step buttons apply immediately. The player
saves each choice in order and respects per-podcast overrides. Media3 drains the
current audio processors before changing speed. An empty poll must preserve any
pending PCM tail, and an empty drain must signal completion to the speed processor.
Native Volume boost uses the
platform LoudnessEnhancer with 6dB gain when supported.

The player refreshes every half second. For steady playback, Android measures listening
over intervals of up to five seconds so that small variations in Media3's clock can cancel
out before the wall-time cap applies. A seek, pause or buffering gap ends the interval at
the last observed Position. The Played threshold and the final audio sample are checked
independently of this interval.

Sources prefer a stored file. Otherwise they try the publisher and, when connected,
the server proxy, each once per load. A Standalone Device has no proxy fallback. Fallback
keeps Position and speed, including after a 20-second buffering timeout.
An exhausted load exposes an error and explicit retry. Late
Library metadata fills in names, Chapters, attribution and the publisher source.
Chapter resolution runs on Episode detail and playback, and is cached in the local
Episode row. A Standalone Device fetches podcast:chapters JSON directly, then probes
at most 512 KiB of publisher audio for ID3v2.3/v2.4 CHAP frames if needed. Podcast publishers may use
HTTP audio, so media cleartext is allowed; `ServerAddress` continues to enforce
HTTPS for PodList origins except the debug emulator address. All HTTP adapters use
a generic User-Agent and send no personal Device name.

Played moves the Cursor before the audio ends. `PlaybackPolicy.atEnd` corrects an automatic Cursor
that a later reorder made stale, so the Entry now next in the Playlist plays. When another Device
finishes the loaded Entry, the player checks its History item for the original successor. It preserves
a Cursor pointing elsewhere. Seeks name the Episode they were aimed at and are dropped
once another one has loaded.

On Android playback completion, another Episode already in the Library with the same nonempty GUID
and exact audio URL also gets a synced Played operation. Already played and queued copies are left
alone. There is only one listening report stream and one History item. Manual edits still target
the selected Episode. Existing history is unchanged.

`StreamCache` keeps streamed audio in the cache directory while the player service is alive, so going
back does not fetch it again. It holds at most 200 MB or a twentieth of the free space and stops
writing below 300 MB free. Keys hash the Library, address and audio update time; changing Library
clears it. If a host returns different bytes for one address, that address is streamed uncached.
Within three listening minutes of the end, with this Entry safely buffered, the service fetches the
start of the next one. It does this only on unmetered networks, yields to playback, and skips
stored files and Sleep timers that end first. Prefetching never writes a Position or listening report.
When playback opens a cached prefix, it passes the full byte count from the original
range response to Media3 so constant-bitrate MP3s can be timed and sought immediately.

`PlaybackQueueTest` runs these cases through the real service with generated audio from a loopback
host. The test runner clears the debug app's data, so use a disposable emulator.

For the opt-in end-of-stream regression, put an unchanged copy of the public
[Robot or Not? 370 MP3](https://dts.podtrac.com/redirect.mp3/www.theincomparable.com/podcast/robot/robot370.mp3)
in an otherwise empty directory outside the checkout as `robot370.mp3`. The test verifies the
SHA-256 before playing the 348.38-second file at 2× with the player muted. It checks both feed
identities, the transition after the Played threshold and the listening totals. From `apps/android`
with one disposable emulator attached, run

```sh
./gradlew -PpodlistPlaybackFixtures=/absolute/path/to/fixtures \
  -Pandroid.testInstrumentationRunnerArguments.class=app.podlist.PlaybackQueueTest \
  :app:connectedDebugAndroidTest
```

This option isolates the install as `app.podlist.playbacktest` and packages the recording only in
the instrumentation APK. Without it, the MP3 test skips. `ProcessorEndTest` exercises Media3's
empty-buffer and pending-audio paths on the JVM without the recording.

Downloads use foreground WorkManager jobs and app-private, origin-isolated files.
A process-wide semaphore permits at most two transfers, with an additional lock
preventing replacement attempts for the same Episode from racing. The Media3 HTTP
source follows publisher redirects, then falls back to the server on failure when
one is connected.
Only complete files are atomically renamed and recorded as Stored. WorkManager
persists requests and failed status; failed attempts require explicit retry/cancel.

Rule planning receives State, Library and download invalidations with a one-second
debounce. It executes only this Device's rules, respects synced All New `since`
and legacy dates, keeps Entries outside its cap, and protects Starred and Manual
Downloads from automatic cleanup. A Star does not itself request a download.

## Toolchain

The app builds its [shared audio engine](../../packages/audio) from Rust through CMake. Install the stable toolchain with rustup, add the following targets and install NDK 27.1.12297006 and CMake 3.22.1 in the SDK manager. The domain and data JVM modules run independently. App JVM tests also compile the production JNI bridge for the host and require a C compiler and JDK headers.

```sh
rustup target add --toolchain stable aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
```

See [Playback Settings and audio verification](../../docs/performance/playback-effects.md) for source timing, pause recovery and test fixtures.

Pinned stable versions (checked 8 November 2026):

| Component | Version |
| --- | --- |
| Android Gradle Plugin | 9.5.1 |
| Gradle wrapper | 9.6.0 (distribution SHA-256 pinned) |
| Kotlin / serialization plugin / Compose compiler | 2.4.21 |
| kotlinx.serialization JSON | 1.12.0 |
| AndroidX SQLite bundled driver | 2.7.1 |
| Compose BOM | 2026.09.00 |
| Activity Compose | 1.13.0 |
| JUnit BOM | 6.1.3 |
| Build/test JDK | 25 (Android Studio's installed runtime is 25.0.4) |

[AGP 9.5 requires Gradle 9.6 and JDK 17 or later](https://developer.android.com/build/releases/agp-9-5-0-release-notes).
[Gradle supports running on JDK 25 from 9.1](https://docs.gradle.org/current/userguide/compatibility.html).
The daemon criteria and both JVM modules' toolchains pin JDK 25; Java/Kotlin bytecode
targets 17. The machine default JDK 27 is not the chosen build runtime. Install JDK
25 elsewhere or point to Android Studio's bundled JDK, without committing paths:

```sh
export PODLIST_JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
export JAVA_HOME="$PODLIST_JAVA_HOME"
export ANDROID_HOME="$HOME/Library/Android/sdk"
```

The daemon discovers `PODLIST_JAVA_HOME` via `org.gradle.java.installations.fromEnv`.
Set Android Studio's Gradle JDK to the same runtime. `local.properties` may instead
supply `sdk.dir` locally; it is ignored. No signing credentials are needed for debug.

Debug and VM tests use `app.podlist`. Play releases use `com.podlist.app`. All variants use minSdk 34 and targetSdk/compileSdk 37. The compile SDK selects minor API level 2 explicitly to use the installed
`android-37.2` platform, while the target API remains 37.

## Physical dogfooding

For ongoing updates use [Google Play internal testing](#google-play-internal-testing). The separate APK below is useful for local test builds.

From the repository root run `scripts/android-dogfood/package.sh` (append
`--offline` with cached dependencies). This produces
`dist/android/PodList-Test.zip` and `dist/android/PodList-Test/PodList-Test.apk`.
The script uses SDK Build Tools 36.1.0. Set `BUILD_TOOLS` to the installed
build-tools directory to override it. Keep the same local development key for updates.

PodList Test uses the release transport and a separate non-debuggable
`app.podlist.dogfood` install. The [kit guide](../../scripts/android-dogfood/README.md)
explains installation, the [field checks](../../scripts/android-dogfood/TESTS.md),
optional USB counters and the generated 500-Episode feed. Run
`python3 scripts/android-dogfood/test_kit.py` for host checks without a device.
Use a disposable install for the instrumentation upgrade benchmark. The regular
instrumentation runner clears storage. A fresh test Library cannot establish
upgrade timing for an older pre-index database.

## Build and test

From the repository root:

```sh
pnpm check:android
pnpm check
```

`pnpm check:android` covers the domain and data modules. For Compose tests,
both debug APKs and lint as well, run from `apps/android`:

```sh
./gradlew :domain:test :data:test :app:testDebugUnitTest
./gradlew :app:assembleDebug :app:assembleDebugAndroidTest :app:lintDebug
```

The app APK is `app/build/outputs/apk/debug/app-debug.apk`. These commands use no device.
Two recording checks in `AudioBridgeTest` and `PauseTrimmerTest` skip when
`PODLIST_AUDIO_FIXTURES` is unset. To include them, set it to the absolute path
of the `adapters` directory from a [listening run](../../docs/performance/playback-effects.md).
Gradle tracks that directory and both host libraries as test inputs.

Trim Silence and speed use `PauseTrimmer` and Media3's Sonic. To try the shared Rust
renderer in their place, build with `-PpodlistSharedRenderer=true`. It has only run in
[host tests](../../docs/performance/android-shared-renderer.md).

`AdaptiveLayoutTest` uses Robolectric and simulated WindowManager folds to check
live resizing, selected Episodes, navigation and player geometry. The inner-to-cover
tests also check every measured pane width, a partially visible row’s scroll offset
and the Back stack after reopening. Run it alone
with `./gradlew :app:testDebugUnitTest --tests '*AdaptiveLayoutTest'`.
Tests discover the committed JSON files directly under `../../packages/domain/protocol`;
there are no copied fixtures and no TypeScript execution in the Kotlin tests. A new
sync file runs automatically, an unknown protocol document fails the inventory guard,
and schema Change tags must equal the Kotlin sealed decoder variants. Every supplied
checkpoint and duplicate delivery is checked. Server cases replay cumulative concrete
logs only; clients never expand Library-dependent intentions.

The contract currently contains 21 sync vectors (144 operations, 74 checkpoints),
43 View cases, 25 Listening samples, 11 thresholds, 2 sessions, and 4 server replay
vectors (9 batches). SQLite round-trips every initial/expected/checkpoint State.
View cases run the real compiler on an in-memory bundled SQLite connection. The same
multiplatform driver dependency resolves its Android native variant in the APK and
its JVM native variant in tests; framework SQLite and JDBC are not used.

`SharedSchema.kt` mirrors `packages/domain/src/Sql.ts` plus the web client's
`LocalDb.ts` migrations, including their indexes and Chapter-source columns. Tests
compare both SQL sources for drift. `android_migration` is only local migration
bookkeeping. `outbox` and `sync_meta` retain the web client's table shapes: the latter
holds `deviceId`, `sequence`, `confirmedState`, `userCursor`, `catalogueCursor`, and
future registration metadata. Confirmed State stays separate from optimistic State.
Local edits atomically persist the Operation, next sequence, State and indexes.

Device kinds include `android`; Apple kinds wait for the Apple apps. The contract's
documented text folding, equal-time arrival ties, future Published dates and
end-of-sample timezone behavior are preserved.

## Connection and sync

To pair, generate a link in **Settings → Server** on an administrator browser.
Choose **Connect to a server → Scan QR code** or use **Settings →
Server**. Verify the displayed HTTPS origin and tap **Connect**. CameraX and
ZXing decode QR codes locally. Only a confirmed invitation reaches the server.
The camera is optional. Pasting the link or entering the address and code works
without camera access. The phone’s regular Camera app opens the browser instead.

From Android 17, an app that targets it needs `ACCESS_LOCAL_NETWORK` (“Nearby devices” in
Settings) for a server on the local network. What counts as local depends on the network that
leads to an address, so a server reached through a VPN usually needs nothing. `LocalNetwork`
looks the server up, starts a connection to each address and asks Android whether local network
protection stopped it. Connecting then asks through the system dialog and goes on once someone
allows it. Sync never opens the dialog by itself: its notice says what is missing and has the
button. When Android no longer shows the dialog, the button opens the app's Settings page. Feeds
and audio from a publisher on the local network need the same permission, but don't ask for it.

First run presents the agreed welcome: Start on this device or Connect to a server. Starting on this device persists a Standalone Device
session, creates its Default Playlist and creates the three FirstRun.tsx starter
Views once. Their creation and once-only marker commit atomically; deleting them
does not recreate them on restart. A fresh server Library also creates the starter
Views once, only after both State and Library have loaded. Getting started sits above
the Views as three numbered introductory points. It hides after the first Subscription once
any Add flow closes, and reopens until dismissed from Settings → Help. A previously used Library becoming empty does not restart it.
Connecting a Standalone Device now offers to bring its Library over, with real
counts and saved, resumable progress (see below).

`Session.source: LibrarySource` is the boundary for Library refresh, discovery,
Subscribe/Unsubscribe, Chapters, Artwork and audio fallback. `ServerLibrary` retains
the existing HTTP/sync behavior; `DeviceLibrary` does that work locally. The
Standalone Library uses a separate hashed database/file namespace (`standalone`)
from every normalized server origin. Existing server database filenames, download
paths/tags, preferences, cursors and pending outbox operations are preserved.
Settings → Server says “None. This device keeps everything itself.”
and opens the server connection screen with Back. Connecting offers **Bring it over**
or **Not now**. Declining connects without uploading Standalone edits, keeps the two
Libraries separate, and leaves the offer in Settings → Server.

A paired Library remembers the last protocol version confirmed by a successful
server health check. Once a server has advertised version 8 or newer, changing
Check feeds and undoing that change work offline. A failed health request leaves
the version intact. Before sending a change that requires a newer protocol, sync
checks the server again. A confirmed downgrade leaves the queued edit on the
device and Settings explains why a new interval cannot be saved.

Standalone edits apply to State and its indexes atomically without a sync outbox.
A local operation table retains the edit record, including concrete Mark all Played
expansion; Subscription overrides update metadata in the same transaction. The
Listening log, History, Listening Timeline, Played/Starred facts, Entries, Positions
and Download Rules use the existing reducers and retention rules. Unsubscribe hides
Episodes except Orphaned Episodes that are Entries or Starred; it preserves every
id, setting, mark, rule and stored download. Re-subscribe reveals retained records.

The Device's feed engine is JVM-testable and uses no new dependencies. It retains
feed addresses and guids in the existing shared columns, conditionally refreshes
with ETag/Last-Modified, retains Episodes absent from later feeds, merges unambiguous
guid changes and detects audio replacement at the server's >30-second threshold.
Device migration scope `device/1` adds feed refresh bookkeeping and the local
operation table; shared and web/client migrations remain unchanged. Feed XML and
OPML reject DTDs/external entities. Feeds have a 32 MiB UTF-8 limit and use the streamed
SAX parser; only OPML has an 8 MiB limit. Publisher HTTP
bounds response size and redirects, uses only HTTP(S), rejects URL credentials,
and always identifies as generic `PodList Android`.

Standalone refresh runs at startup, foreground entry and connectivity return, plus
an in-process 30-minute timeout and a unique periodic WorkManager job at 30 minutes
(subject to Android scheduling). Individual failures back off 30 minutes, 1 hour,
2 hours, up to a day. The WorkManager network request accepts unvalidated internet
networks and VPNs, as downloads do. Library commits invalidate the existing Download
Rule planner, so new Episodes can trigger All New without another edit. Feed failures
never become an Offline or sync failure banner on a Standalone Device.

`PodcastDirectory` searches Apple's public iTunes API and previews pasted feed
addresses directly. `Opml.parse/generate` and `DeviceLibrary.importOpml/exportOpml`
are data-only APIs: recursive deduplicated outlines, XML escaping, inactive
Subscription exclusion, and added/already-subscribed/per-address failure reporting.
Malformed imports produce an empty summary, matching the server. Settings supplies the
OPML file-picker UI for either source.
Directory result Artwork loads directly even with a server, since the Library-only
Artwork proxy cannot serve an unsubscribed search result.

Connecting to a server checks `/api/health` before saving an origin. There is no login or secret.
Use HTTPS over the tailnet. Debug builds additionally allow **only**
`http://10.0.2.2[:port]` for the Android emulator reaching this host. Release builds
enforce HTTPS for the PodList server address. Publisher audio can use HTTP in
all builds. The server address policy is checked separately by `ServerAddress`.
User-Agent and registered Device name are generic `PodList Android`.

The installation's opaque Device id and registration time survive process restarts.
Settings → Server checks and changes the origin. Each normalized origin gets a
separate SQLite database, cursors and outbox; returning to an address restores its
local Library. Changing addresses never sends pending operations to a different
server. Moving the same server to a new address performs a fresh pull at that
address. Old local data is retained. Standalone bring-over does not migrate one server origin to another.

`SyncClient` runs without Android and accepts a fake HTTP transport. It registers
once, pushes an exact ordered outbox snapshot, pulls from the independent State
cursor, then atomically acknowledges only that snapshot, commits confirmed State
and durable operation-id deduplication, and rebuilds optimistic State with remaining
edits. Push response loss and failed pulls retain pending operations. Library pages
upsert Subscriptions before Episodes and commit each returned cursor atomically.
Library sync is attempted independently of State sync; partial progress survives a
restart. State and Library commits invalidate readers, so Views re-evaluate.

Startup sync is immediate. Healthy server sessions batch edits for two seconds
and poll one minute after the preceding pass completes. After consecutive failures
the worker waits 60–72 seconds, 2–2.4 minutes, 4–4.8 minutes, 8–9.6 minutes and
then 12–15 minutes between attempts. Each interval includes random jitter.
Routine edits and playback progress stay queued locally during the delay.
Retry sync, returning to the foreground or regaining connectivity can wake the
worker early. A successful pass restores the normal schedule. An in-flight pass
finishes before the next one starts. Standalone Devices keep their separate
periodic feed worker.

The milestone 2 offline banner existed but could wait behind 10-second connect /
20-second read timeouts and the independent Library attempt. API transport now
uses two-second connect/read deadlines, and State failure is published before
Library sync starts. This keeps the local UI usable and exposes the first failure
without waiting for the rest of the pass. Check the five-second relaunch case on
the emulator, including a server that silently drops connections.

Connected Library Artwork uses `/api/artwork?url=…&size=128`; Standalone and
directory-result Artwork comes straight from publishers, with Episode → Subscription fallback,
an 8 MiB memory cache and 64 MiB disk cache. Cached Artwork remains usable offline.
No image-loading or HTTP-stack dependency was added.

### Rust behind a Library

`PortableLibrary` gives sync, indexing and Episode lists to Rust's `CoreLibrary`,
the engine the desktop client uses. A build with `-PpodlistRustLibrary=false`
(`BuildConfig.RUST_LIBRARY`) uses Kotlin's engine and takes a lent Library back.

- **Ownership.** Both clients use the same file. `PortableHandoff.kt` lends it to Rust, and a
  Library that can't be lent stays with Kotlin unchanged. That includes one still being indexed or
  brought over, which is tried again after the next sync.
- **Edits** stay in Kotlin's own transactions, so a batch, its undo and a form draft commit
  together. The app's connection joins the loan and uses Rust's sequence. Rust sends the outbox.
- **First import.** Each page is saved with the place to go on from. Views and Library open once
  it has brought a Podcast. Views, Search, previews, counts and Podcast pages (their newest 960
  Episodes) ask the server for the rest. After 4 seconds without an answer they show what this
  Device has, and leave the server alone for 30 seconds. A Playlist asks for the titles of 192
  missing Entries at a time, from the cursor on. An Episode without a row here can't be played yet,
  so car lists never ask the server.
- **Lists** (`EpisodeLists.kt`). Rust decides the order, and Kotlin adds this Device's own columns.
  A Playlist's order comes from its State. Rust only describes Entries that aren't here. In a
  Library of more than 20,000 Episodes the first rows of a View or search show before its order is
  complete. While the index is behind, the server can supply them. They only fill an empty screen,
  leave a selection as it was, and have no count or further pages. If Rust can't read a list,
  Kotlin's own query does.
- **Indexing** runs after every sync, also one that failed. Until it is done, Kotlin's own searches
  read every Episode.
- **Standalone** Libraries are lent too, but Kotlin still fetches their feeds: Rust doesn't
  report a result for each one.
- **Certificates.** `RustTrust` lets Rust ask the trust manager `HttpsURLConnection` uses, so both
  follow the app's network security policy: the system's authorities, not ones the user added.
  Rust checks the host name itself. If this can't be set up, Rust keeps its bundled WebPki roots
  and logs a warning, and a server with any other authority can't sync. Once it is set up, a failed
  check always refuses the server. `CertificateVerifier` says why the `rustls-platform-verifier` AAR
  isn't used. On Android 15 and 17 emulators Rust synced with a server whose authority only the
  system knows, and refused one the user added, a wrong host name, an expired certificate and a
  self-signed one, each without sending a request (pod-ya2s.28). The live connection (`/api/live`)
  asks the same trust manager: on Android 16 it stayed up with such an authority, and never got as far
  as a request with a self-signed certificate (pod-apx.31.3). One known difference: where
  Android requires Certificate Transparency, Rust accepts only timestamps inside the certificate,
  not ones the server sends in the handshake.
- **Timeouts** of a sync are Kotlin's: 30 seconds for each wait, however long the whole answer
  takes. Two differ. Connecting may take 10 seconds plus one such wait, because Rust counts the TLS
  handshake in, and sending also gives up after a wait, where Kotlin has no limit.
- **Switching it off.** A build without the property finishes the index of a Library it finds lent,
  takes it back, and needs no new sync. A build from before the loan existed doesn't
  know about it: never install one over a Library that is lent.

A Podcast page reads `CoreEpisodeList.RetainedPodcast`: every Episode this Device has, also after
Unsubscribe, when `Podcast` leaves out what is neither Starred nor an Entry. Only a subscribed
Podcast asks the server during the first import. The search field on the page filters the rows it
shows, so until then it can't find words in notes that haven't arrived.

The car never asks the server. Rust still gives it the place of an Entry that isn't here, which
shows as pending. One list stays Kotlin's: a Standalone Library's car Playlist with such an Entry,
because Rust leaves it out when there is no server.

UniFFI's checksums don't notice a new kind of list. Rebuild all four ABIs with
`scripts/core/build-android.sh --android-abis` whenever `CoreEpisodeList` changes, or opening one
throws.

## Bringing a Standalone Library to a server

After a successful connection from a Standalone Device, the agreed round-2 offer
lists active Subscriptions, Playlists (including Trash), Entries, Played and Starred
marks separately, and Listening log hours from the stored State. An untouched fresh
Standalone Library does not trigger the offer. **Not now** connects to the server
without moving anything; Settings → Server → Bring your Library over keeps the
offer available, including after relaunch. Closing progress leaves the transfer
running through the existing session scheduler. A completed transfer keeps using
the server session. The original Standalone database and audio files are retained.

`BringOver` in `:data` uses Subscribe, a metadata fallback and ordinary sync:

1. Subscribe each active Subscription using `POST /api/subscriptions`. The server
   reuses the same feed address, including after a lost Subscribe response. Persist
   each success separately. Do not re-subscribe removed Subscriptions.
2. Run normal Device registration, State sync and paged `/api/library/changes`.
   Match Subscription ids by exact feed address and Episode ids by guid within the
   matching Subscription. Check untouched Back Catalogue too. For remaining missing
   identities, send `POST /api/subscriptions/bring-over` with Subscription metadata
   keyed by feed address, including removed status, and Episode metadata keyed by
   feed address plus guid. Pull Library changes again to obtain server ids.
3. Once mapping is complete, rewrite every reference in the `local_operation` log:
   Episode ids, neighbouring Entries, Cursors, Playback-source Playlist ids, View
   podcast conditions, Listening amounts, Download Rules and Subscription overrides.
   Queue the entire ordered replay, its fixed map and its checkpoint atomically in
   the normal outbox. Retain original operation ids, Device id and timestamps;
   reserve increasing destination sequence numbers in that transaction. Send only
   the recorded concrete MarkPlayed operations for Mark all Played, because replaying
   the original bulk intention would also mark server-only Episodes Played.
4. Normal sync commits acknowledgement and confirmed State. Stable ids make lost
   push responses harmless, including additive Listening log amounts. Operations
   reconstruct Playlists, Positions, Played/Starred facts, History, Listening
   Timelines, Trash, Rewind, the Listening log, Views and settings using ADR 0003's
   ordinary merge and retention rules. No whole-State replacement is uploaded.
5. Copy stored audio atomically to the server origin's normal file namespace under
   mapped Episode ids, then persist each download row and copy checkpoint together.
   Preserve a valid existing destination file and its timestamp. Imported downloads
   become Manual Downloads on the destination so that differing server Played facts
   or Entries cannot immediately discard them; source ownership stays unchanged.
   Rule cleanup waits until the transfer is complete. Audio is never uploaded.

The immutable snapshot is stored once in destination `sync_meta`; small checkpoints
store completed feeds, fixed mappings, outbox status and copied Episodes. A separate
pending marker lets the download planner avoid decoding the operation log. No schema
migration or dependency is needed. Startup, foreground, connectivity and the server
sync scheduler resume a pending job, with the same retry delays after failures.
A completed job skips subsequent runs without taking another snapshot or resending listening.

The Default Playlist maps to the existing `default` id. Equivalent starter Views
reuse server View ids, including a View edited back to its initial conditions.
Implicit untouched starter Views are seeded only when absent. Source deletions of
starter Views do not delete the server's own starters; differing/colliding user
Playlists and Views get stable destination ids, keeping the server's objects.

**Metadata fallback and older servers:** Subscribe only fetches the publisher's
current feed, and an existing Subscription is not refreshed by Subscribe. The
idempotent `/api/subscriptions/bring-over` request recovers Episodes retained by the
phone but absent from the publisher and Subscriptions removed on the phone that
the permanent Listening log still references. It inserts only missing identities
in one transaction, never updates existing server rows, and returns 204. Server ids
arrive through normal paged Catalogue changes. The request fetches no feeds; removed
Subscriptions stay removed and are not polled. Their Episodes are visible only as
Entries or Stars under the usual Orphaned rules. State still uses the normal outbox
and sync push after all references can be mapped. Complete Episode metadata is
retained in the immutable snapshot; older pending snapshots can recover it from the
retained Standalone database. No database migration is needed.

If that endpoint returns 404, the existing partial screen and explanation remain:
missing feeds, removed Subscriptions absent from the server, and unmatched Episodes
are listed explicitly. Successful Subscriptions remain, while ordered State replay
and download copies wait for all mappings. Retry subscribes failed feeds and uses
the existing per-Subscription refresh for unmatched Episodes, then pulls again.
It never skips an operation or revives a removed Subscription. Other metadata
request failures remain retryable failures and do not queue dependent State.

## Bring-over emulator checklist for the main session

Run `:app:lintDebug` in the main environment; it was intentionally not run here.
No emulator checks were performed for bring-over in this worktree.
The requested offline command passed: **299 JVM tests**, 99 in `:domain` and 200
in `:data`, with zero failures, errors or skips; `:app:assembleDebug` passed.
This includes 26 bring-over tests and a cross-owner file/row commit locking test.
Server API compatibility was checked against the implementation and fake wire
transports; a live-server/emulator end-to-end run remains for the main session.

1. On a fresh Standalone Device subscribe to two controlled feeds. Make a custom
   Playlist, add Entries, listen partially and finish an Episode, Star another,
   edit a View, change Playback Settings and set a Download Rule. Store one Manual
   Download and one rule download. Record the counts shown in Listening stats.
2. Connect to a server that already has a Subscription from the same feed, a Default
   Playlist with an Entry, the three starter Views and some listening. Check the
   offer counts, scope/explanation and hours. Choose Not now: inspect server State
   for no Standalone edits, relaunch and reopen the offer from Settings → Server.
3. Choose Bring it over. Check one Default Playlist, one set of equivalent starter
   Views, preserved existing server Entries/Views/listening, mapped Entries and
   Positions, History, Listening Timeline, Playback/Download settings and additive
   Listening log totals. Confirm the original Standalone database and files remain.
4. Disable networking during Subscribe, Library paging, push and copying in separate
   runs. Force-stop the app and relaunch, then reconnect. Check progress resumes,
   only failed feeds are retried, no duplicate Subscriptions/Entries/Views appear,
   and listening totals increase exactly once. Close progress and reopen in Settings.
5. Include an unreachable feed, a phone-retained Episode omitted from the current
   feed, and a removed Subscription with Listening log amounts unknown to the server.
   Check explicit feed/Episode rows, honest waiting copy and Retry. Restore the feed
   or Episode on the server and retry; verify successful feeds are not subscribed
   again and the completed transfer disappears from Settings.
6. With the server and publishers unreachable, play both transferred downloads by
   their new Episode ids. Confirm destination rows/files, Manual ownership, retained
   original files and no immediate cleanup even if the server marked the Episode
   Played before the move. Check an already-downloaded destination Episode stays
   playable. Explicitly remove a migrated download and verify normal removal.
7. Test light/dark, large text, rotation, compact height, TalkBack and predictive Back
   on offer, moving, partial and success. Verify scrolling and 48dp actions. Repeat
   ordinary Standalone use and an existing server session with pending edits and
   downloads to check that the new flow does not intervene.

## Dependencies and offline validation

Media3 `media3-exoplayer` and `media3-session` are pinned to **1.11.2**.
`work-runtime-ktx` is **2.12.0**. Run Gradle online once to populate the cache
before using `--offline`. The Compose BOM supplies the adaptive navigation/layout
artifacts already used in milestone 2. No jars were vendored.

From the repository root, using this machine's existing cache:

```sh
export PODLIST_JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
export JAVA_HOME="$PODLIST_JAVA_HOME" ANDROID_HOME="$HOME/Library/Android/sdk"
export GRADLE_RO_DEP_CACHE="$HOME/.gradle/caches" GRADLE_USER_HOME="$PWD/.gradle-worktree"
mkdir -p "$GRADLE_USER_HOME"
cp -rf "$HOME/.gradle/wrapper" "$GRADLE_USER_HOME/"
cd apps/android
./gradlew :domain:test :data:test :app:assembleDebug --offline --console=plain
```

The full debug APK compiles offline. Before bring-over, milestone 4 verification had **272 passing
JVM tests**: 99 in `:domain`, 173 in `:data`, with zero failures or skips. The affected
TypeScript feed, Subscription, directory and Chapter suites have **51 passing tests**;
server/domain TypeScript checks and formatting checks pass. No dependencies were added.
This includes all existing protocol vectors,
Played thresholds and listening samples/sessions read directly from the committed
`packages/domain/protocol/listening.json`, plus playback-policy, reporting,
download-planning, fake-transfer and atomic-outbox regressions. The shared feed vectors
are generated from `packages/server/src/FeedParser.ts` by
`packages/domain/scripts/feed-vectors.ts` and committed as `protocol/feeds.json`.
Both TypeScript and Kotlin execute them, including duration formats, dates, missing
enclosures, guid fallback, namespace fields, escaping, malformed XML and unsafe DTDs.
Regenerate with `pnpm --filter @podlist/domain protocol`.

On 16 December 2026 the default debug build passed all 627 domain, data and app
tests. Nine instrumentation tests passed on the API 36 phone emulator, including
Sleep validation at 200% text, long and multiple Episode selections, and mini
player controls. `:app:lintDebug` reported 42 warnings and no errors. A lifecycle
lint registry incompatibility skipped `UnsafeLifecycleWhenUsage` and
`RepeatOnLifecycleWrongUsage`.

### Search index upgrade

Android migration 2 builds search immediately for up to 512 Episodes. Larger
pre-index Libraries open with a checkpoint. Search reads the original folded
text in the meantime, including in Android Auto. A separate WAL connection
creates the covering indexes one at a time, then commits 512 Episodes and their
last row ID together. Edits to the indexed prefix update it in the same
transaction. The suffix is read from the live catalogue. Only a completed
index supplies candidates, and the original literal check still decides
which results match. Existing fully indexed Libraries keep their index.

Switching Libraries cancels the worker between statements or batches. It also
pauses at 128 MiB of available space or less, or after a SQLite failure. The
next activation retries unfinished work. This is a reserve check between
operations. A sort or merge can still use more space, and writes can contend
with an index build. Slow storage and large descriptions affect both costs.

`SearchUpgradeTest` covers interruption, rollback, edits, row ID reuse,
Unicode, literal punctuation, Android Auto, reopening and legacy indexes. Run
the larger cases from `apps/android` with
`./gradlew -Dpodlist.bench.full=true :data:test --tests '*SearchUpgradeTest*' --info`.
For the same fixture on Android, use **only a disposable install** with several
GB free. The project test runner clears app storage. Run
`./gradlew :app:connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=app.podlist.SearchUpgradeDeviceTest -Pandroid.testInstrumentationRunnerArguments.podlistUpgradeBenchmark=true`
and read the `PodListUpgrade` log tag. The opt-in test deletes its synthetic
databases after each size.

The benchmark measures database open, a rare description lookup, covering
indexes, full-text batches and reopen separately. It omits the app's 16 ms
pause between batches. Sampled peak bytes include SQLite, WAL and shared
memory at checkpoints. Temporary sort files and spikes within a transaction
can raise the actual peak. Generated descriptions are short.

#### Upgrade measurements on 16 December 2026

On the same disposable API 36 phone emulator (4 virtual CPUs, 4 GiB RAM),
the baseline was `912f1399` with the test harness added. Open is the
`LocalDatabase` constructor on a freshly generated pre-index database. The
old build ran once. New timings below are medians of three runs. MB is decimal.

| Episodes | Open before | Open now | First search during upgrade | Index work after open | Final MB before → now | Sampled peak MB before → now |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 90,000 | 3.17 s | 10.0 ms | 99 ms | 1.52 s | 150 → 77 | 248 → 82 |
| 1,000,000 | 48.62 s | 5.1 ms | 570 ms | 21.32 s | 1,685 → 867 | 2,774 → 894 |

The smaller fixture ran first in each process and includes cold startup work.
At one million Episodes the production worker also yields for 16 ms after
each of 1,954 batches. That adds about 31 seconds to the time until the full
index is ready, before any contention. The benefit is earlier access to the
Library. The indexing work can finish later than the old blocking upgrade.
The million-Episode case opened in 4.2–5.8 ms. Its first lookup took
470–577 ms, compared with 21 ms when the old migration had already finished.
The original databases were 54 MB and 604 MB. Completed databases reopened
and returned the same match in under 4 ms on all three new runs. Full-text
batch p95 was at most 32 ms and the longest batch took 81 ms. These are
database measurements on virtual storage. Physical phone storage, listener
startup time and simultaneous playback and sync under disk pressure remain
separate checks.

### Earlier emulator checks

Before Standalone Device support, checked on an Android 16 emulator on 9 Nov 2026:
player layout, transport, Chapters,
speed, Sleep at end of Chapter, Played and advancing, Add with Undo, dark mode, the
media notification, screen off, Manual and rule downloads, stored playback and the
Offline banner with the server stopped. The [cross-client test](../../scripts/cross-client-sync/README.md)
on 16 December verified queued edits and replay after reconnection on an API 36
phone emulator. Android Auto, Bluetooth and headphones, drag reordering, the
two-transfer limit and real network interruptions still need device checks.
The emulator's own networking layer crashes it every few minutes on this Mac (its
main loop blocks in `close()` from `udp_detach`); quit and reopen it to continue.

## Milestone 4 emulator checklist for the main session

Run `:app:lintDebug` in the main environment. Repeat these checks on a Standalone
Device and with a connected server; also repeat durable State edits with that server
stopped and check their replay after reconnecting. No milestone 4 emulator checks
were performed in this worktree.

1. Start fresh with no network: Start on this device, three starter Views, Default
   Playlist, and Getting started above Views. Subscribe, open a View, add Entries,
   then remove Entries and relaunch: completed steps stay ticked. Hide, reopen from
   Settings → Help, delete a starter View and relaunch. On a server, delay the initial
   Library response and confirm it never creates starter Views or a fresh introduction
   while loading; an existing Library must keep its Views.
2. Open a View's pencil. Exercise all seven conditions, Sort and Show, Published
   date selection, both podcast modes, Any, text, reversed dates/lengths and their
   correction. Check live count, primary values, Undo above the mini player, name,
   Delete/Undo, Done and + creation. Search titles, podcast names and show notes;
   save with a blank/valid name and compare the saved View's results.
3. Create a Playlist from +, try blank and duplicate names, rename, toggle Clear on
   Played and Undo. Confirm enabling it keeps already Played Entries. The Default
   Playlist must expose only Clear on Played. Delete an Active Playlist, confirm
   Default becomes Active and playback pauses, Undo, then Delete → Trash → Restore
   → Undo. Check the configured retention value and expired Trash behavior.
4. Play across several Episodes with Clear on Played. In History check only playback
   finishes; in Listening Timeline check stretches, finishes, adds/moves/removes and
   manual Played rows. Preview Rewind: verify every summary group and Artwork, then
   confirm the Cursor, Position, restored order and Unplayed facts. Later deliberate
   adds/reorders/manual marks must stay. Undo while paused and after resuming, then
   relaunch. Time listened must never decrease.
5. Open a Subscription pencil: all three Download Rules, positive Keep at most and
   blank/unlimited; Default and custom threshold, speed, skips and boost, including
   resetting each to Default. Change global defaults and verify inherited labels.
   Mark all Played/Undo; Unsubscribe confirmation, Undo, Redo and failed-call Retry.
   Verify Orphaned Entries/Stars, downloads and retained overrides. With a stopped
   server, pending overrides must still be used by local playback.
6. Open Listening stats with no listening, then after partial listening and playback
   finishes. Check this week/month/all time, Monday/date boundaries, streak, bar
   selection and horizontal scroll, table, top podcasts and removed Subscription
   names. Manual Played must not increase finished; Rewind/Unplayed can reduce it
   while time listened remains.
7. In Settings check section order, global Playback Settings, Trash retention and
   Help. Import a nested OPML containing a duplicate, valid feed and failing feed;
   check added/already-subscribed/failure counts and Retry failed Subscriptions.
   Export with the system picker, inspect/round-trip the XML and exclude inactive
   Subscriptions. Cancel both pickers, try malformed/over-8-MiB documents and failed
   reads/writes, and retry a server import after losing connectivity.
8. Long press Episodes in a View, Search, Subscription and Playlist. Check contextual
   count, checkbox/title taps, hidden trailing actions, Back cancellation and all
   four actions with Undo. Choose another Playlist and create one in Add; several
   Next/Last must keep displayed order, moving existing Entries without duplicates.
   Select several Subscriptions and change their Download Rules, then Undo.
9. Long press the launcher icon and open each destination shortcut from both a cold
   launch and an already nested screen. Navigation should reach that destination's
   root without starting audio.
10. Check all new screens and sheets in light/dark, large text, compact height,
    rotation, keyboard open/closed, TalkBack and predictive Back. Check 48dp actions,
    scrolling, player/navigation reachability and Undo positioning. Back must never
    pause playback; explicit Rewind/Delete of the playing Playlist pauses it.

## Standalone Device verification for the main session

Run `:app:lintDebug` in the main environment; it was intentionally not run here.
No emulator checks were performed for this implementation. Check these on a Device:

1. Clear app data and launch with no server or network. Verify the welcome copy,
   Start on this device, Connect to a server, and both button/system Back routes.
   Start, relaunch and confirm three starter Views plus Default Playlist, no sync
   banner, and Settings' exact Server text. Delete a starter View and relaunch.
2. Open Library +. Search a name and paste a valid feed address. Check Artwork,
   title, author, preview, Subscribe → Subscribed, several subscriptions without
   dismissal/input loss, duplicate results, invalid-feed copy and network retry.
3. Stream publisher audio and open Episode detail/Chapters without a server. Check
   JSON Chapters, ID3 fallback, Chapter Artwork, system notification and background
   playback; failure should offer playback Retry and never try a server URL.
4. Exercise Playlists, per-Entry Positions, Played/Star, Listening log, History and
   Listening Timeline; kill/relaunch and verify retention. Unsubscribe with an Entry,
   a Starred Episode and a Manual Download, then Undo/Redo and re-subscribe. Verify
   retained ids/settings/rules and that only Orphaned Episodes remain visible.
5. Enable All New, publish a new Episode in a controlled feed, and verify refresh
   on foreground entry and the periodic worker while the Activity is absent. Check
   download triggering without an edit, stored playback, cancellation and retry.
   Repeat on a VPN and a network without validated internet; test ETag/304 and a
   failing Subscription alongside a working one.
6. Upgrade an existing server-connected installation with pending edits/downloads.
   Confirm the same Library and media remain, `/api/directory/search` and Subscribe
   work, and sync/retry still behaves normally. From a Standalone Device connect
   to a server and choose Not now: verify separate Libraries and no upload of Standalone edits. Reopen
   saved server origins to confirm isolation and retained downloads.
7. Review the agreed welcome and Add podcasts on compact screens, large text,
   rotation, dark mode, keyboard open/closed and predictive Back. Confirm the player
   keeps running while navigating and all new targets are at least 48dp.

## Existing playback verification for the main session

1. Check compact layout, long titles, dark mode and large text. Confirm mini controls
   are 48dp / 72dp high, no visible names in the player, resolved Chapter Artwork,
   dominant transport controls, and a reachable bottom navigation bar.
2. Exercise Add → nested Episode/Chapters/Entries → player → destination predictive
   Back, including cancelled gestures. Every Back/navigation action must leave
   audio running. Check Active Playlist routing and independent tab positions.
3. Play, background, lock, rotate and dismiss the Activity; test notification,
   Bluetooth/media buttons, focus loss/return and unplugging headphones. Browse
   Playlists/Entries and start/resume playback from Android Auto.
4. Verify per-Entry Resume, Play Now/Next/Last, New Playlist validation, Undo,
   switching empty/nonempty Playlists, and both drag and discrete Entry moves.
5. Check default/zero/custom Played thresholds, continued audio after Played,
   Clear on Played, History, actual-end/outro advancement and every sleep mode.
   Change speed several times during playback, check continuous progress, then
   check global and per-podcast speeds after restarting the app.
6. Play stored audio offline, publisher audio with the server stopped, host failure
   with server fallback, loading timeout, exhausted error and explicit retry.
   Check that fallback preserves Position/rate and Chapters can arrive late.
7. Start three downloads and confirm only two transfer, then cancel/retry, kill and
   relaunch. Check app-private files, failed status, Starred/Manual retention,
   Played/Entry cleanup, All New activation/caps, Library-only arrivals and changing
   the Download Rule on this Device. Check a downloaded Episode's Played tail.
8. Relaunch with the server stopped or blackholed. Check that local Views remain
   usable and that the offline notice appears within five seconds. After the
   snackbar expires, open Settings → Server and check the message and Retry sync
   action. Restart the server and check outbox replay
   and return to Ready. Check live listening reports while the Activity is hidden.

## Demo server

From the repository root, run:

```sh
node packages/web/ui-flows/demo.mjs
```

The script prints `PodList demo at http://127.0.0.1:<port>` and keeps the fixture
server running until Ctrl-C. In the **debug** emulator app, enter
`http://10.0.2.2:<port>` on first run (or Settings → Server). The fixture podcast
hosts stay on the Mac: Android requests Artwork through the PodList proxy, so the
fixture's loopback Artwork URLs need no rewriting. The demo Device's Download Rules
belong to that Device; this new Android Device therefore starts with Stream groups.
Stop the demo server to check offline browsing, then restart/reconnect to exercise
retry. A fresh demo invocation uses a new origin and a fresh local Library.

## Android UI milestone

The [round 41 review](../../UI-GRADE.md#android-round-41--phone-tablet-and-foldable--19-december-2026)
passed the Android UI milestone. Astra, Opus and Neon each scored phone, tablet
and foldable above 8.0 Overall on the same build. The
[brief](../../docs/ui-grade/android-round-41/BRIEF.md) records the APK,
capture hashes and responsibilities of each runtime. Physical hinge use,
live TalkBack and hardware responsiveness still need device testing.

On an empty Library, hiding Getting started leaves an Add podcasts action
in Views. A new Library search drops the previous query’s actions immediately.
Opening Now Playing releases search focus so Entries stays clear of the keyboard.
Ctrl+F from Now Playing requests focus once the player collapses. The first
keystroke goes to Search without a tap. The Playlist switcher identifies
when switching will also start playback.
The Episode bar has a direct Share action when a link is available. Add to a
Playlist identifies existing Entries so listeners know when progress is kept.
Subscription-specific colours and patterns distinguish missing covers while
keeping the owner’s artwork-led player.

Round 27 verified a separate keyboard focus outline on Playlist tabs and
focus returning to New Playlist after Undo on all three layouts. The toolbar
keeps Redo reachable after the snackbar closes. Settings → Help lists the
same shortcuts as Android’s keyboard panel.

Round 26 verified that Search uses the space up to the keyboard on each
device. Both creation forms align their actions. Creating or restoring a
Playlist with the keyboard focuses Entries. On wide tablets the expanded player can show Entries
beside the playback controls. The Fold cover run includes dark mode, 200%
text and Search. The replay uses one silent audio file with a length that differs from the
feed. Paused restoration reuses the last measured static length when the
Episode ID, enclosure URL and audio update timestamp still match. In round 31
the previous row also kept its measured duration after switching Entries.
Ctrl+P toggled playback and Ctrl+F opened Library Search on all three emulators.
A temporary connection warning appeared in both tablet panes and shifted
the content when it cleared. In round 32 a controlled sync failure showed
one retry per window and all 11 measured queue and transport actions kept
their bounds on each emulator through recovery (`pod-apx.4.74`).
The demo's initials are downloaded covers. A separate run omits covers
to check both queue positions with fallback artwork. The mini player puts the
position beside the cover, and the expanded player uses a scalable badge.
Both include the full position in the accessible Episode identity.

Round 25 verified that Undo returns to the Playlist directory and that
reopening a Podcast leaves the keyboard closed until Search Episodes is
activated. The player’s Entries page now groups the active Playlist with
its switch action. A regression test checks that the first progress update
keeps controls in place for the same Current Entry. On the flat inner Fold
at enlarged text sizes, the directory gives more width to the detail pane.

For round 23 we aligned the tabletop columns, separated the selection bar
from selected rows, and moved top-bar tooltips below their controls. The chart
shows a midpoint only when it represents whole minutes. A failed reorder now
explains what happened, and the app confirms the move only after saving it.
The View editor puts its count beside the actions on wide layouts at standard
text sizes. The empty Library omits Refresh all feeds until there are subscriptions.
The emulator runs covered process recovery, draft validation, Undo and Redo.
On the phone, Undo left the Playlist directory offscreen, and reopening a
podcast could raise the keyboard without a search tap.

## Quick layout checks with APKsim

For the [round 21 hybrid capture pilot](../../docs/ui-grade/android-round-21/README.md)
use the [three-profile runner](../../scripts/android-ui/README.md). It matches the
emulator display sizes and densities and isolates the fixture for each instance.
The commands below use the stock profiles from the initial feasibility trial.

On 14 December 2026 we ran the [round 20 debug APK](../../docs/ui-grade/android-round-20/BRIEF.md)
in three simultaneous APKsim instances on one disposable Boat small Linux x86_64 VM
(2 vCPUs, 4 GB). The Android CLI was 1.1.17205650 with experimental APKsim on API 37.
The VM had 2,204 MiB available and zero swap used at the final sample after rotation
and resizing. This trial used a prebuilt APK. It did not measure build memory or
time a full grading run.

With the Android CLI executable at `./android` and the debug build at `app.apk`,
run these commands in a fresh VM with no credentials or personal data.

```sh
export ANDROID_CLI_APKSIM=1
for profile in phone tablet foldable; do
  ./android --no-metrics apksim -- app.apk --instance "$profile" --profile "$profile" \
    --headless --system-bars --renderer software --audio null > "$profile.log" 2>&1 &
done
./android --no-metrics apksim -- instances
```

Once each screen has settled, use the profile name to address the instance.
The JSON includes Compose labels and bounds in pixels. Capture with the simulator's
own commands. For example, to save the tablet screen and inspect its controls, run

```sh
./android --no-metrics apksim -- ctl tablet dump-views > tablet.json
./android --no-metrics apksim -- screenshot tablet tablet.png
```

For populated screens we bound the offline fixture to a loopback alias
(`10.0.2.2:8765`) on that VM. APKsim shares the host network, so the usual
emulator gateway mapping is absent. The demo media URL on `127.0.0.1` failed
and all three instances fell back to the server audio endpoint. We observed the
player clock advance and pause with silent media and audio output disabled.
Use **Settings → Appearance → Dark** for dark captures. The simulator accepted
`ctl phone night yes` but the screenshot remained byte-for-byte identical.

Use these captures for quick layout checks alongside the emulator suite. The
foldable preset was a flat 2208 × 1840 display at 420 dpi. Resizing it to
1080 × 2424 exercised compact layout without generating a hinge event. Keep
API 36 emulator evidence for grading fold transitions, keyboard occlusion,
system bar insets and process recovery. Use hardware for accessibility,
physical hinge usability, audio routing and performance. Stop the disposable
VM after collecting the PNGs and JSON.

## Instrumented playback smoke test

`FlowRunSmokeTest` connects to a disposable demo server, plays an Episode from the
Default Playlist, opens and collapses the Now Playing drawer, and pauses playback.
At expanded width it also checks the Playlist and Library previews, the selected Playlist,
Back after reselection, and navigation away from and back to Playlists.
Use only disposable devices for this run. Disconnect personal devices first.
`PodListTestRunner` clears app storage before launch,
and the test clears app data left by earlier component tests.

Start the default demo seed from the repository root:

```sh
node packages/web/ui-flows/demo.mjs
```

Use the printed server port. If the fixture audio uses a separate loopback port,
reverse that port for the test device with `adb reverse tcp:FPORT tcp:FPORT`.
From `apps/android`, with the test device connected, run:

```sh
./gradlew --offline :app:connectedDebugAndroidTest \
  -Pandroid.testInstrumentationRunnerArguments.class=app.podlist.FlowRunSmokeTest \
  -Pandroid.testInstrumentationRunnerArguments.server=http://10.0.2.2:PORT
```

For a disposable server that requires pairing, also pass
`-Pandroid.testInstrumentationRunnerArguments.pairingCode="$TEST_INVITE"`.
Issue a fresh invitation for the exact address the emulator uses on each run.
Only use disposable invitations because instrumentation arguments can appear in logs.

## Historical UI flow evidence

The former timing and capture harness wrote evidence under the target app's external files directory:

```text
/sdcard/Android/data/app.podlist/files/flow-run/<yyyyMMdd-HHmmss-SSS>/
  A-<sequence>-<step>-light.png   (and other flows/steps/appearances)
  measurements.csv
  timings.csv
  frames.csv
  summary.md
```

Each delayed step recorded float semantics bounds in
root/window physical px and dp, changes, input age/person-caused status, focused
label, semantic scroll axis and visible-first-item text, typed values, and follow-up
visibility against window/IME/navigation/player/snackbar geometry. The flow captures
follow-ups before deliberately dismissing the keyboard for Undo/navigation, so
obscured controls are reported while the remaining flow can continue. Android's guide
tolerance is **2 dp**; physical deltas are also provided. Screenshots follow each
semantics snapshot. Timed passes write per-input timings instead of screenshot
strips. Missing kinds have explicit `present=false` rows. Each bottom tab also has
a `navigation:<tab>` row with its selected state. Switching tabs first restores its
stack (`select-<tab>`); a separate tap on that selected tab returns to its root
(`start-<tab>`). A failed run includes `failure-semantics.txt` with the unmerged tree.

The summary starts with a verdicts table, then findings (each with measurement
rows and both PNGs), the raw-candidate exclusion audit, per-step timings, and method.
FLOW-01 compares settled states after `waitForIdle` on the same heading/screen,
plus pending → settled async completions without intervening input. `-input`
captures stay in the strip but cannot establish layout failures. Only the main
input/action, headings and navigation count as core, with a 2 dp top/left tolerance.
Requested navigation, scrolling, keyboard/focus and typing are excluded; a late
completion after 500 ms remains unprompted. Capture age alone cannot establish
change onset: ambiguous action effects are N/O. FLOW-02 distinguishes requested
focus/scroll from unsolicited changes and ignores replaced semantic scroll node IDs.
FLOW-03 protects newer unsubmitted typing during completion, allowing deliberate
edits and clearing a submitted field on success. Additional CSV metadata records
screen identity, phase, input serial/intent, pending state and submitted fields.

Response timing uses `ViewTreeObserver.OnDrawListener` timestamps, armed inside
the dispatched semantics action after Compose synchronization, with asynchronous
`PixelCopy` confirmation of changed task-content pixels. No repeated UiAutomation
screenshots run on timed passes. A copy spanning multiple draws gives an interval;
only uninterrupted unchanged frame confirmations establish a lower bound. CSVs
retain response upper/busy/settle/gap columns and add response lower bound, draw,
confirmed-frame and unresolved-frame counts. Precision is a draw interval (usually
one refresh period when consecutive copies resolve it), not a GPU presentation
clock. The nearest-rank p75 needs at least five resolved runs: ≤200 ms upper bound
passes, >200 ms lower bound fails, ambiguous or missing evidence is N/O. The bottom
140 dp and system bars are excluded; caret/unrelated animation, transient pressed
states and chrome-only responses still need review. Busy/settle observations are
upper bounds and cannot prove the 1 s busy deadline was missed. Debug/emulator
performance verdicts are N/O for audience hardware.

The 500-Episode Podcast page is verified, then flung eight times in each appearance.
`Window.OnFrameMetricsAvailableListener` retains raw total/deadline durations,
refresh rate, estimated missed vsyncs and callback drops in `frames.csv`. FOOT-02
is **N/O: debug build on emulator; not audience hardware** for the normal run.
It becomes eligible only on a non-debuggable build on a physical device. Optional
`-e footBuild release-like` annotates a later real-device run; it never overrides
the actual build/device checks. That later run needs a dedicated non-debuggable
instrumentation variant with the test transport hooks (the shipping release
transport deliberately has none), the physical device's reachable demo-server
address, and the same fling/FrameMetrics capture. The default harness remains debug.

Replay an existing strip without touching its raw CSVs/PNGs:

```sh
./gradlew --offline :domain:reclassifyFlowRun -PflowEvidence=/absolute/path/to/run
```

This replaces `summary.md` using the same plain Kotlin classifier, preserving the
original once as `summary-original.md` (also used for repeatable later replays).
Legacy strips lack dispatch/async metadata; the replay recovers scripted intents
and the explicit held Subscribe probe, marking unresolved onset N/O. JVM tests use
a small fixture of original measurement rows, including all 17 original text-change
candidates and both delayed Subscribe completion pairs. Guideline violations do
not fail JUnit; missing arguments, incomplete UI flows, wrong fixtures or evidence
write failures do. The playback smoke test generates no capture files.

Offline build check (no emulator needed):

```sh
./gradlew --offline :domain:test :data:test :app:assembleDebug :app:assembleDebugAndroidTest --console=plain
```

`UiStabilityTest` checks independent Episode row, mini-player, and Now Playing
controls at 100% and 200% text in Compose and platform accessibility.
Run it with `SheetFeedbackTest` for the instrumented component checks:

```sh
./gradlew --offline :app:connectedDebugAndroidTest \
  -Pandroid.testInstrumentationRunnerArguments.class=app.podlist.UiStabilityTest,app.podlist.SheetFeedbackTest
```

## Google Play internal testing

The Play app uses the release package `com.podlist.app`. The local PodList Test APK
uses `app.podlist.dogfood` and a development key. They can coexist. Sync the old
install first, pair the Play install separately, and check that edits arrived
before removing the old app. Local downloads and unsubmitted drafts stay in the
old install.

From the repository root on the Mac with the Android build toolchain, run
`scripts/android-play/bundle.sh`. This builds the Rust libraries and release
bundle, checks four ABIs and verifies the upload signature. The resulting
`dist/android/play/PodList-<versionCode>.aab` is for Play Console. The script
never publishes. The default code counts seconds since 2025-01-01 UTC. Pass a
larger integer as the first argument if needed.

For a brand new listing only, run `scripts/android-play/bundle.sh --init-key`
once. Back up the private `~/.config/podlist-play` directory in encrypted
storage. It holds both the upload key and its password. Restore it on another
build machine. Only `upload-cert.pem` is public. Use Play App Signing for the
key that signs installs.

In Play Console, choose **Test and release → Testing → Internal testing**.
Add the tester's Play account and create an internal release with the signed
bundle. Once available, open the tester opt-in link on the phone using that
account, install from Play, and enable automatic updates for PodList. For the
next build upload a higher version code to the same track. A production
release is unnecessary.
