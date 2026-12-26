# PodList GPUI (macOS, Windows, Linux)

The GPUI desktop client opens a native GPUI window for browsing, listening, managing downloads and editing Playlists across **macOS, Windows, and Linux**. It runs entirely on the portable Rust core ([`packages/core`](../../packages/core)) for domain rules, local SQLite storage with FTS5 search, 64-row continuous paging, protocol 12 sync, device pairing, OS keyring storage, Symphonia + `podlist-audio` DSP + WSOLA + `cpal` playback, OS media controls (`souvlaki`), and the stateless MCP `2026-07-28` server. Settings, Getting Started, Add Podcasts, Listening Stats, Library Tools, prompts, menus, and file dialogs are native GPUI views. The Rust client needs no Swift bridge. On macOS it reads display accessibility preferences from AppKit.

## Build and run

Use current stable Rust. The GPUI dependency uses `std::mem::DropGuard`, unavailable on the Boat base image's Rust 1.97.1. Run from the repository root:

```sh
# macOS (produces apps/gpui/target/PodList GPUI.app) or Linux (produces apps/gpui/target/PodList-GPUI-linux)
sh apps/gpui/build.sh
open "apps/gpui/target/PodList GPUI.app"
```

```powershell
# Windows (produces apps\gpui\target\PodList-GPUI-windows)
.\apps\gpui\build.ps1
```

### Desktop packages

On Debian or Ubuntu, install `dpkg-dev`, `desktop-file-utils` and `appstream` alongside the GPUI build dependencies. After the native Linux build, run `sh apps/gpui/packaging/debian.sh` to generate a local `.deb` under `apps/gpui/target`. Library dependencies are calculated from the staged binaries. Build on the oldest distribution you intend to support. Set `PODLIST_PACKAGE_VERSION` to a higher Debian revision for an upgrade.

On Windows, install NSIS 3.06 or later and put `makensis` on PATH. Run `.\apps\gpui\build.ps1 -Installer` for a per-user installer under `apps\gpui\target`. It adds a Start menu shortcut, an uninstall entry, Open With for `.opml`, `podlist://` when no other app handles it, and a PowerShell module. Upgrades keep the Library and settings. See [packaging/windows/README.md](packaging/windows/README.md).

In installed packages, `podlist-gpui` launches the app, `podlist` runs [the shared CLI](../cli/README.md) and `podlist-mcp` is the bridge. The portable folder keeps its original `podlist` GUI and calls the CLI `podlist-cli`. These builds are for testing. Windows signing and automatic updates are still pending.

On Linux and Windows, launching the app again sends a link, OPML file or launcher action to the running instance for that profile. Closing the window minimizes it and keeps playback running. Use Ctrl+Q to quit. Window restoration has been verified under X11. Wayland focus and Windows activation still need verification. See [accessibility and input checks](A11Y.md) for coverage and limitations.

