#!/bin/sh
# Use only with the non-clearing AndroidJUnitRunner test APK on a disposable emulator.
set -eu
case "$1" in emulator-*) ;; *) echo "Specify an emulator serial" >&2; exit 1;; esac
url=$(printf '%s' "$PODLIST_PROBE_URL" | sed 's/127.0.0.1/10.0.2.2/')
result=$(adb -s "$1" shell am instrument -w -r -e checkDownload "${PODLIST_CHECK_DOWNLOAD:-false}" -e probeUrl "$url" -e class app.podlist.StreamingBufferTest \
    app.podlist.test/androidx.test.runner.AndroidJUnitRunner)
printf '%s\n' "$result"
printf '%s\n' "$result" | grep -Fq 'OK (1 test)'
for clip in 1 2 3 4; do
    printf '%s\n' "$result" | grep -Fq "probe=clip=$clip "
done
