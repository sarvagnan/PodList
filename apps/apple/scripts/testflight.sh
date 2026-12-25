#!/bin/sh
# Archives the iPhone and iPad app. By itself it signs nothing and sends nothing.
#   testflight.sh            unsigned archive, to check that it builds and is complete
#   testflight.sh --sign     also signs for distribution with PODLIST_TEAM and leaves the .ipa here.
#                            Registers the app's identifiers with Apple if they are new.
#   testflight.sh --upload   signs, and uploads for TestFlight's internal testers. The app record has
#                            to exist in App Store Connect first.
set -eu
cd "$(dirname "$0")/.."
case "${1:-}" in
  "") sign=false; destination= ;;
  --sign) sign=true; destination=export ;;
  --upload) sign=true; destination=upload ;;
  *) echo "Unknown option $1" >&2; exit 1 ;;
esac
if $sign; then
  : "${PODLIST_TEAM:?Set PODLIST_TEAM to the Apple developer team ID}"
  [ -z "$(git status --porcelain)" ] || { echo "Commit first: a signed build has to match a commit." >&2; exit 1; }
fi
# Rises with every commit, and is the same for the app and its extensions.
build=$(git log -1 --format=%ct)
out=.build/testflight
rm -rf "$out"
mkdir -p "$out"
sh ../../scripts/core/build-ios.sh
# Archiving with a development certificate would need a registered iPhone or iPad. The export signs
# for distribution, which doesn't.
xcodebuild archive -quiet -project Apps/PodListApps.xcodeproj -scheme PodListPhone \
  -configuration Release -destination 'generic/platform=iOS' -derivedDataPath .build/xcode-device \
  -archivePath "$out/PodList.xcarchive" CURRENT_PROJECT_VERSION="$build" CODE_SIGNING_ALLOWED=NO
app="$out/PodList.xcarchive/Products/Applications/PodList.app"
[ -f "$app/PrivacyInfo.xcprivacy" ] || { echo "The privacy manifest is missing." >&2; exit 1; }
for plist in "$app/Info.plist" "$app"/PlugIns/*.appex/Info.plist; do
  [ "$(plutil -extract CFBundleVersion raw "$plist")" = "$build" ] || { echo "Wrong build number in $plist" >&2; exit 1; }
done
echo "Archived build $build: $PWD/$out/PodList.xcarchive"
$sign || exit 0
# The export takes the entitlements from the archive's signature, so give it one that has them.
sed "s/\$(PODLIST_PHONE_ID)/app.podlist.ios/" Apps/Shared/Extension.entitlements > "$out/entitlements.plist"
for bundle in "$app"/PlugIns/*.appex "$app"; do
  codesign --force --sign - --entitlements "$out/entitlements.plist" --generate-entitlement-der "$bundle"
done
cat > "$out/export.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>method</key><string>app-store-connect</string>
<key>destination</key><string>$destination</string>
<key>teamID</key><string>$PODLIST_TEAM</string>
<key>testFlightInternalTestingOnly</key><true/>
<key>manageAppVersionAndBuildNumber</key><false/>
</dict></plist>
PLIST
# Apple's own tools only: Xcode's copy step fails with an rsync from Homebrew.
PATH=/usr/bin:/bin:/usr/sbin:/sbin xcodebuild -exportArchive -archivePath "$out/PodList.xcarchive" -exportOptionsPlist "$out/export.plist" \
  -exportPath "$out" -allowProvisioningUpdates
if [ "$destination" = upload ]; then
  echo "Uploaded build $build. Apple usually needs a few minutes to process it."
else
  echo "Signed build $build, not uploaded: $PWD/$out/PodList.ipa"
fi