On macOS, the bundle identifier is `app.podlist.gpui`, using an ad hoc signature with no embedded Swift dylib. Library databases, artwork cache, and downloads live in `~/Library/Application Support/PodList/` on macOS, `%LOCALAPPDATA%\PodList\` on Windows, or `$XDG_DATA_HOME/PodList/` (usually `~/.local/share/PodList/`) on Linux. The app requires no Node process or demo server to run.

- Choose **Use this Mac** for a local Library. Use **+ Add** for discovery or a feed URL. Settings has a tab for Playback, Playlists and Podcasts, Appearance, Server, Automation and Help. OPML import and export are in Playlists and Podcasts.
- Choose **Connect to server** to open a Library using its HTTPS address. The client registers as another device. Changes sync to that server and its other clients. Each server has its own local database. Use Settings to disconnect or bring over an existing local Library. See the [migration limits for older Libraries](PARITY.md#moving-a-standalone-library).
- Browse Views, Playlists, Podcasts and Downloads. Use ⌘F to search the current Playlist, View or Podcast and ⇧⌘F to search every Episode. ⌘[ and ⌘] go back and forward. Scroll continuously or use ↑/↓, Page Up/Down and Home/End across the whole list. Select a row for notes, download controls, the episode website, Star, Played and queue actions. Double-click or press Return to play. Play next and Play last use the active Playlist. Add to Playlist lets you choose a destination.
- Use ⌘N to create a Playlist, Option and the up or down arrow to move an Entry, and ⌘Z or ⇧⌘Z to undo or redo. Use **Edit View** to change filters, the Library page for subscriptions and the Playlist tabs for History and Timeline. Trash opens the recovery view.
- Space plays or pauses. ⌘← and ⌘→ skip back 15 seconds or forward 30 seconds. In the list, type a title prefix to jump to an Episode or use ← and → to move between its actions. Click the progress track to seek. Click the rate to choose a speed for all podcasts or for this one. The sleep timer can stop after a preset interval, at a chapter boundary or at Episode end. The queue control opens Now Playing with Up Next.
- Shift-click or use Shift with ↑/↓ for ranges. ⌘-click toggles individual rows. ⌘A selects all matching rows, including rows outside the viewport. Right-click or press Shift-F10 for Episode actions. Drag onto a Playlist to add, or onto a row to insert before it in an unfiltered Playlist. Swipe right to toggle a star or left to play or pause.
- Click the player's artwork to open Now Playing and jump to a chapter. Use View to toggle either side pane. Drag the inspector divider to resize it, double-click to reset, or focus it and use the arrow keys. Tab and Shift-Tab move between controls. ⌘+ and ⌘− change text size in the main window and ⌘0 resets it. Drop an OPML file to review subscriptions before importing.
- Settings → Playback → **Load next Episode early** controls [loading ahead](#loading-ahead-and-metered-connections) on this computer.
- One device plays at a time. When another one plays, the bar says so. **Move here** goes on from the same place on this computer. **Control** makes the buttons, the media keys and `podlist` work the other device. Pressing Play here asks which of the two you want. The media keys, the Dock menu and `podlist` can't ask, so they move playback here. Until you choose Control, only Play works here. This needs a server with protocol 13. See [Playing across Devices](../../docs/design/playing-across-devices.md).
- Settings → Playback → **Play puts an Episode** says where Play puts an Episode you start outside a Playlist: before the current Episode, or at the top of the active Playlist. MCP and the command-line tool follow it. ⌘Z undoes it in one step.
- Settings → Playback → **Playing from a Playlist** says what starting an Episode from its row in a Playlist does: keeps the order, moves the Episode before the current one, or moves it to the top. It covers the Play button, a double-click, Return and a swipe. ⌘Z undoes a move in one step. Play from here in Up Next always keeps the order.
- Settings → Playback → **Resume with context** replays 2, 5 or 10 seconds after a pause of at least 10 seconds, 1 minute or 10 minutes. It starts at a nearby pause in speech if there is one, and never before the current Chapter or the skipped intro. It is off until you turn it on. These three choices are shared with your other devices. With a server from before protocol 13 they stay on this computer.
- Close the main window to keep listening. Reopen from the Dock. ⌘Q saves playback and quits. Connecting this build to a real server can change that server's data. Use the isolated verification below for a disposable run.

## Loading ahead and metered connections

Near the end of an Episode, PodList loads the start of the next Entry. It does this only while the system reports an unmetered connection and **Load next Episode early** is on. When either changes, a running fetch stops at the next bytes it receives. The Episode that plays, one you choose to play and Downloads always continue. The choice is kept in `gpui-window.json` on this computer and isn't synced.

An unknown cost counts as metered, so nothing is loaded ahead until the system has answered. [`network`](network/src/lib.rs) follows system notifications on a background thread. It only reads.

| System | Counts as metered | Unknown |
| --- | --- | --- |
| macOS | A path that Network.framework calls expensive (cellular or Personal Hotspot) or constrained (Low Data Mode) | No usable path |
| Windows | A fixed or variable plan, roaming, at or near the data limit, or restricted background data | No internet profile, or Windows reports an unknown cost |
| Linux | NetworkManager's `Metered` is yes or guess-yes | NetworkManager isn't running, can't be reached or doesn't know |

Known gaps:

- Linux systems that use systemd-networkd, ConnMan or wpa_supplicant without NetworkManager never load ahead. The desktop portal isn't used instead because its answer doesn't distinguish unmetered from unknown.
- An ordinary Wi-Fi network with a capped plan looks unmetered unless you mark it as metered (Windows, NetworkManager) or turn on Low Data Mode (macOS). NetworkManager's guesses can also be wrong.
- The system describes its default connection. A VPN or a route that sends audio elsewhere may have a different cost.

Checked on 23 December 2026, on one Mac:

- macOS reported that Mac's own connection as unmetered, and a path over cellular, which a Mac doesn't have, as unknown.
- The Linux code followed changes from a stand-in for NetworkManager over a private socket, until the socket closed. It has not run against a real NetworkManager or system bus, so a restart of NetworkManager is untested.
- The Windows code was only type-checked. Its tests have not run.
- No system has reported a real change between connections. The core tests supply the changes themselves.

`cargo test` in [`network`](network) repeats these checks and prints what the system says about its connection. CI runs it on all three systems. It never changes a network setting.

## Automation

In Settings → Automation, enable the MCP server and copy the client configuration for this build. The packaged `Contents/MacOS/podlist-mcp` bridge shares the 16 Mac tools. It uses the GPUI app's private socket and accesses its current Library. Keep the GPUI app running. Enable only for trusted clients because the tools can edit a connected Library and control playback. Disable in Settings to stop the listener. The **Command-Line Tool** setting is separate and also off by default. It lets [`podlist`](../cli/README.md) seek, set speed, Undo and Redo as well, through `podlist-mcp --cli` and its own `podlist-cli` socket or Windows port file. Settings shows the command's path and can copy a setup command.

## Try the three Mac clients together

GPUI runs the Rust desktop session and renders its own panels. Electron hosts the web UI. The native Mac app continues to use SwiftUI. Each client can connect to the same Library with its own local profile.

On the development Mac with the local `podlist-grading/try-mac` fixture, catalogue and benchmark apps installed, run one of these from the repository root.

```sh
podlist-grading/try-mac/open-benchmark.sh gpui 10000
podlist-grading/try-mac/open-benchmark.sh all 100000
podlist-grading/try-mac/open-benchmark.sh all /path/to/subscriptions.opml
```

The local shortcut calls `apps/gpui/try-mac.sh`. The `mac`, `electron` and `both` options keep their previous meanings. The launcher builds **PodList GPUI Try** if absent. Run `apps/gpui/build.sh --try` after source changes. This release build has a separate bundle ID and requires a temporary Library directory.

All selected apps use one loopback server and separate profiles. Synthetic runs get fresh directories under `/private/tmp`. OPML mode fetches the feeds on first import, then reuses the saved server Library and per-client profiles. Quit the apps to stop the server.

## Verification

With the repository Node dependencies installed, run the following from the repository root.

```sh
apps/gpui/build.sh --test
node apps/gpui/check.mjs --render
cd apps/gpui
cargo test --locked --features verify --bin podlist
cargo test --release --locked --features verify --bin podlist
cargo clippy --release --locked --features verify --bin podlist --bin podlist-mcp -- -D warnings
```

The test build uses a separate bundle identifier, the Rust session and a temporary data directory. The script opens hidden windows, runs a local Library, then creates a seeded server behind a disposable loopback TCP forwarder. It checks server readback, closes the forwarder, restarts from SQLite, plays an episode with a stored download and edits a Playlist. It checks the server before and after reconnecting. The fixture audio is silent. The forwarder interrupts the sync server connection only. Metal readbacks are saved under `target/`. The test does not open your Library.

The `--render` flag exercises fixture screens at 1440, 900 and 520 pixels. Omit it to skip the visual pass. Debug tests include simulated interactions that rely on GPUI’s debug-only selectors. On macOS the app writes only its own Metal frames to `target/metal/`.

The run also checks the packaged MCP catalog against Electron’s schemas and reads a Playlist created in the temporary profile. It exercises keyboard traversal, bulk editing and Undo, scoped search, navigation history, a Playlist link, download playback and reconnection. The test enables MCP and, with `PODLIST_CLI_ENABLED=1`, the command-line listener only for the isolated local launch. It checks that MCP refuses the CLI-only actions and that the packaged CLI reads the Playlist and sets speed.

### Scope of this build

This is a candidate to replace Electron. The native Mac app stays independent. The [parity report](PARITY.md) lists current verification and limitations. The desktop app has one main window and supports a resizable inspector, a local or connected Library, and an opt-in MCP bridge. macOS App Intents, Spotlight, and the Share extension belong to the SwiftUI app.

The app is signed locally for development. The original benchmark below predates the Swift-backed client.

## Original Electron comparison


This is a runnable port of the Electron playlist screen for macOS. It reads the four playlists and 515 episodes from the repository's temporary demo server, including all 500 entries of **Long listening**. The Rust client uses GPUI 0.3.0, native font rendering, Metal, Symphonia and rodio's CoreAudio output. Zed's [November GPUI report](https://zed.dev/blog/this-month-in-gpui-2026-11) motivated the experiment. This comparison cannot isolate the impact of those framework changes.

### Try the benchmark

Use the repository's Node and pnpm versions with dependencies installed, Rust with edition 2024 support, Xcode and the Metal toolchain. From the repository root run the following commands.

```sh
pnpm install --frozen-lockfile
cd apps/gpui
cargo build --release --locked --features capture
node run.mjs audible
```

Click a playlist and an episode, or use ↑/↓, Page Up/Down and Home/End. Enter toggles the inspector. Use ⌘F and type a title or podcast to filter, Enter to finish typing, and Escape to clear. Use the footer buttons or Option+↑/↓ to reorder an unfiltered list and ⌘Z to undo. ⌘W or ⌘Q closes the preview.

Play the selected episode with **Space** or **Play selected**. The transport stays with the playing episode as you browse. It supports pause, resume, 15 seconds back, 30 seconds forward, previous and next. End of track advances through the unfiltered playlist in its current order. No audio starts on launch. Close the window before restarting.

- `node run.mjs audible` generates a quiet two-minute WAV arpeggio for the 500 two-minute episodes in **Long listening**. Other playlists still play the fixtures' digital silence.
- `node run.mjs` plays the original silent fixture MP3s in every list. These are real decodes. A worker fetches the full local file on demand, up to 8 MiB, and serializes loading, seeking and transport commands. Position comes from the audio sink, sampled every 200 ms while playing.
- Both interactive modes use the same ignored `.demo/state.json`. A temporary file is renamed into place on edits, track changes, pause, seek, normal close and roughly every ten seconds while playing. Playback restarts paused. Stable fixture playlist IDs and feed GUIDs carry queue order, active track and per-entry positions across new server ports and episode IDs. Undo history and search text live only in the running process. Use one interactive instance at a time.
- `node run.mjs verify` uses three hidden processes with disposable profiles. It plays and seeks the real MP3 through a muted sink, checks an edit and resume across independently seeded servers, and checks for nonzero decoded WAV samples before mute. On this machine the MP3 resumed at 15.865 s and advanced to 16.285 s. WAV peak was 0.103 before muting. This verifies decode and transport, without a listening test. It leaves the system volume and the interactive state file alone.

The launcher always creates and disposes of a local fixture. The Rust client reads a single snapshot and library page over loopback. It uses text initials matching the demo covers. Search supports basic typed input and backspace. This prototype omits remote sync, user libraries, downloads, DSP effects, media keys, general text editing, menus, drag and drop, other screens and accessibility parity.

## Reproduce the comparison

Run these commands from the repository root after installing dependencies. The `capture` feature enables GPUI's Metal texture readback in the optimized binary. Both benchmark windows stay hidden. Neither client touches the user's library.

```sh
pnpm --filter @podlist/web exec vite build --mode desktop
pnpm --filter @podlist/desktop build:native
cd apps/gpui
cargo test --release --locked --features capture
cargo build --release --locked --features capture
node run.mjs verify
mkdir -p target/smoke
PODLIST_BENCH_IMAGES="$PWD/target/smoke" node run.mjs smoke
node run.mjs bench 4 > target/idle.jsonl
node run.mjs playing 4 > target/playing.jsonl
tail -2 target/idle.jsonl target/playing.jsonl
```

Check the two smoke images for the **Long Episode 500** inspector. Leave the image environment variable unset for the timed runs. Each stdout line contains one trial or one of the final two aggregate records. The driver runs the clients sequentially, alternating which goes first. Each launch gets a new profile. Idle runs share a seeded server. Playback runs reseed the same fixture for each process to prevent sync writes carrying over. The playing workload starts Long Episode 001 after the startup marker and checks that playback progresses while navigating. Electron is muted at the web contents and GPUI applies zero gain at the decoder output. The launcher and fixture server are excluded from CPU and memory.

## What is measured

- **Startup** runs from immediately before process spawn to a ready message after the first title is laid out. Electron loads its normal TypeScript entry and optimized desktop renderer, initializes its profile, and follows the sidebar link. GPUI fetches and parses the two demo responses and opens directly on the playlist. These are fresh processes with warm filesystem caches. They do different amounts of work.
- **Inspector layout** starts at synthetic key dispatch in the UI thread. GPUI dispatches the event through its window, draws a scene immediately and verifies the prepainted heading. Electron uses a DOM keyboard event, a mutation observer and a bounds check on the expected heading. Both check the requested episode. The readout excludes physical input and display presentation.
- **Readback** repeats the interaction in a separate pass, including a complete offscreen image via GPUI Metal `render_to_image` or Electron `capturePage`. This includes Electron main-to-renderer IPC. An initial readback warms each path. Electron sometimes supplied the previous image even after layout had changed. The extended harness crops the heading from the full image and retries until those pixels differ from the preceding heading and match any previously observed copy for this episode. Each trial logs the extra attempts in `staleReadbacks`. Electron timings and CPU include these pixel checks and retries. GPUI renders the newly drawn scene directly into a texture. Image copying and compositor behavior differ. These times do not measure frame rate, GPU execution alone or key-to-screen latency.
- **CPU and memory** sum the client and all living descendants using macOS `ps`. CPU is the difference in cumulative user and system time across a phase, with 10 ms resolution per process. The layout phase requests no explicit readback and GPUI draws without presenting. Chromium can still composite. The readback phase includes rendering and copying. RSS is a point sample, can double-count shared pages, and excludes some GPU resources. It is distinct from Activity Monitor's memory footprint.

Each launch settles for 900 ms and warms up with one Cmd+End, Cmd+Home, Down, Up sequence. The same sequence runs ten times for layout and three times for readback, with 65 ms between operations. Cmd+End/Home request episodes 500 and 1. Down/Up request 2 and 1. Hidden Electron updated the inspector to episode 500 while the grid stayed at the top in the smoke test. GPUI scrolled to row 500. The distant case therefore compares only the inspector outcome. The neighboring rows offer the closer comparison. The reported median and nearest-rank p95 pool individual interactions across runs. Process metrics use medians across launches.

## Playback and persistence results on 18 December 2026

The extended Rust prototype ran on the same M2 MacBook Air as the original baseline below. The comparison kept the 13:52 production desktop renderer from the working tree at HEAD 86a7c561, including the then-local web and audio changes. Later edits to downloaded-file analysis were outside this streaming workload. Both builds and unrelated audio tests had stopped before measurement, but one-minute system load averages were still 35.67 at idle-run start and 17.78 at playback-run start. Use these figures as estimates for this workload. The idle and playback passes ran in sequence, so the difference between them does not isolate the cost of decoding.

| Median, four alternating pairs per condition | GPUI idle | Electron idle | GPUI playing | Electron playing |
| --- | ---: | ---: | ---: | ---: |
| Launch to playlist, before play | 241 ms | 911 ms | 191 ms | 773 ms |
| RSS after warmup | 62.3 MiB | 607.0 MiB | 65.5 MiB | 659.1 MiB |
| RSS after readbacks | 93.4 MiB | 648.2 MiB | 96.6 MiB | 700.1 MiB |
| Processes | 1 | 5 | 1 | 6 |
| CPU for 40 changes without explicit readback | 55 ms | 865 ms | 95 ms | 920 ms |
| CPU for 12 changes with fresh readbacks | 115 ms | 415 ms | 170 ms | 440 ms |

| Inspector update in ms, median / p95 | GPUI idle | Electron idle | GPUI playing | Electron playing |
| --- | ---: | ---: | ---: | ---: |
| Adjacent, layout | 0.75 / 2.61 | 5.10 / 10.80 | 1.25 / 2.59 | 6.60 / 11.40 |
| Distant, layout | 1.11 / 3.25 | 5.30 / 10.80 | 1.73 / 3.68 | 6.45 / 11.80 |
| Adjacent, including readback | 8.91 / 19.75 | 28.70 / 41.47 | 12.97 / 19.38 | 29.00 / 42.33 |
| Distant, including readback | 9.52 / 20.00 | 18.54 / 42.67 | 15.18 / 23.16 | 25.76 / 42.43 |

Each latency cell has 80 layout or 24 readback samples. Electron needed 27 extra capture attempts in idle trials and 31 during playback, each over 48 requested images. The most comparable interaction is **adjacent inspector layout**. The image results include different capture mechanisms and verification overhead. In every playback trial, the muted client reached at least six seconds of the first MP3 while navigating. These short runs exercise neither sustained power use nor the ten-second persistence checkpoint. Silent media also leave speech processing and audible quality untested.

The smaller resident set persisted with active audio. The prototype still avoids Electron's database, sync, browser runtime, artwork pipeline and much of its UI. These measurements support further testing with a larger library and a full playback stack. They do not establish framework-only savings.

## Original screen-only baseline on 18 December 2026

**Readback limitation.** This earlier harness accepted any nonempty image after checking layout. The later playback test showed that Electron can return stale pixels in that situation. These earlier readback values are retained as a record of the first experiment only. Do not compare them or readback-phase CPU directly with the extended harness. Its added freshness check changes the work. The layout timings have no image dependency.

Apple M2 MacBook Air, 24 GiB, macOS 27.3 (26C62), Rust 1.102.0-nightly (c82ce1563), Node 26.15.1 and Electron 44.9.3. The desktop build used the working tree at 86a7c561 with local web and audio changes. The hidden content size was requested at 1280 × 780 points. GPUI returned 2560 × 1562 pixels and Electron returned 2560 × 1560. The preceding audio workload stopped before this run, but the one-minute system load average was still 19.36 at launch. The first launch of each app was slower than subsequent launches. Keep these results directional.

| Four alternating pairs | GPUI | Electron |
| --- | ---: | ---: |
| Launch to playlist, median | 320 ms | 1,147 ms |
| RSS after warmup, median | 62.1 MiB | 607.8 MiB |
| RSS after readbacks, median | 93.2 MiB | 642.3 MiB |
| Processes sampled | 1 | 5 |
| CPU time for 40 changes without explicit readback, median | 40 ms | 700 ms |
| CPU time for 12 changes with readback, median | 100 ms | 300 ms |

| Inspector latency, median / p95 | GPUI | Electron |
| --- | ---: | ---: |
| Adjacent, layout (80 samples per client) | 0.66 / 0.73 ms | 4.50 / 5.90 ms |
| Adjacent, including readback (24) | 8.71 / 9.09 ms | 13.59 / 17.28 ms |
| Distant, layout (80) | 0.96 / 1.07 ms | 4.50 / 6.30 ms |
| Distant, including readback (24) | 9.02 / 11.46 ms | 12.58 / 16.43 ms |

For adjacent selections, the median layout gap was 3.84 ms. The strongest practical signal was the smaller resident set even after exercising Metal. Electron also runs a full player, database, sync, routing and a richer inspector. The numbers describe the current implementations of this screen. They cannot predict what a feature-complete GPUI rewrite would save.

## Three-client measurement and sync test

Use the production web build and the full GPUI client for this comparison. Run these commands from the repository root on a Mac. Run one test driver at a time. The driver reserves separate test bundle identifiers and clears their preferences between trials.

```sh
pnpm --filter @podlist/web build
cd apps/gpui
sh bench/build.sh
node bench/run.mjs sync
node bench/run.mjs run 3
node bench/results.mjs
```

The build stages a copy of the Apple package under `target/full/`. It adds test-only navigation, inspector measurement and invisible window setup in that copy, then builds the Mac application and the GPUI session library in Release with the temporary-storage switch. The Rust driver uses the real client and its GPUI test-support feature. Electron launches its normal entry point against the production web assets. The test requires local process inspection for the app and its child processes.

The sync run uses a single temporary server and four clean clients. GPUI creates a Playlist and seeks. The native Mac client checks its identity and position, resumes, seeks and renames it. Electron verifies the Entry and renames it in the UI. A fresh GPUI client reads the resulting Playlist and position. The driver checks the server after each step. Run `node check.mjs` separately after `./build.sh --test` for disconnection and offline replay.

The measurement run rotates the launch order, creating a fresh server and profile for each client. Each record includes startup through first episode selection, process-tree memory, CPU time and twenty adjacent inspector layout samples during playback. The process sampler uses macOS physical footprint and also records resident size, which can double-count shared pages. Run `node bench/run.mjs native gpui electron` for untimed preparation rounds excluded from the summary. Results accumulate under `target/full/trials.jsonl`. Set `PODLIST_TRIALS` to a new results filename and pass the same path to `node bench/results.mjs` for a separate comparison.

### Full-client results with continuous scrolling on 18 December 2026

On an M2 MacBook Air with 24 GB of memory running macOS 27.3, each optimized client opened the same seeded 515-episode Library with a 500-entry Playlist. The full GPUI build used its Swift session and AVFoundation. Electron 44.9.3 launched its normal desktop entry point. All three played the silent MP3 for at least seven seconds in every trial.

| Client | Fresh launch to selection | Idle footprint | Playing footprint | Playing CPU | Selection median / p95 |
|---|---:|---:|---:|---:|---:|
| GPUI | 1,180 ms | 57.0 MiB | 58.4 MiB | 1.8% | 2.02 / 3.07 ms |
| Native Mac | 4,208 ms | 88.0 MiB | 93.6 MiB | 4.5% | 7.88 / 12.58 ms |
| Electron | 2,756 ms | 330.8 MiB | 298.7 MiB | 4.4% | 7.10 / 11.60 ms |

The first four metrics are medians across three launches. Selection pools 60 adjacent arrow presses per client after four warm-up presses per trial. The hidden GPUI driver lays out the scene on updates. SwiftUI uses a transparent window and reports the inspector title through its geometry callback. Chromium measures its heading after a DOM change in a hidden window. The different endpoints make small latency differences inconclusive. These are layout times, excluding screen presentation. Launch includes initial sync. CPU is relative to one core over about 3.4 seconds of playback. The short samples cannot predict battery life, sustained listening cost, peak memory or performance on large personal libraries.

Sync passed on one isolated server. The Mac resumed the GPUI Entry at 23 seconds, sought to 42 seconds and renamed the Playlist. Electron changed the name again. A fresh GPUI profile saw the same Playlist, Entry, cursor and 42-second position. The separate offline replay test passed too.

Summarize the [rerun](bench/desktop-continuous-2026-12-18.jsonl) with `node bench/results.mjs bench/desktop-continuous-2026-12-18.jsonl` from this directory. The [earlier measurements](bench/desktop-2026-12-18.jsonl) predate continuous scrolling. Background fixture generation overlapped the rerun, and startup was slower across all three clients.

### Continuous scrolling

The Swift session retains a compact ordered array of row IDs for the current query. It sends the initial block containing the selection and loads further summaries in blocks of 64. The GPUI window requests visible rows first, prefetches half a block on either side and keeps a small cache around the viewport plus the selection. Moving away cancels distant requests. A new search or Library revision replaces the order, and results from older generations are ignored. Saved Views retain the inspected Episode if it still matches. The sidebar builds only the visible rows, including its section headings.

### Large-library scrolling

Build the full clients as above. Start the local fixture with `node ../apple/Benchmarks/sync-fixture.mjs 10000` from this directory. Pass its printed origin to `node bench/run.mjs scale 10000 http://127.0.0.1:PORT` in a second terminal. Optionally append client names in launch order, for example `native gpui electron`. Stop the fixture after the clients exit. Repeat at 100000 and 1000000. The larger fixtures can take a long time to prepare and sync. Each launch uses a new profile. Results append to `target/full/scale.jsonl` unless overridden by `PODLIST_TRIALS`. Run `node bench/scale-results.mjs` to summarize the default file, or pass a file path.

