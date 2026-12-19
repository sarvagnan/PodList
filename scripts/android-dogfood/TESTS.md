# PodList Test · field guide

Use Android 14 or later. Each numbered step is a separate check. Run the steps by hand or start `python3 test_drive.py` on your computer to record each result. Use a disposable Library. Start at low volume. Restore any system settings you change, even if you stop early.

## smoke · First listen · 5 minutes

1. Open **PodList Test**. On a fresh install choose **Start on this device**. Check that Views, Playlists and Library open and Default exists. On a repeat visit, check for the Library you left behind.
2. Open **Library → +**. Search by name for a podcast you know or paste a public RSS feed address. Subscribe, return to Library and open the podcast. Expect one subscription and playable Episodes. Use a show with at least four Episodes.
3. Create a test Playlist called **Walk**. Add three Episodes to it in a known order using Play last. Confirm the order in Entries. On repeat visits use a new Playlist name.
4. Play the first Entry for 20 seconds. Expand the mini player, seek forward, pause and resume. The right recording should play once and the position should follow the audio. Pause before continuing.
5. Go Home, reopen PodList Test and check that the same Playlist, Episode and paused position remain. Long press the launcher icon and try the Library shortcut. It should open the test app even if regular PodList is installed.

## audio · Headphones, lock screen and sleep · 6 minutes

Use Walk with two or more Entries and a real podcast longer than three minutes.

1. Pair headphones. Start playback and lock the screen for a minute. Confirm uninterrupted sound and correct Episode and podcast names on the system media card. Note whether notification permission was granted.
2. Pause and resume using the headset. Try the lock-screen skip controls where available. Expect one response per press, about 15 seconds back and 30 seconds forward away from the ends. Unlock and compare the in-app position.
3. Start audio in a second app that takes audio focus. PodList should yield. Stop the other app and resume PodList if needed. Check for one audible stream at the previous position.
4. While playing quietly, unplug or disconnect the headphones. Check that playback pauses without unexpectedly continuing over the speaker. Reconnect and resume manually.
5. Set **Sleep → Custom duration** to one minute with over two minutes left in the Episode. Lock the phone. Expect playback to stop at the timer and stay paused on unlock.
6. Cancel any timer, then seek near the end of a non-final Entry. Let it finish naturally. Verify one advance to the expected next Entry and a sensible Listening Timeline.

## queue · Editing, recovery and switching · 5 minutes

Use test data and leave Clear on Played off for this run.

1. Drag the last of three Entries to the top. Check the order, Undo and Redo. Confirm each changes just that move and leaves the correct playing Episode loaded.
2. Play part of Walk, pause, then switch to a second test Playlist with a different Episode. Play and pause there. Switch back and confirm Walk remembers its Entry and position.
3. Long press an Episode in a podcast, select another, then add both to a test Playlist. Check that the count, batch order and resulting Entries agree. Undo and check that both additions go away.
4. Open New Playlist and enter **Train draft** without saving. Press Home and return from Recents. Check the text and cursor. Save once and verify one Playlist. Undo creation and Redo. Expect a usable screen throughout.
5. Pause audio, swipe the app away in Recents and reopen. Expect saved changes, no surprise playback and a usable player. This checks reopening only. It does not establish process death.
6. Optional update check. If you have an older **PodList Test** build, record its Playlist order, stored downloads and paused position before installing this kit over it. After the update, time the first open and first search for a rare word. Check the saved data and resume playback. Skip on fresh installs. If the signing key differs, keep the old install. Never clear storage to make the update work.

## offline · Downloads and real network loss · 7 minutes

Use Wi-Fi, three fresh long Episodes and room for the files. Use public feeds for network tests. USB loopback stays reachable in airplane mode.

1. Request three manual downloads in quick succession. Check that at most two transfer at once and the remaining one waits if both slots are occupied. If they complete too quickly, mark this skipped.
2. Interrupt Wi-Fi and cellular data during a transfer, when safe. Confirm the incomplete download is never shown as stored. Reconnect, retry if needed and check for one completed copy.
3. Pause, disable connectivity again and play a fully stored Episode. Seek well beyond the buffered part. Lock and unlock. The recording should keep playing.
4. While offline, try a different, never-played and unstored Episode. Expect a clear failure and a way to retry. Restore connectivity, retry and check for recovery without duplicate Entries.
5. Remove only a test download. Verify its stored indicator clears and the original Episode remains available to stream.

## rotation · Phone, tablet and fold transitions · 6 minutes

Enable auto-rotate. Watch the entire motion, including the first frame after each change. Run on each device. Skip unsupported modes.

1. Scroll deep into a podcast and note the top title. Turn portrait → landscape → portrait. Watch for blank panes, jumps, a stray keyboard or clipped controls. Verify the same content and scroll neighbourhood return.
2. Type part of a new Playlist name with the keyboard open. Rotate both ways and continue typing after each turn. Confirm the label, caret and Create action remain reachable without duplicated text. Discard the test draft.
3. Repeat both turns with audio running, first in the mini player and then in Now playing. Expect the same recording, continuous position, no repeated sound and no unexpected collapse.
4. On a tablet, narrow and widen a split-screen window with an Episode open. Check that its parent remains selected when the directory returns and Back returns to the correct list.
5. On a Fold, start listening on the cover. Open flat, bend to book, then tabletop and close to the cover. Repeat in reverse. Check playback, tappable controls clear of the hinge and return to the same Episode. Record the device’s continue-on-cover setting if it sleeps.
6. Repeat cover → open → cover with a scrolled list, then with an unsaved draft and keyboard. Check the first visible row, draft, caret and focus after each handoff. Discard only the draft.

## access · Accessibility and external input · 6 minutes

1. Switch light → dark → light while playing. Check system bars, text, progress and focused controls in both themes. Try increased contrast and reduced motion if available.
2. Set text to the largest size. Open Sleep, Switch Playlist and a long Episode title. Check that labels do not overlap, choices remain distinct and every action can be reached by scrolling. Restore the original display settings.
3. With TalkBack, navigate Library → podcast → Episode. Play, pause and return using spoken actions. Verify meaningful names, selection, progress and focus order. Check that playback updates do not interrupt reading. Restore TalkBack.
4. With a hardware keyboard use Ctrl+F and start typing immediately. Tab and Shift+Tab through the results. Check visible focus and no lost letters. In selection mode use Ctrl+A and confirm the count changes.
5. Secondary-click an Episode with a mouse or trackpad. Expect its own context menu. Dismiss and check that the same list remains.

## scroll · Large Library and responsiveness · 4 minutes

Use a podcast with 500 or more Episodes or the optional USB test feed. For frame counts run this suite separately with --usb. Leave battery and refresh settings constant.

1. Open the large podcast, wait for it to load and note how long it took. Fling eight times, alternating down and up. Note recurring pauses, blank rows or delayed touches. Repeat while audio plays.
2. Type a distinctive title into Search Episodes, clear it and open a result after searching again. Check that older results never replace newer ones and Back remains responsive.
3. Switch to dark mode and repeat the eight flings. Note temperature, power-saving mode and whether audio stuttered. Restore the original appearance.

## extras · Optional server and car · 5 minutes

1. Only with a disposable PodList server and a second test client, create a uniquely named test Playlist while disconnected in the server Library. Reconnect and check that it arrives exactly once on the other client. Do not copy a personal Library into a server.
2. With the vehicle parked and Android Auto available, browse Playlists → Entries and play a test recording. Compare the phone and car position after pause and resume. Skip if the host does not expose the sideloaded test app.
