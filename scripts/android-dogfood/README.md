# PodList Test for Android

One APK for Android 14+ phones, tablets and foldables. **PodList Test** has its own Library, storage, shortcuts and settings under `app.podlist.dogfood`. It uses the regular release transport, is non-debuggable and is signed with a local Android development key. Keep this kit for testing. Updates must use the same key.

## First five minutes

Already have an older **PodList Test** build? Read **queue step 6** in the field guide before updating if you want to test data retention.

1. Transfer **PodList-Test.apk** to the device and open it in Files. If needed, allow installs from that source temporarily and turn that permission off afterwards. Keep any existing PodList install.
2. Open **PodList Test** and choose **Start on this device**. Open **Library → +**, search for a podcast or paste a feed URL, then Subscribe. No account or PodList server is required. Use Wi-Fi and a public podcast you trust.
3. Follow [the field guide](TESTS.md) starting with **smoke**. All checks work as a paper checklist. Use a real recording for audio quality, network interruptions and headset tests.

## Pair with your server

1. Connect the phone to the server’s private network. In an administrator browser on your computer, open **Settings → Server → Manage devices and server access → Create pairing link**.
2. In PodList Test, choose **Connect to a server** on first launch or **Settings → Server** later. Tap **Scan QR code** and allow camera access when prompted.
3. Scan the QR on the computer. Verify the address before tapping **Connect**. A link works once and expires after five minutes. Create a fresh link for each device.
4. If camera access is unavailable, paste the link or enter the address and code. Scanning with the regular Camera app opens a browser.

## Guided tests on your computer

Extract the entire ZIP, open a terminal in the extracted PodList-Test folder and use Python 3.9 or later. No Python packages, Android Studio or USB connection are required for the guided checks.

```sh
python3 test_drive.py smoke
python3 test_drive.py audio
python3 test_drive.py queue
python3 test_drive.py offline
python3 test_drive.py rotation
python3 test_drive.py access
python3 test_drive.py scroll
python3 test_drive.py extras
```

Run one command per session, or use `python3 test_drive.py all`. Complete the smoke steps first so you have a test Playlist. Enter **p**, **f**, **s** or **q** to pass, fail, skip or quit. Add a short note on the same line, e.g. `f Audio stopped when I closed the Fold at 01m23s`. Mark anything unobserved as skipped. Exit status 1 indicates a failure and 2 an early quit. Read the counts even on success.

Each answer is saved to a new session under `results/drive-*.json`. Review the file before sharing it. Include model, OS, accessories, steps, expected and actual behaviour. Keep private feeds, credentials and personal details out of notes. No automatic uploads, screenshots, logcat, recordings or device serials. Without USB the digest identifies the kit only.

## Optional USB install and measurements

Install Android SDK Platform-Tools on your computer, authorize USB debugging on a trusted computer and connect one physical device. For multiple devices select one using `ANDROID_SERIAL`. Disable USB debugging when finished if you enabled it for this test.

```sh
python3 test_drive.py install
python3 test_drive.py check
python3 test_drive.py rotation --usb
python3 test_drive.py scroll --usb
```

Install verifies the bundled file, uses `adb install -r` and checks the installed package digest. Skip install if you used Files. Check verifies the installed APK against this kit. If signatures differ, keep the existing data and get a matching build. These scripts never uninstall, clear storage, run instrumentation or change system settings. The project's regular instrumentation runner clears data and is unsuitable for this session.

Open the app before starting a suite with `--usb`. The runner records available Android frame totals, janky frame counts, process ID and memory (PSS in KiB) before and after each suite. Compare counters only within one process when totals increase. Missing values, restarts and counter resets are inconclusive. The counters cover the whole suite including unrelated frames. They cannot establish input latency or a formal frame-time grade. Your observations determine each outcome.

## Optional repeatable feed

In a separate terminal in this folder, run `python3 feed.py` with the verified APK installed and USB debugging connected. In the standalone Library, use **+** and paste `http://127.0.0.1:18765/feed`. Subscribe and use the **scroll** checks. Search for `497` or `long title`. The feed has 500 distinct Episodes, each with a 96-second quiet repeating test recording. Keep automatic downloads off to avoid storing hundreds of audio copies.

This temporary feed runs only on computer loopback and uses an ADB reverse mapping on port 18765. It serves generated data only. Keep the cable connected. Stop with Ctrl+C to remove the mapping. If interrupted, check `adb reverse --list` and remove only this test mapping with `adb reverse --remove tcp:18765` on the selected device. When the script is off, streaming and refreshing this feed will fail. Use public feeds for the offline tests.