GPUI records two separate times from process launch. `usableSeconds` ends after the first populated block can scroll eight rows and the hidden window completes a draw. `firstRows` counts the Episodes available then. `readySeconds` waits for the complete catalogue, the sync indicator to clear, and the benchmark View to draw. Search indexing runs separately and can continue after either measurement. Search checks pending rows directly, so it may be slower while indexing catches up. During initial sync, a connected client lists and searches the whole Library through its server. If the server can't answer, both cover the imported portion.

Set `PODLIST_CHECK_IDLE=1` for a 32-second check after the scroll measurements. With an unchanged fixture, the two live heartbeats must leave the Library generation unchanged and sync idle. Run `node bench/run.mjs partial` separately to verify that a queued Episode can stream before its page arrives. The local fixture holds the second catalogue page until the muted player advances, then verifies playback continues through sync.

To measure first use, run `node bench/run.mjs first 10000 http://127.0.0.1:PORT native gpui` with the matching fixture. Repeat with the clients in reverse order and the other fixture sizes. The proxy holds page two until the client exits, substitutes a local silent MP3 and rejects playback uploads. Each client scrolls eight rows, checks the populated viewport and starts the ninth Episode. The driver records elapsed milliseconds from launch until the first catalogue request (`request`), the proxy sending page one (`page`), the populated scroll (`usable`), the first media request (`audio`) and playback advancing past 100 ms (`playing`). Output appends to `target/full/first.jsonl` or `PODLIST_TRIALS`. These hidden-window tests exclude display presentation and audible output.

