# Hybrid Android capture

This is the capture runner for the [round 21 pilot](../../docs/ui-grade/android-round-21/README.md).
The scripts use the local, fictional round 20 replay bundle. APKs, sample media, raw
screenshots and VM metadata stay under the ignored `podlist-grading/` directory.

## Capture on Boat

Use a fresh disposable small Linux x86_64 VM without secrets, snapshots or personal data.
The host needs Python 3.11+, the Android CLI at `./android` (tested with 1.1.17205650),
and the experimental APKsim pack. Copy `start.py`, `capture.py` and just `app.apk`,
`fixture.py` and `seed/` from `podlist-grading/android-20/input/` to one directory.
The Android CLI downloads the pack on first use. The debug APK allows HTTP to
`10.0.2.2`. APKsim shares the VM network, so add that address to loopback **on the
disposable VM only**.

```sh
set -e
sudo -n ip address add 10.0.2.2/32 dev lo
export ANDROID_CLI_APKSIM=1
./android --no-metrics apksim -- --version
python3 start.py
./android --no-metrics apksim -- instances
```

After all three instances reach the welcome screen, run the following in that directory.
The recorder checks for expected visible labels before saving each PNG and Compose JSON
pair. It uses the in-app Dark setting and pauses the demo audio before player stills.
A failed step stops that profile. Start over on a fresh VM if a tour fails.

```sh
set -e
python3 -u capture.py > capture.log 2>&1
(cd sim && find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum > SHA256SUMS)
tar czf captures.tgz sim capture.log
```

Collect `captures.tgz` in a **new** local run directory, extract it there and stop the
VM. Preserve the original controls. Use the Android emulator for all platform cases
in the pilot protocol. With a changed APK, capture fresh emulator controls and platform
flows using the same build, seed, dimensions, locale and text scale as the visual run.
The baseline directory must have the same structure as the pilot's API 36 controls,
including `input/`, per-profile `run-info.txt`, PNG/XML pairs and `SHA256SUMS`.

## Compare locally

From the repository root with Python 3.11+ and Pillow, run the following for the
original pilot. For a replay of the same APK against those controls, replace the
second path with the new run directory.

```sh
python3 -m unittest discover -s scripts/android-ui
python3 scripts/android-ui/verify.py podlist-grading/android-20 podlist-grading/android-21
```

For a revised build, keep the new `input/`, `phone/`, `tablet/`, `fold/` and
`sim/` in one new directory. Pass it as **both** arguments. Check the APK and
seed hashes on each VM before installation. The verifier checks the local files
against the APKsim manifest and relies on the emulator runner for the install.

```sh
run=podlist-grading/android-22
python3 scripts/android-ui/verify.py "$run" "$run"
```

The full emulator tour captures additional views for adjudication. Counting
those frames as optional in the index does not reduce capture time. To measure
time saved, time a reduced tour and a full tour of the same build, including
startup, retries, transfers and any recaptures triggered by a mismatch.

Use the outputs only after a successful exit. The verifier checks input and capture
hashes, dimensions, density, three light/dark samples per profile and the control
bounds in `REFERENCES`. It also requires emulator frames for the mini player,
large type, selection, editing, process recovery, rotation or folding and, on
wide layouts, secondary clicks and hover. These checks establish that the evidence
is present. Grade the actual behaviour from the frames and logs. The JSON and XML trees expose different structures. Only
unambiguous labels are compared. `comparison.tsv` records both rectangles and the
largest absolute edge difference in dp. A missing or duplicated anchor or an edge
difference greater than 2 dp assigns the entire target/appearance/flow to the emulator.
This is a pilot threshold adapted from the UI_Guidelines stability rule. It does
not establish visual, accessibility or behavioural equivalence.

Use `inventory.tsv` to select the PNG and matching tree for each step. Grade app
appearance from `visual`, Android behaviour from `platform`, and divergent flows
from `fallback`. Check `reference` pairs visually. Keep `control` and `diagnostic`
as supporting evidence. If any other discrepancy changes a verdict, use the complete
emulator flow and record the reason. Never measure movement across runtimes or score
a reference twice.

## Checking rotation recordings

Use the Boat emulator archive with a portrait → landscape → portrait run for
each of Now Playing, Library, New Playlist, New View and a renamed draft.
Keep the open Fold and cover separate. The verifier assumes the Round 35
profiles, English labels, default text size and seeded Library.

```sh
python3 scripts/android-ui/verify_rotation.py path/to/rotation.zip --sheets /tmp/podlist-rotation
```

Python and Pillow check the archive hashes, screen dimensions, turn events,
process continuity, playing Entry and elapsed time, Library count, keyboard,
draft text and focus. Compare the Name label height and the position of the
first condition on return with a 2dp tolerance for movement. On the phone
and Fold cover the Create action should sit beside Name in landscape.

When the archive also contains a `keyboard/` sequence, the verifier checks
all four displays. Continue from the renamed View in portrait. Press Back,
scroll to Show, return to the top, tap Name, and press Back again. The
keyboard should be visible only at the tap checkpoint. The same draft and
unclipped label should still be present when the list returns to the top.
If the bottom of the form leaves Name partly visible after a drag, verify
that the clipped field has lost focus and no cursor handle remains.

Use `--draft-only` for the focused New View archive with four rotation
clips and four keyboard clips. Type Travel on first entry without clearing
the generated name. After tapping Name again, send End and three Left
keypresses in one command, insert Q and save `4b-typed`. Delete the Q and
dismiss the keyboard. The verifier requires `TraQvel` in the focused field
and `Travel` after deletion. If the insertion point differs, repeat with
individual key events to check for stale selection between frames.

With FFmpeg and ffprobe installed, `--sheets` also decodes every recorded
frame in presentation order. Inspect the timestamped sheets for transient
zero counts, loading flashes, clipped fields and keyboard jumps. Omit that
option to check only the saved states and file integrity. An emulator
recording cannot establish physical frame timing or uninterrupted audio.
