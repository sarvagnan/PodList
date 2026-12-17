# Cross-client sync

Run from the repository root on the host Mac. The run uses one fresh demo Library inside
a throwaway clone of the prepared `podlist-ui` Tart VM, one Chromium profile, and the
disposable `podlist` Android AVD in an existing Boat sandbox.

1. Install the checkout's pinned JavaScript dependencies and Playwright Chromium.

   ```sh
   pnpm install --frozen-lockfile
   pnpm --dir packages/web exec playwright install chromium
   ```

2. Build the two Android APKs with the persistent test runner. Set the Android Studio
   JBR and SDK paths used for local Android builds if they are absent from your shell.

   ```sh
   export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
   export PODLIST_JAVA_HOME="$JAVA_HOME" ANDROID_HOME="$HOME/Library/Android/sdk"
   (cd apps/android && ./gradlew -PpodlistCrossClientSync=true :app:assembleDebug :app:assembleDebugAndroidTest)
   ```

3. Boot the API 36 x86_64 `podlist` AVD in the existing KVM-enabled Boat sandbox.
   In a separate terminal run the reverse forward using the sandbox ID and a free
   host port. Leave it running through the test.

   ```sh
   export BOAT_SANDBOX=bx_YOUR_SANDBOX PODLIST_SYNC_PORT=51281
   boat forward "$BOAT_SANDBOX" --reverse --local "$PODLIST_SYNC_PORT"
   ```

4. In the host test terminal use the same values and run the harness.

   ```sh
   export BOAT_SANDBOX=bx_YOUR_SANDBOX PODLIST_SYNC_PORT=51281
   scripts/cross-client-sync/run.sh
   ```

   The harness builds the web and Mac targets, waits for any running Tart VM,
   starts its clone and relays, copies the two APKs to Boat and installs them on the
   verified `podlist` AVD. It clears PodList data there once before Connect. The
   sandbox needs `curl` and the Android SDK's `adb`. Set
   `PODLIST_SYNC_BOAT_ADB` if it lives outside `$HOME/android-sdk/platform-tools/adb`
   and `PODLIST_SYNC_ANDROID_SERIAL` if the emulator is outside the default
   `emulator-5554`. The `PODLIST_UI_VM`, `PODLIST_SYNC_APP_APK` and
   `PODLIST_SYNC_TEST_APK` environment variables override the default VM and APK locations.

5. Read `podlist-grading/cross-client-sync/<run>/report.md`. The run directory also
   has `listening.json` with per-device offline contributions, each handoff's start
   and stop positions, listening time and the snapshots before and after Rewind.
   It also contains client and infrastructure logs, Mac xcresults and any failure
   screenshots and browser traces. On completion the harness removes its Tart clone
   and the APK staging directory. Stop your reverse forward and emulator when done.

## Assertions

| Phase | What the clients and server verify |
| --- | --- |
| Connect | All three Libraries show Default, Commute, Workshop, Deep Field, Market Hours and Slow Build. |
| Web edits | Web renames Commute, stars Rice, marks Currency Played and adds Joinery to Workshop. Mac and Android check the resulting name, marks and Entry order. |
| Mac edits | Mac renames Workshop and stars Joinery. Web and Android check both changes. |
| Android edits | Android renames Commute and stars Lighthouses. Web and Mac check both changes. |
| Offline conflict | Both native server routes lose TCP connections. Mac records the older Notebook position and Android the newer one. Android ships first. Mac ships last. All three show Workshop Offline Mac, Joinery → Notebook → Chair, and Android's position for Notebook. Both devices contribute listening time, even though only one position wins. Replaying the listening operations and the Mac move must leave the cursor, totals and State unchanged. |
| Playback | Android advances and pauses Notebook. The same Entry then goes Android → Mac → web → Android → web → Mac → Android. Each receiver starts audio from the incoming position, observes it advance, skips ahead 30 seconds and pauses. The server must receive the new position and extra listening time. |
| Finish | The web player resumes Notebook, seeks into its Played threshold and pauses before the next Entry starts. The server records a playback finish. Each client checks History, time listened, Episodes finished and streak. |
| Rewind | Web rewinds to an earlier listening stretch. The Playlist cursor and position must return to that point, with Entry order intact. History and the playback finish go away. The permanent listening log must stay identical. All three clients check the result. |
| Delete, Restore and Undo | Mac deletes Commute, Android sees it in Trash and Web restores it. Mac waits for the restoration, then deletes the Playlist again and undoes that deletion. Web and Android see the restored Playlist. A separate [Mac test](../../apps/apple/Tests/PodListUITests/PlaylistEditingTests.swift) verifies that undoing the original deletion after a peer restore preserves Redo and sends no duplicate edit. |
| Subscribe and paging | Web subscribes to the 500-Episode Long listening feed, which spans two native catalogue pages. All three clients find Episodes 001 and 500. Web unsubscribes and all three Libraries drop the Subscription. |
| Version refusal | A protocol-1 HTTP probe pushes a staged edit, gets HTTP 426 with `UpdateRequired` on pull, then retries the same operation after upgrading. The edit is delivered once, the outbox is cleared after recovery, and each current client shows the resulting rename. |

The guest demo binds to the guest IP. Mac reaches it through a guest loopback relay,
web through the host's loopback relay at `http://localhost:PORT`, and Android
through Boat's reverse forward at `http://10.0.2.2:PORT`. During the offline phase
the relays close existing connections and reject new ones. Mac can still play the
separate guest fixture audio, and Android uses its downloaded copy of the Episode.
After the offline rename, the Android test checks that the edit is queued, then
opens Settings → Server to verify the offline notice and Retry sync. The temporary
snackbar can expire while the test returns to the Playlist directory.
The convergence assertions follow `latest-listen-wins`, `add-moves-existing-entry`
and `duplicate-operation-applies-once` in [the protocol vectors](../../packages/domain/protocol/vectors).

## How to interpret listening results

The demo uses generated audio. The tests observe the running players and their
reported positions. Audible quality, Bluetooth and background behaviour still
need hardware. Position is per Playlist. A skip advances position but contributes
no listening time. The harness adds the amounts in the delivered operations by
day and podcast and compares the result with the server log. This catches losses
and double counting independently of the winning position.

Chromium and the Mac VM check the visible History and statistics at their
respective display precision. Android checks History, Played, the Entry and the
statistics calculation using its synced local database. The clients use their
own calendar to interpret the recording devices' day keys. Compare all-time
totals when the machines are in different time zones. The two manual Played
marks in this fixture must never count as playback finishes.
