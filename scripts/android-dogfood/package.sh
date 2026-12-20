#!/usr/bin/env bash
# Run from any directory. Only the listed files go into the handoff ZIP.
set -euo pipefail
src="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$src/../.." && pwd)"
cd "$root/apps/android"
if [[ -z "${JAVA_HOME:-}" && -d '/Applications/Android Studio.app/Contents/jbr/Contents/Home' ]]; then
    export JAVA_HOME='/Applications/Android Studio.app/Contents/jbr/Contents/Home'
fi
export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"
sh "$root/scripts/core/build-android.sh" --android-abis
tools="${BUILD_TOOLS:-$ANDROID_HOME/build-tools/36.1.0}"
./gradlew "$@" --console=plain :app:assembleDogfood
apk="app/build/outputs/apk/dogfood/app-dogfood.apk"
"$tools/apksigner" verify --print-certs "$apk"
"$tools/zipalign" -c -P 16 4 "$apk"
info=$("$tools/aapt2" dump badging "$apk")
grep -q "^package: name='app\.podlist\.dogfood'" <<< "$info"
grep -q "^application-label:'PodList Test'" <<< "$info"
if grep -Eq '^(application-debuggable|instrumentation:)' <<< "$info"; then
    echo "Unexpected debug or instrumentation APK" >&2
    exit 1
fi

out="$root/dist/android/PodList-Test"
mkdir -p "$out"
cp -f "$apk" "$out/PodList-Test.apk"
cp -f "$src"/{README.md,TESTS.md,test_drive.py,feed.py} "$out/"
cd "$out"
shasum -a 256 PodList-Test.apk README.md TESTS.md test_drive.py feed.py > SHA256SUMS
shasum -a 256 -c SHA256SUMS
cd ..
python3 - <<'PY'
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

base = Path("PodList-Test")
with ZipFile("PodList-Test.zip", "w", ZIP_DEFLATED, compresslevel=6) as archive:
    for name in ("PodList-Test.apk", "README.md", "TESTS.md", "test_drive.py", "feed.py", "SHA256SUMS"):
        archive.write(base / name)
PY
unzip -tq PodList-Test.zip
echo "$out/PodList-Test.apk"
echo "$PWD/PodList-Test.zip"