The [paired first-use runs](bench/first-use-2026-12-22.jsonl) include five fresh launches per client and size. All 30 reached playback with just 498 Episodes. At 10k, 100k and 1M, median launch-to-scroll was 1.64, 1.46 and 1.58 seconds on the native Mac client and 0.48, 0.43 and 0.48 seconds on GPUI. Corresponding launch-to-playback medians were 2.83, 2.58 and 2.69 seconds on Mac and 0.68, 0.65 and 0.73 seconds on GPUI. GPUI uses a virtual audio clock under `GPUI_CHECK`, so these times cannot establish which client produces sound sooner. Native navigates to the benchmark View and GPUI uses its initial list. The test isolates first use from the cost of ingesting later pages.

For a complete import, `node bench/profile-pages.mjs 100000 http://127.0.0.1:PORT native output.jsonl` records each response and the gap from the preceding response to the next request. Use a fresh output file per run. Gaps include client activity, scheduling and transport. To isolate later writes, `node bench/import-tail.mjs 100000 http://127.0.0.1:PORT full` replays 24 synthetic pages into a temporary copy of `target/interactive/seed-100000.sqlite` using the build in `target/full`. This measures time through the next request, excluding final search indexing and shutdown. Additional build directory names run the same replay on separate copies.

The [SQLite measurements](bench/sqlite-2026-12-22.jsonl) used `profile-pages.mjs` with GPUI, a fresh profile for each launch, and one loopback 100k server per batch. Each build ran three times per batch under varying system load. All runs received 202 successful responses. Times are milliseconds from launch to the first populated scroll (`usable`) and full catalogue (`ready`). Full-text indexing continues separately.

