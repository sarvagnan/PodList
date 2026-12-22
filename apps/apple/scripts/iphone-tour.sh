#!/bin/bash
# Keep Xcode's automatic screen recordings for successful phone tests too.
set -euo pipefail
# PODLIST_TOUR=pad runs the iPad tour (PodListPadTour) on an iPad simulator instead.
tour="${PODLIST_TOUR:-phone}"
case "$tour" in
    phone) scheme=PodListPhoneTour; tests=PodListPhoneTourTests/PhoneTourTests ;;
    pad) scheme=PodListPadTour; tests=PodListPadTourTests/PadTourTests ;;
    *) echo "PODLIST_TOUR must be phone or pad" >&2; exit 2 ;;
esac
if [[ $# -lt 1 || ! "$1" =~ ^[a-fA-F0-9-]+$ ]]; then
    echo "Usage: [PODLIST_TOUR=pad] $0 <simulator UDID> [testMethod ...]" >&2
    exit 2
fi

# Xcode's parallel-testing flag covers one invocation only. Hold the same
# lock across checkouts, destinations and DerivedData directories.
exec 9>>"${TMPDIR:-/tmp}/podlist-iphone-tour-$UID.lock"
if ! lockf -t 0 9; then
    echo "Cannot lock the iPhone tour. Run only one simulator at a time." >&2
    exit 75
fi

apple="$(cd "$(dirname "$0")/.." && pwd)"
device="$( [[ $tour == pad ]] && echo ipad || echo iphone )"
derived="${PODLIST_TOUR_DERIVED_DATA:-$apple/.build/$device-tour}"
evidence="$apple/.build/$device-evidence"
destination="platform=iOS Simulator,id=$1"
shift
test_options=(-parallel-testing-enabled NO)
for method in "$@"; do
    test_options+=("-only-testing:$tests/$method")
done
mkdir -p "$evidence"
out="$(mktemp -d "$evidence/run-XXXXXXXX")"
echo "$scheme evidence: $out"
# The app links the Rust core's simulator library; cargo makes this a no-op when nothing changed.
"$apple/../../scripts/core/build-ios.sh" iphonesimulator 2>&1 | tee "$out/core.log"
# Bounded so a tour build doesn't swamp a shared Mac; PODLIST_TOUR_JOBS raises it.
jobs="${PODLIST_TOUR_JOBS:-2}"
xcodebuild -project "$apple/Apps/PodListApps.xcodeproj" -scheme "$scheme" \
    -destination "$destination" -derivedDataPath "$derived" -jobs "$jobs" \
    -parallel-testing-enabled NO build-for-testing 2>&1 | tee "$out/build.log"

# Keep the copy next to the original so __TESTROOT__ resolves to the same products.
products="$derived/Build/Products"
shopt -s nullglob
runs=("$products"/"$scheme"_iphonesimulator*.xctestrun)
if [[ ${#runs[@]} -ne 1 ]]; then
    echo "Expected one $scheme test configuration. Set PODLIST_TOUR_DERIVED_DATA to a fresh directory." >&2
    exit 1
fi
run="$products/Recorded-$(basename "$out").xctestrun"
cp -f "${runs[0]}" "$run"
plutil -replace "${tests%%/*}.SystemAttachmentLifetime" -string keepAlways "$run"
result=0
xcodebuild test-without-building -xctestrun "$run" -destination "$destination" \
    "${test_options[@]}" \
    -resultBundlePath "$out/Tour.xcresult" 2>&1 | tee "$out/test.log" || result=$?
# A failed audit still has a usable result bundle. Preserve the test failure
# even if Xcode could not finish the bundle after an interruption.
if summary=$(xcrun xcresulttool get test-results summary --path "$out/Tour.xcresult"); then
    printf '%s\n' "$summary" > "$out/summary.json"
elif [[ $result -eq 0 ]]; then
    exit 1
fi
exit "$result"
