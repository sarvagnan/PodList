# iPhone functional tour

The PodListPhoneTour scheme installs a separate simulator app. Most tests open a fresh in-memory Library with two shows, 215 Episodes and two Playlists. First run starts empty. The scrolling test uses 10,000 Episodes. The server case uses locally cached data and disables automatic sync. The test host clears only its own preferences at launch, including unfinished drafts. Ordinary PodList builds ignore the fixture.

For the offline playback tests, the tour app creates a fresh on-disk Library and imports a ten-minute silent WAV into its own download store. It reopens those files after termination. The publisher URL is deliberately unreachable and there is no server. Check the displayed position to confirm the audio clock advances. These tests do not exercise the network transfer or physical audio output.

The OPML test supplies XML directly to the editor. Its local publisher returns one timeout followed by a valid feed. This covers parsing, preview, subscription and retry. The Files picker, security-scoped URLs and a round trip through a real document provider require separate checks.

Run from `apps/apple/Apps` with Xcode and a disposable iPhone simulator. Use one simulator at a time. Verify the previous device is shut down before switching. The script blocks concurrent tours sharing the same user temporary directory. It cannot detect a simulator started separately in Xcode.

Regenerate with `xcodegen generate` after changing project.yml. Supply the simulator identifier in SIMULATOR_ID. The script uses a copy of the generated test configuration to retain system recordings for successful tests. Each run gets its own folder under `apps/apple/.build/iphone-evidence`.

```sh
../scripts/iphone-tour.sh "$SIMULATOR_ID"
```

To recheck individual flows, append test method names such as `testLandscapeSelectionSurvivesRotation testSettingsAndDownloads`. The script prints the result directory before the build starts. Open `PhoneTour.xcresult` in Xcode and select a test to see its recording. The same directory holds the build log, test log and summary.

For an ordinary run with only the explicitly retained screenshots and trees on success, use a fresh result path.

```sh
xcodebuild -project PodListApps.xcodeproj -scheme PodListPhoneTour \
  -destination "platform=iOS Simulator,id=$SIMULATOR_ID" \
  -parallel-testing-enabled NO -resultBundlePath "/tmp/PhoneTour-$(date +%s).xcresult" test
```

Open the result in Xcode. Each named checkpoint retains a screenshot and the accessibility hierarchy. See the test report for recordings, failures and measurements. Keep result bundles outside version control. To repeat a clean simulator build of the actual app, use a new derived data directory and run PodListPhone in Xcode on the same simulator with the matching disposable bundle ID.

```sh
xcodebuild -project PodListApps.xcodeproj -scheme PodListPhone \
  -destination "platform=iOS Simulator,id=$SIMULATOR_ID" \
  -derivedDataPath "$(mktemp -d)" PODLIST_PHONE_ID=app.podlist.ios.tabs build
```

## Interpreting the evidence

The production scheme includes the iOS app, a Share extension and a WidgetKit extension. Run an unsigned device build from the same directory to check Release compilation, product metadata and extension embedding.

```sh
xcodebuild -project PodListApps.xcodeproj -scheme PodListPhone \
  -configuration Release -destination 'generic/platform=iOS' \
  -derivedDataPath /tmp/PodListPhoneRelease CODE_SIGNING_ALLOWED=NO build
```