* In batch 1 the median catalogue time fell from 15.51 s to 10.70 s with two covering indexes instead of six. Fresh profiles can now require an extra sort for duration and oldest-first queries. Populated databases retain their existing indexes.
* In batch 2 the build with fewer indexes and maintained per-Podcast totals took 8.56 s against a new baseline median of 13.62 s. The median first scroll took 392 ms against 469 ms with 498 Episodes available. The runs do not isolate the effect of the totals alone.

The release probe in `bench/probe` also upgraded a disposable 1M seed copy. Opening it took 4.81 s including the one-time backfill. Totals matched a full count for all 2,858 Podcasts. The sidebar query took 1.4–1.8 ms across four reads, down from a first read of 3.14 s on a separate copy. Loading the ordered million IDs still took 5.79 s on first read and 207–256 ms warm. These are individual query timings on synthetic data. Run the probe on a copy inside a `.noindex` directory because opening it applies migrations.

### Use during the first import

While a connected client imports the catalogue, its lists and searches come from the paired server in pages of 192 rows, with edits made on this Device shown on top. When the local copy is complete it takes over in place. If a search takes the server longer than 1.5 s, matches from the local copy appear meanwhile. A server without the `offset` read extension is paged forward instead, so far jumps wait for the import. Offline and local Libraries use only the local database. Above 20,000 Episodes the full order is read in the background.

While browsing the server's list, select up to 5,000 Episodes per bulk edit. If a refresh invalidates the selection before the edit runs, the client asks you to select the Episodes again. This avoids applying the edit to different Episodes at the old row numbers.

`bench/cold.mjs` measures this against the real Rust server on loopback, using clones of a synthetic Library. Build the client with `build.sh --test` and the server with `make -C ../../packages/server-rust build`. From this directory:

```sh
mkdir -p target/cold
server=../../packages/server-rust/target/release/podlist-server
node bench/server-fixture.mjs 100000 target/cold/server-100000.db "$server"
node bench/cold.mjs target/cold/server-100000.db "$server" target/release/podlist --runs 3 --second
```

`--page-delay`, `--saved`, `--index`, `--keep` and `--profile` cover slow pages, an interrupted import, search indexing and saved profiles. The script turns off App Nap for its hidden client. With App Nap on, indexing 100k took 182 s instead of 33 s.

#### Local search indexing

The client searches Podcast names, Episode titles and publisher-supplied show notes. It does not transcribe audio. Fresh GPUI Libraries store which Episodes contain each three-character fragment in SQLite FTS5, omitting fragment positions and column sizes. Existing populated Libraries keep their original index to avoid a rebuild at startup. This change leaves the server schema alone.

