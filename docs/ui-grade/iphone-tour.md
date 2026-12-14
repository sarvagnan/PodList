# iPhone functional tour

The PodListPhoneTour scheme installs a separate simulator app. It opens a fresh in-memory Library with two shows, 215 Episodes and two Playlists. First run starts empty. The scrolling test uses 10,000 Episodes. The server case uses locally cached data and disables automatic sync. The test host clears only its own preferences at launch, including unfinished drafts. Ordinary PodList builds ignore the fixture.

Run from `apps/apple/Apps` with Xcode and a disposable iPhone simulator. Regenerate with `xcodegen generate` after changing project.yml. Supply the simulator identifier in SIMULATOR_ID. The script uses a copy of the generated test configuration to retain system recordings for successful tests. Each run gets its own folder under `apps/apple/.build/iphone-evidence`.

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
| Selection | Star two Episodes together, undo once, then check that Redo is available. |
| Playlists | Create and undo an empty Playlist. Select the Timeline segment, preview and cancel Rewind, then confirm it. Walk must show 0:45 in its row and in details while Default stays at 2:00. |
| Episode | Read the two saved positions for the same Episode. Open a link to Episode 215 and check that the original Episode remains paused. |
| Rotation | Show and hide the sidebar in landscape. Return to the same details in portrait. |
| Appearance | Check the episode list at accessibility size 2 in dark mode and measure both skip buttons. |
| Settings | Open Storage and Transfers from the cached server Library. |
| Accessibility | Run the system contrast, hit-region, description and clipped-text checks on the populated Episode list. |
| Scrolling | Measure a swipe up and back in the 10,000-Episode Library. Confirm the first Episode is reachable again. |

The cold link is injected into the same review binding used for incoming shared URLs. It exercises Library readiness, exact ID lookup, preview and cancellation. It does not launch Safari, a share host or Spotlight. The large-text test overrides the fixture's SwiftUI environment. VoiceOver, Voice Control, Reduce Motion and the system-wide text-size setting require separate runs.

## Simulator evidence from 14 December 2026

All 12 recorded tests passed with no skips on the build containing the Rewind fix. The result bundle contains 12 recordings and 18 accessibility trees. During review, the application screenshots for landscape showed a portrait crop and the Skip Outro setting was truncated. Both affected tests passed again with a full-display landscape capture and the shorter unit beside the numeric field. Use the focused rerun for those screenshots. The separately installed PodListPhone build reopened the Workshop Playlist with the disposable cached Library intact.

Xcode 27.2 ran the tour on the available iPhone 18 Pro simulator with iOS 27.2. The production Release build targeted generic iOS without signing. The app, Share and widget bundles all declare iOS 26 as their minimum. The host Swift suite passed 473 tests. Those tests include a saved two-podcast View with text, dates, Played, Starred, duration and Playlist membership conditions, reopening via a second editor and Undo. The physical switch interaction still needs a check. Two simulator taps on the membership row did not change the switch.

The initial system audit reported five contrast failures and one clipped title. The list now stops above the player, the Select action has a labelled symbol, and player text adapts to the space available. The same four audit categories passed on the populated list without exclusions. That evidence covers this screen and configuration only.

The original Timeline selector matched a button behind the sheet. Checking the selected segment and the Rewind preview exposed a stale position in both the Playlist row and Episode details after confirmation. Both now read current membership positions. The recorded run checks that cancelling leaves no Rewind edit, confirming offers Undo and only the chosen Playlist moves.

For three measured swipe pairs over 10,000 Episodes in the recorded run, the mean elapsed time was 5.45 seconds, the mean app CPU time was 0.76 seconds and the mean peak physical memory was 69,744 kB. The elapsed measurement includes XCTest gesture synthesis, scrolling and idle waits. Treat these numbers as a simulator observation. They cannot establish frame rate, battery use or performance on a physical phone.

## Independent review brief

Use the [chosen navigation](../design/iphone.md), [product behaviour](../design/product-behaviour.md), [six acceptance scenarios](iphone-parity.md#acceptance-runs) and [grading method](../../UI-GRADE.md#method). Give each independent reviewer the same build, results and device inventory. Identify every finding by screen, task, input, observed behavior and reproducible evidence. Record unavailable platforms separately. A successful compile, a visible button or a passing Mac test cannot establish an iPhone workflow pass.

In addition to the tour, examine offline edits through reconnect, failed import recovery, a partial feed, changing a Playlist while listening, restoration after termination, downloaded playback and Rewind during a conflicting edit. On a signed phone, include background transfers, Siri, interruptions, Bluetooth disconnect, AirPlay, Lock Screen, StandBy, widgets, Focus, notification permissions and Share. Compare small and large screens and check motion, contrast, touch targets, assistive technologies and sustained playback resource use. Record the build and fixture with each result. The iPad, tvOS and CarPlay interfaces have separate reviews.