The tour host uses `app.podlist.ios.uitour`. The disposable production build above uses separate identifiers for the app, extensions and shared container. Use the [provisioning notes](../../apps/apple/README.md#iphone-ipad-apple-tv-and-carplay) for signed hardware. CarPlay requires separate approval and a build setting.

| Area | Observable result |
| --- | --- |
| First run | An empty Standalone Library offers starter Views and a skippable introduction. Default is visible after skipping. |
| Search | The cached server Library finds Episode 215 through show notes and saves the match as a View. |
| View membership | Tap the switch in Edit View, close and reopen the editor, then undo. The count goes from 215 to 213 and back to 215. |
| Selection | Star two Episodes together, undo once, then check that Redo is available. |
| Selection across pages | Select Episode 3, scroll past the first 200 and select Episode 215. Add both to Walk with Play Next. Verify their order, Default's paused position and the result of one Undo. |
| Queue | Select 4 then 3, cancel the picker, then add both with Play Next to Walk. Verify the order is 3 then 4, Default stays active and a single Undo removes both. |
| New Playlist | Select the current Episode. Check that Play Last is unavailable for its current Playlist. Choose New Playlist, enter the duplicate Walk, correct it to Walk home, then use Play Last. Undo removes only Walk home. |
| Trash | Confirm Default has no rename or delete controls. Delete Walk, check its expiry in Trash and restore it with its position intact. |
| Offline playback | Play Default, switch to Walk, skip 30 seconds, pause, terminate and relaunch. Check the exact paused time, resume and switch back to Default at its own position. |
| Chapters | On the downloaded Episode, seek forward from 2:00 to 2:06 and back. Arm End of Chapter while paused, then play. Confirm the timer clears and playback stops on the same Episode at the boundary. Check that the main transport, chapter, speed and sleep controls are at least 44 points in both dimensions. |
| Unsubscribe | Tap the green check and scroll. Verify it resets. Repeat with Back. Two consecutive taps keep the podcast open with Subscribe available and the paused Episode intact. Undo restores the cached subscription without a network request. |
| Now Playing | Open the player from All Episodes, set 1.5× and End of Episode, remove the only upcoming entry and undo. Close the drawer and verify All Episodes returns with Default paused at 2:00. |
| Playlists | Create and undo an empty Playlist. Select the Timeline segment, preview and cancel Rewind, then confirm it. Walk must show 0:45 in its row and in details while Default stays at 2:00. |
| Episode | Read the two saved positions for the same Episode. Open a link to Episode 215 and check that the original Episode remains paused. |
| Rotation | Show and hide the sidebar in landscape. Return to the same details in portrait. |
| Appearance | Check the episode list at accessibility size 2 in dark mode and measure both skip buttons. |
| Settings | Open Storage and Transfers from the cached server Library. |
| Listening Stats | Saved positions alone show No Listening Yet. With 90 seconds of listening today, one playback finish and one manual Played, check that the week, month and all-time totals each show 1:30 and one finish. Verify a one-day streak and the Science total. |
| OPML | Preview four outlines containing a duplicate and a known feed. Verify three distinct feeds, one skipped, one added and one failed. Retry and check both new podcasts appear exactly once. |
| Accessibility | Run the system contrast, hit-region, description and clipped-text checks on the populated Episode list. |
| Scrolling | Measure a swipe up and back in the 10,000-Episode Library. Confirm the first Episode is reachable again. |

The cold link is injected into the same review binding used for incoming shared URLs. It exercises Library readiness, exact ID lookup, preview and cancellation. It does not launch Safari, a share host or Spotlight. The large-text test overrides the fixture's SwiftUI environment. VoiceOver, Voice Control, Reduce Motion and the system-wide text-size setting require separate runs.

## Simulator evidence from 14 December 2026

### Latest iPhone SE run

Xcode 27.2 ran 25 tests on the iPhone SE (3rd generation) with iOS 26.5. The full run passed 24 with no skips. The remaining test looked for a separate value where SwiftUI exposed a combined label such as “This week, 1:30 listened · 1 Episode finished”. The recorded hierarchy showed the correct totals. The test now checks each complete label.

The focused rerun passed all six tests on the corrected build. It covered listening totals, batch Undo, cross-page selection, large text in dark mode, chapter seeking and sleep, and Now Playing queue edits. It also checked 44-point targets in the selection bar and drawer after the icon padding moved inside the controls. Each of the 25 tests has a passing result across the two runs.

Three measured swipe pairs over 10,000 Episodes on the SE averaged 5.65 seconds elapsed, 0.84 seconds of app CPU time and 72,365 kB peak physical memory. These measurements include XCTest gesture synthesis and idle waits.

After the target changes in fb82ee3b, unsigned Release builds succeeded for generic iOS and tvOS devices. The iOS app contained both the Share and widget extensions. The tvOS build skipped App Intents metadata extraction because that target has no AppIntents framework dependency. These builds leave iPad and Apple TV interaction testing open.

### Earlier runs

All 12 recorded tests passed with no skips on the build containing the Rewind fix. The result bundle contains 12 recordings and 18 accessibility trees. During review, the application screenshots for landscape showed a portrait crop and the Skip Outro setting was truncated. Both affected tests passed again with a full-display landscape capture and the shorter unit beside the numeric field. Use the focused rerun for those screenshots. The separately installed PodListPhone build reopened the Workshop Playlist with the disposable cached Library intact.

Xcode 27.2 ran the original tour on the iPhone 18 Pro simulator with iOS 27.2. The production Release build targeted generic iOS without signing. The app, Share and widget bundles all declare iOS 26 as their minimum.

On iPhone SE (3rd generation) with iOS 26.5, 16 of 17 tests passed on the first run. The contrast finding reproduced when the SE ran alone. The new Now Playing test passed separately. Reducing vertical row padding brought five full rows above the player at standard text size. A focused rerun passed the same accessibility audit without exclusions. These results span several builds.

On iPhone 18 Pro Max with iOS 27.2, the focused accessibility audit passed. The run stopped during rotation when Apple simulator services crashed even with only this simulator running. Rotation, large text in dark mode, scrolling and Now Playing remain unverified on this size.

Focused reruns verified View membership, batch queueing, Trash recovery and offline playback. The membership test activates the switch itself. Tapping the row label left the filter unchanged. Select now keeps its toolbar space during loading so a tap on Edit View reaches the intended control. The list accessibility audit passed again after this change.

The host Swift suite passed 476 tests. Those tests include a saved two-podcast View with text, dates, Played, Starred, duration and Playlist membership conditions, reopening via a second editor and Undo. They also verify that AVFoundation reads MP3 and M4A downloads under their hashed filenames. Before the fix the simulator player stalled at 2:00. It now identifies local audio from the file contents, plays the downloaded WAV and restores each Playlist's own position after relaunch.

The initial system audit reported five contrast failures and one clipped title. The list now stops above the player, the Select action has a labelled symbol, and player text adapts to the space available. The same four audit categories passed on the populated list without exclusions. That evidence covers this screen and configuration only.

On the SE, the recorded chapter, Now Playing and offline relaunch tests passed together after enlarging the controls. The chapter test uses AVPlayer's clock and checks for a pause at 2:06 with one second of tolerance. Separate runs verified cancelling an armed Unsubscribe, keeping the podcast page open and undoing the change. The two complete feeds in this fixture are already cached.

The original Timeline selector matched a button behind the sheet. Checking the selected segment and the Rewind preview exposed a stale position in both the Playlist row and Episode details after confirmation. Both now read current membership positions. The recorded run checks that cancelling leaves no Rewind edit, confirming offers Undo and only the chosen Playlist moves.

For three measured swipe pairs over 10,000 Episodes in the recorded run, the mean elapsed time was 5.45 seconds, the mean app CPU time was 0.76 seconds and the mean peak physical memory was 69,744 kB. The elapsed measurement includes XCTest gesture synthesis, scrolling and idle waits. Treat these numbers as a simulator observation. They cannot establish frame rate, battery use or performance on a physical phone.

## Independent review brief

Use the [chosen navigation](../design/iphone.md), [product behaviour](../design/product-behaviour.md), [six acceptance scenarios](iphone-parity.md#acceptance-runs) and [grading method](../../UI-GRADE.md#method). Give each independent reviewer the same build, results and device inventory. Identify every finding by screen, task, input, observed behavior and reproducible evidence. Record unavailable platforms separately. A successful compile, a visible button or a passing Mac test cannot establish an iPhone workflow pass.

In addition to the tour, examine offline edits through reconnect, failed import recovery, a partial feed, changing a Playlist while listening, restoration after termination, downloaded playback and Rewind during a conflicting edit. On a signed phone, include background transfers, Siri, interruptions, Bluetooth disconnect, AirPlay, Lock Screen, StandBy, widgets, Focus, notification permissions and Share. Compare small and large screens and check motion, contrast, touch targets, assistive technologies and sustained playback resource use. Record the build and fixture with each result. The iPad, tvOS and CarPlay interfaces have separate reviews.