The local search checks overlapping fragments (up to 12 per word), then verifies complete substrings against the folded text. That last check rejects fragments in the wrong order, fragments split between fields and words with too few repeated letters. Short terms and rows still awaiting indexing remain searchable. The indexer yields between 256-Episode transactions and gives waiting writers priority. The former fixed 12 ms pause per batch alone accounted for about 47 seconds per million Episodes.

Run `node bench/search-index.mjs target/cold/server-100000.db` to isolate the index format in memory on the first 10k synthetic rows. The FTS block payload fell from 38,406,515 to 2,961,531 bytes. This excludes the Episode table and other database overhead. The fixture repeats most of each description, so real Libraries can see smaller savings. Both formats matched a direct scan for a common term, a less frequent one and a near miss.

The [22 December indexing runs](bench/fts-2026-12-22.jsonl) used the same synthetic server database for each size. Run `bench/cold.mjs` as above with `--index --second --runs 2`. The table shows fresh launches only. Each cell lists individual runs in seconds. Indexing time is `indexed` minus `steps.replica.launch`, including any concurrent searches, with up to 0.5 s polling delay. The baseline used the earlier client with server browsing already enabled. Local builds and tests overlapped parts of the first million-row runs, so small differences in import times are inconclusive.

| Episodes | Previous indexing after import | Compact indexing after import | Previous launch to indexed | Compact launch to indexed |
| --- | ---: | ---: | ---: | ---: |
| 10k | 2.10 / 2.08 | 0.56 / 0.56 | 3.88 / 2.75 | 1.23 / 1.22 |
| 100k | 24.91 / 22.11 | 5.56 / 5.52 | 32.45 / 27.93 | 11.19 / 11.21 |
| 1M | 290.25 | 68.47 / 67.70 | 403.61 | 181.34 / 179.36 |

At 1M the compact client showed the first server page and full count 0.51–1.40 s after launch. The catalogue was local after 111.7–112.9 s (previously 113.4 s). A search for `railways` just after import still took 18.4–18.7 s to show all 166,666 results. The server filter requests reached 8 s while local rows were still pending. On immediate relaunch with a finished index the first search took 3.54–3.56 s and repeating it took 345–348 ms. Immediate relaunch does not establish cold-disk performance.

#### First matches and complete counts

Once the catalogue is local, newest-first searches at the top of a Library with more than 20,000 Episodes check the latest 2,048 Episodes first. If there are no matches and indexing is still underway, the client checks up to three more windows of 2,048 in the same database snapshot. It shows up to 192 matches from the first nonempty window, with a provisional count.

If those windows miss during indexing, a global search can also send its query to the paired PodList server. The local scan continues independently. The client ignores server previews with different catalogue or state cursors, or when local edits are waiting to sync. Offline, an older match beyond those windows can still wait for the full query. Other sort orders need the full query too. Only the local result finalizes the count.

Select All during a preview selects every match, including those still being found. Bulk edits wait for the local ordering. If the preview disagrees with that ordering, the client cancels the edit and asks for a new selection. Selecting a range manually keeps it limited to those rows.

The full Library search scans the Episode table in storage order while more than half of the rows are waiting for indexing. It avoids assembling a candidate list of nearly every row and fetching each by ID. Once more notes are indexed the regular FTS query takes over. The index and search run independently.

For a fresh profile run `bench/cold.mjs` with `--index --second`. The first `search` step during import can still be a partial server fallback. After import, `local-search` measures the first populated draw for `railways`. Add `local-search-remaining` for time to the complete count. The corresponding `local-broad` steps use `episode 77`. The harness checks the first matching Episode before and after the count completes.

The [22 December search measurements](bench/search-2026-12-22.jsonl) used two fresh million-Episode profiles and two immediate relaunches on the same Mac. During indexing, `railways` showed 192 matches in 57 and 35 ms and finished counting 166,666 in 13.56 and 12.28 s. Previously it showed nothing for 18.71 and 18.38 s. `episode 77` showed 38 matches in 24 and 41 ms and finished counting 64,503 in 4.68 and 4.92 s. Machine load varied. These measure a hidden GPUI window drawing against a synthetic server on loopback, excluding human input, display presentation and remote network latency.

The [older search runs](bench/older-search-2026-12-22.jsonl) used the same harness with 100,000 Episodes on loopback. On two fresh imports with indexing in progress, query `3100` showed the first of 20 matches in 18 and 35 ms. Query `100000` matched only the oldest Episode and showed it in 35 and 33 ms using the paired server. On two indexed relaunches the oldest match took 12 and 20 ms locally. The harness also selects all during both common searches and checks that the selection reaches the final count, then clears on a new search.

A separate database-only measurement on a copy of the million-Episode seed with 942,144 rows awaiting indexing found the first `3100` match in 90 ms and all 300 in 14.06 s. This used the release Rust core without a running indexer, server or UI. It measures a single run, with no guarantee of a cold disk.

#### Offline title preview prototype

Build the GPUI client with `--features verify,title-preview` to try this on a fresh import. The opt-in build creates a separate, positionless SQLite trigram index on Episode titles before the first catalogue insert. Triggers maintain it on inserts, title changes and deletions. Podcast names use the existing subscription index. Populated Libraries skip the new index, so opening an existing profile won't start a rebuild. The extra index and triggers persist in a test profile even after switching builds. Use a disposable profile for comparisons.

During indexing, if a global search misses the newest 8,192 Episodes, the client tries up to 192 matches in Episode and Podcast names. It checks up to eight candidate words with at least three characters, estimates selectivity up to 2,048 hits per word, then verifies every word against the names. A SQLite progress hook limits the extra lookup to roughly 100 ms, checked every 10,000 instructions. A miss or timeout leaves the existing server fallback and full local query available. A hit shows a provisional count while the app searches show notes.

Notes can introduce earlier matches. The client verifies that the displayed IDs appear in the same relative order in the full results, maps explicit selections to those IDs, and expands an explicit Select All to the entire result. A stale preview that can't be mapped safely cancels pending edits. Notes-only hits beyond the recent windows and queries containing only short words still depend on the server or the full local search.

Run `bench/cold.mjs` as above with `--offline-search --index --second`. The harness cuts off HTTP requests to the paired server at `replica` on both launches. It leaves the synthetic media fixture available. `oldest` measures the first draw of the exact oldest Episode in response to a search for its number. Add `oldest-remaining` for the time to the final result. `pending` counts the rows awaiting full indexing at each checkpoint. `titleIndexBytes` measures FTS block payload only. `databaseBytes` counts logical SQLite pages, including free space.

Each catalogue transaction stages the new row IDs and writes their titles to FTS in one statement when `deferSearch` clears. This makes titles searchable at the same commit as their Episode rows and sync cursor. Updates and deletions outside the batch are maintained individually.

