#!/bin/sh
# Archives the iPhone and iPad app. By itself it signs nothing and sends nothing.
#   testflight.sh            unsigned archive, to check that it builds and is complete
#   testflight.sh --upload   signs with PODLIST_TEAM and uploads for TestFlight's internal testers.
#                            Registers the app's identifiers with Apple if they are new. The app
#                            record has to exist in App Store Connect first.
set -eu
cd "$(dirname "$0")/.."
upload=false
[ "${1:-}" = "--upload" ] && upload=true
if $upload; then
  : "${PODLIST_TEAM:?Set PODLIST_TEAM to the Apple developer team ID}"
  [ -z "$(git status --porcelain)" ] || { echo "Commit first: an upload has to match a commit." >&2; exit 1; }
fi
# Rises with every commit, and is the same for the app and its extensions.
build=$(git log -1 --format=%ct)
out=.build/testflight
rm -rf "$out"
mkdir -p "$out"
sh ../../scripts/core/build-ios.sh
archive() {
  xcodebuild archive -quiet -project Apps/PodListApps.xcodeproj -scheme PodListPhone \
    -configuration Release -destination 'generic/platform=iOS' -derivedDataPath .build/xcode-device \
    -archivePath "$out/PodList.xcarchive" CURRENT_PROJECT_VERSION="$build" "$@"
}
if ! $upload; then
  archive CODE_SIGNING_ALLOWED=NO
else
  archive -allowProvisioningUpdates DEVELOPMENT_TEAM="$PODLIST_TEAM"
fi
app="$out/PodList.xcarchive/Products/Applications/PodList.app"
[ -f "$app/PrivacyInfo.xcprivacy" ] || { echo "The privacy manifest is missing." >&2; exit 1; }
for plist in "$app/Info.plist" "$app"/PlugIns/*.appex/Info.plist; do
  [ "$(plutil -extract CFBundleVersion raw "$plist")" = "$build" ] || { echo "Wrong build number in $plist" >&2; exit 1; }
done
echo "Archived build $build: $PWD/$out/PodList.xcarchive"
$upload || exit 0
cat > "$out/export.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>method</key><string>app-store-connect</string>
<key>destination</key><string>upload</string>
<key>teamID</key><string>$PODLIST_TEAM</string>
<key>testFlightInternalTestingOnly</key><true/>
<key>manageAppVersionAndBuildNumber</key><false/>
</dict></plist>
PLIST
xcodebuild -exportArchive -archivePath "$out/PodList.xcarchive" -exportOptionsPlist "$out/export.plist" \
  -exportPath "$out" -allowProvisioningUpdates
echo "Uploaded build $build. Apple usually needs a few minutes to process it."
