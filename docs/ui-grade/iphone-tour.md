# iPhone functional tour

The PodListPhoneTour scheme installs a separate simulator app. It opens a fresh in-memory Library with two shows, 215 Episodes and two Playlists. The server case uses locally cached data and disables automatic sync. The test host clears only its own preferences at launch, including unfinished drafts. Ordinary PodList builds ignore the fixture.

Run from `apps/apple/Apps` with Xcode and a booted iPhone simulator. Regenerate with `xcodegen generate` after changing project.yml. Supply the simulator identifier in SIMULATOR_ID and use a fresh result path for each run.

```sh
xcodebuild -project PodListApps.xcodeproj -scheme PodListPhoneTour \
  -destination "platform=iOS Simulator,id=$SIMULATOR_ID" \
  -parallel-testing-enabled NO -resultBundlePath "/tmp/PhoneTour-$(date +%s).xcresult" test
```

Open the result in Xcode. Each named checkpoint retains a screenshot and the accessibility hierarchy. The search test checks a match found only in show notes beyond the first page, saves it as a View and verifies its contents. The Playlist test creates an empty Playlist and undoes the creation. Episode details must show the two independently saved listening positions.

The three flows passed on iPhone 18 Pro with iOS 27.2 on 14 December 2026. They exercise the shared phone interface. The test host does not certify signed extensions, system audio handling, actual offline media playback, assistive technology use, energy consumption or independent design grading.