To isolate the cost, run `node bench/title-import.mjs <100k-fixture>`. The [in-memory measurements](bench/title-import-2026-12-22.jsonl) rotate four modes over four runs and verify FTS integrity. Median process CPU time to insert 100,000 titles was 71 ms for plain inserts, 3,298 ms with one FTS update per insert, 395 ms for a direct bulk insert assuming contiguous row IDs and 633 ms with the prototype's staging table. Staging supports mixed pages of inserts and updates. This test uses Node SQLite and just the title column. It excludes notes, disk I/O, network and client rendering.

The [offline runs](bench/title-search-2026-12-22.jsonl) compare matching release builds with `verify` alone (`basefix`, `basecheck`) and with `verify,title-preview` (`batched`, `repeat`). Both keep selection when a sync retry republishes an unchanged preview. Earlier trials at 2ffb35c5 failed the Select All assertion mid-search at 100k and 1M and are excluded. All 24 completed launches agreed on final counts for all four queries.

Each pair below shows control / prototype medians. There were two fresh profiles per build at 10k, three at 100k and one at 1M, each followed by a fully indexed relaunch. The search times measure the oldest title. Launch times include the other benchmark steps.

| Episodes | Offline first draw | Final result | Indexed relaunch search | Launch to local catalogue | Launch to indexed |
| --- | ---: | ---: | ---: | ---: | ---: |
| 10k | 53 / 59 ms | 54 / 60 ms | 6.5 / 5.9 ms | 1.81 / 2.11 s | 3.04 / 3.38 s |
| 100k | 528 / 60 ms | 529 / 663 ms | 13 / 18.6 ms | 14.97 / 39.25 s | 24.94 / 59.79 s |
| 1M | 12,319 / 69 ms | 12.32 / 3.52 s | 18.1 / 18.0 ms | 153.08 / 134.20 s | 273.99 / 213.34 s |

The 10k Library builds the extra index but uses the ordinary small-list search. Every 100k and 1M prototype first draw for the oldest title came from the title preview. At 1M, 672,320 rows still awaited full indexing. SQLite grew by 27.4 MiB, including 26.9 MiB of title FTS payload. A common query (`railways`) still needed 16.8 s for the full count on the prototype, with 192 rows visible at 68 ms.

Other workloads varied during the runs. The control alone took 14.72, 14.97 and 34.54 s to import 100k, compared with 41.26, 32.03 and 39.25 s for the prototype. The 1M control ran under heavier load than the prototype. These runs show that the offline preview works. They do not isolate the effect on total sync time. Keep it opt-in pending controlled import measurements.

#### Small Boat VM rerun

The [Boat comparison](bench/title-search-boat-2026-12-22.jsonl) used one isolated Linux x86-64 VM with two vCPUs, 3.8 GiB RAM, Xvfb and software Vulkan. The release client and server ran together on loopback after compilation and seeding finished. The harness disconnected the API at local handover. Both builds returned the expected four final counts in all 24 launches. The [title insertion benchmark](bench/title-import-boat-2026-12-22.jsonl) measured median CPU times of 93 ms plain, 3,028 ms per-row FTS, 362 ms direct batch and 552 ms staged per 100k titles.

Each cell shows standard / title-preview times. Fresh profiles alternated order for two pairs at 10k and three at 100k. The one 1M pair ran preview first. Each fresh launch had an immediate indexed relaunch. Search columns measure the oldest Episode offline. The first result can be provisional while show notes are searched.

| Episodes | First result | Final result | Indexed relaunch search | Launch to local catalogue | Launch to indexed |
| --- | ---: | ---: | ---: | ---: | ---: |
| 10k | 97 / 72 ms | 100 / 74 ms | 16.6 / 22.4 ms | 6.59 / 4.55 s | 7.82 / 5.95 s |
| 100k | 403 / 130 ms | 404 / 367 ms | 42.8 / 34.2 ms | 44.22 / 56.37 s | 131.06 / 133.50 s |
| 1M | 4,824 / 1,397 ms | 4.83 / 5.72 s | 72.7 / 92.5 ms | 12m 46s / 21m 53s | 16m 04s / 25m 59s |

At 1M, the first server rows appeared after 3.06 / 3.64 s. The first scroll took 7.66 / 1.52 s including data fetch and 11.6 / 6.8 ms for the slowest draw. The title index added 27.4 MiB to SQLite. The prototype showed the rare title earlier on all four eligible runs, while catalogue import took longer in each pair. Keep it opt-in. At 10k the client bypassed the title preview.

The first 1M attempt imported in 16m 42s but the 600-second audio fixture ended before the playback continuity assertion. It is excluded. Both completed 1M runs used 3,100 seconds of generated audio with the same binaries and assertions. The difference between prototype attempts shows the timing variability even on this VM. These results do not isolate the index's exact cost or predict physical rendering latency.

#### Earlier first-use measurements

The [22 December cold runs](bench/cold-2026-12-22.jsonl) compare this build with commit 68c68d26. Values are medians. Time to the first page with the full count starts at the client's first window, and `synced` includes the bench's own steps. The 10k rows have six runs each, 100k four, and 1M one.

| Fresh profile | First page with full count | First scroll | Jump to middle | Play | First search | Synced |
| --- | --- | --- | --- | --- | --- | --- |
| 10k, before | 710 ms | 7 ms | 7 ms | 307 ms | 24 ms | 1.1 s |
| 10k, now | 50 ms | 11 ms | 9 ms | 75 ms | 14 ms | 0.7 s |
| 100k, before | 13.8 s | 8 ms | 7 ms | 439 ms | 322 ms | 15.1 s |
| 100k, now | 53 ms | 19 ms | 18 ms | 63 ms | 63 ms | 7.4 s |
| 1M, before | over 120 s | – | – | – | – | – |
| 1M, now | 67 ms | 274 ms | 181 ms | 232 ms | 1.6 s, partial | 110 s |

Before, every step after the listing waited for the import. Now they run during it. The 1M run before this change stopped at the bench's 120 s step limit with 510,541 Episodes, so it has no row in the file. The sync gain also includes the index and totals changes above. Search indexing finished 27.7 s after launch at 100k (41.7 s before) and 386 s at 1M, one run each.

A finished, fully indexed 1M profile took a median 1.28 s to its first rows, 1.82 s to the middle and 24 ms to play over three launches. Its first search took 9.9 s from a cold disk and 0.38 s when repeated. Playback in these runs uses a virtual clock, so `play` excludes audio output.

The [22 December 2026 GPUI runs](bench/interactive-2026-12-22.jsonl) used a synthetic local server and hidden release builds on a Mac under varying load. The `interactive` build introduced progressive sync. The `stream` build added on-demand Episode lookup for playback. Each row identifies the executable by SHA-256. Fresh launches drew a first scroll with 498 Episodes available in 0.46–1.23 s at 10k, 0.40–1.26 s at 100k and 2.97 s at 1M. The corresponding full catalogue times were 1.70–2.58 s, 42.4–59.6 s and 23 min. The 1M fresh run used only the first build. The smaller sizes ran once per build. All six launches with the optional idle check passed.

