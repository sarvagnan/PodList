#!/bin/bash
# Keep Xcode's automatic screen recordings for successful phone tests too.
set -euo pipefail
if [[ $# -lt 1 || ! "$1" =~ ^[a-fA-F0-9-]+$ ]]; then
    echo "Usage: $0 <iPhone simulator UDID> [testMethod ...]" >&2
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
derived="${PODLIST_TOUR_DERIVED_DATA:-$apple/.build/iphone-tour}"
evidence="$apple/.build/iphone-evidence"
destination="platform=iOS Simulator,id=$1"
shift
test_options=(-parallel-testing-enabled NO)
for method in "$@"; do
    test_options+=("-only-testing:PodListPhoneTourTests/PhoneTourTests/$method")
done
mkdir -p "$evidence"
out="$(mktemp -d "$evidence/run-XXXXXXXX")"
echo "iPhone tour evidence: $out"
xcodebuild -project "$apple/Apps/PodListApps.xcodeproj" -scheme PodListPhoneTour \
    -destination "$destination" -derivedDataPath "$derived" -jobs 4 \
    -parallel-testing-enabled NO build-for-testing 2>&1 | tee "$out/build.log"

# Keep the copy next to the original so __TESTROOT__ resolves to the same products.
products="$derived/Build/Products"
shopt -s nullglob
runs=("$products"/PodListPhoneTour_iphonesimulator*.xctestrun)
if [[ ${#runs[@]} -ne 1 ]]; then
    echo "Expected one phone test configuration. Set PODLIST_TOUR_DERIVED_DATA to a fresh directory." >&2
    exit 1
fi
run="$products/Recorded-$(basename "$out").xctestrun"
cp -f "${runs[0]}" "$run"
plutil -replace PodListPhoneTourTests.SystemAttachmentLifetime -string keepAlways "$run"
result=0
xcodebuild test-without-building -xctestrun "$run" -destination "$destination" \
    "${test_options[@]}" \
    -resultBundlePath "$out/PhoneTour.xcresult" 2>&1 | tee "$out/test.log" || result=$?
# A failed audit still has a usable result bundle. Preserve the test failure
# even if Xcode could not finish the bundle after an interruption.
if summary=$(xcrun xcresulttool get test-results summary --path "$out/PhoneTour.xcresult"); then
    printf '%s\n' "$summary" > "$out/summary.json"
elif [[ $result -eq 0 ]]; then
    exit 1
fi
exit "$result"