The 1M fresh profile had 1,000,000 Episodes and 2,858 Podcasts at exit, with 942,144 Episodes still awaiting search indexing. A copy of that profile opened in the streaming build and drew its first populated scroll in 8.67 s. An older 1M profile took 9.09 s. These times exclude copying the test database. The separate blocked-page playback test verifies streaming and continuity without measuring time to first audio.

The driver verifies the server count and opens the Benchmark Episodes View in the actual desktop clients. After four warm-ups, it scrolls down eight rows at a time for twenty samples, with an 80 ms pause before each request. It checks the first and eighth target titles and visible range. GPUI draws the scene and checks the list offset, viewport and backing titles. AppKit checks populated table cells and waits through placeholders. Chromium checks the virtualized DOM rows and bounds. Each endpoint includes different framework work. These are programmatic scroll-to-layout timings. They exclude physical trackpad input, display presentation and continuous frame pacing.

The next sample reaches Episode 201, the first row beyond the old GPUI page boundary. Native Mac and GPUI also request the middle and the start of the final 200 rows. GPUI now scrolls to the requested row in the full list. It includes any wait for missing rows and redraws until the eight requested Episodes are populated. Electron's incremental list gets the common sequential test only. The memory sample covers the client process tree after these requests, before the sidebar experiment. Initial loading includes a fresh sync and does not represent reopening a saved Library.

On larger GPUI runs the diagnostic compares full and limited sidebars on the same final 200 rows. It temporarily omits all but 29 podcasts from the sidebar model for one of each pair of draws, alternating the order and restoring all items. This leaves the episode data unchanged. The diagnostic runs only in the verification binary and is excluded from the main scrolling numbers.

To measure the Mac interfaces against the same synced data, use a fresh output path for the seed and leave that fixture server running. The native driver checkpoints the test database after the process exits and copies it before profile cleanup. The GPUI and native test sessions share a test device identity in this mode, so run them sequentially and use only synthetic data.

```sh
PODLIST_SAVE_SCALE_SEED=target/full/catalogue.sqlite node bench/run.mjs scale 1000000 "$origin" native
PODLIST_SCALE_SEED=target/full/catalogue.sqlite node bench/run.mjs scale 1000000 "$origin" gpui native native gpui gpui native
```

The summary separates preloaded and fresh runs. A failed run is excluded. The GPUI driver additionally records completed samples before each jump in `target/full/scale-checkpoints.jsonl`. That diagnostic log contains partial runs and is excluded from the summary.

The million-episode Electron comparison uses the same fixture rows in Electron's own schema. To reproduce the preloaded run, pass the local synthetic server database as `fixtureDb`. Use only disposable data. The template and seed directories must be new. The seeder assumes the VFS layout of the pinned Electron and wa-sqlite versions. It reads the client's schema and migrations from an isolated template after Electron exits, checks the synthetic feed count and episode count, fills the catalogue from the read-only fixture and advances the test catalogue cursor. This bypasses bulk transfer for the scroll test.

```sh
node bench/run.mjs electron-template "$origin"
python3 bench/electron-seed.py "$fixtureDb"
PODLIST_SCALE_SEED=electron node bench/run.mjs scale 1000000 "$origin" electron electron electron
```

#### Continuous scrolling on 18 December 2026

[Report](https://generatedpages.burmese-mountain.ts.net/podlist-continuous-scrolling/) · [Main runs](bench/scroll-continuous-2026-12-18.jsonl) · [Million-episode repeat](bench/scroll-confirm-2026-12-18.jsonl). Pass either JSONL file to `node bench/scale-results.mjs`. Each cell reports median / p95 milliseconds for 60 eight-row moves across three launches.

| Episodes | GPUI | Native Mac | Electron |
|---|---:|---:|---:|
| 10,000 | 2.18 / 4.23 | 2.69 / 3.23 | 12.25 / 16.70 |
| 100,000 | 1.41 / 5.53 | 3.12 / 4.05 | 8.30 / 10.00 |
| 1,000,000 | 2.31 / 4.05 | 2.63 / 5.75 | 13.50 / 17.70 |
| 1,000,000 repeat | 1.92 / 5.52 | 3.69 / 6.64 | 13.25 / 18.00 |

Median time to reach Episode 201 fell to 1.79, 1.64 and 3.55 ms in GPUI. At one million episodes, the middle and final range took 8.95 and 8.34 ms. Drawing with all 2,858 sidebar podcasts took 1.44 ms versus 1.49 ms with 29, using the median of three launch medians. The 10,000-episode steady scroll median rose from 1.27 to 2.18 ms. Fixture generation and sync overlapped some smaller trials.

One GPUI move took 412.4 ms on the first million-episode run under variable system load. The repeat rotated client order under lighter load and peaked at 6.16 ms for GPUI. The cause is unresolved. Footprints after scrolling were 136, 134 and 1,880 MiB for GPUI, native Mac and Electron in the first run, then 135, 134 and 1,864 MiB in the repeat. The native preparation run returned invalid memory samples and is excluded. Three preliminary 100,000-episode GPUI trials failed the separate sidebar check. The hidden-window driver now requests missing rows again and verifies titles before comparing draws.

#### Earlier paginated build on 18 December 2026

[Report](https://generatedpages.burmese-mountain.ts.net/podlist-scrolling/) · [Raw measurements](bench/scroll-2026-12-18.jsonl). Run `node bench/scale-results.mjs bench/scroll-2026-12-18.jsonl` from this directory.

Each pair below is median / p95 in milliseconds for eight-row scroll requests, with 60 measurements across three launches per cell. The 10k and 100k clients synced first. At one million the two Mac clients used copies of the same synced database and Electron used its own schema populated from the server catalogue. Background fixture creation and sync overlapped some runs. The endpoints and test load make small differences inconclusive.

| Episodes | GPUI | Native Mac | Electron |
|---|---:|---:|---:|
| 10,000 | 1.27 / 1.72 | 2.23 / 4.44 | 9.05 / 13.50 |
| 100,000 | 2.21 / 10.30 | 1.68 / 2.22 | 7.85 / 12.00 |
| 1,000,000 | 13.16 / 17.78 | 1.77 / 2.82 | 5.05 / 7.00 |

The median GPUI jump to Episode 201 took 39, 42 and 393 ms respectively. At one million the GUI process trees occupied 105, 110 and 1,884 MiB after scrolling in GPUI, native Mac and Electron respectively. The last-page GPUI experiment reduced the median of the three run medians from 38.9 ms with 2,858 podcasts to 3.2 ms with 29. See pod-apx.40.

A separate fresh million-episode native trial reached the View in 279 seconds and appears separately in the raw file. The corresponding GPUI trial loaded the View and timed out after 10 seconds on the final page request. All three preloaded retries with a 90-second timeout completed. Electron's separate fresh sync was stopped after more than 20 minutes with an incomplete catalogue. Neither incomplete trial is included.
