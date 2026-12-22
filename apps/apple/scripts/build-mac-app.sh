#!/bin/bash
# Package the native Mac app. Never installs or registers it.
set -euo pipefail
scripts="$(cd "$(dirname "$0")" && pwd)"
cd "$scripts/.."
configuration="${PODLIST_BUILD_CONFIGURATION:-debug}"
case "$configuration" in
    debug|release) ;;
    *) echo "PODLIST_BUILD_CONFIGURATION must be debug or release" >&2; exit 2 ;;
esac
# Tour bundles get a temporary identifier and are re-signed inside the VM.
# Never silently revert installed releases to a build-specific ad hoc identity.
sign_args=(--sign -)
if [ "$configuration" = release ] && [ "${PODLIST_UI_TOUR_BUILD:-0}" != 1 ]; then
    identity="$(security find-identity -v -p codesigning |
        awk -v wanted="${PODLIST_DEVELOPER_ID_SHA1:-}" '
            /"Developer ID Application: / &&
            (wanted == "" || toupper($2) == toupper(wanted)) { print $2 }
        ')"
    if ! [[ "$identity" =~ ^[[:xdigit:]]{40}$ ]]; then
        echo "Expected one valid Developer ID Application identity. Select one with PODLIST_DEVELOPER_ID_SHA1 from security find-identity -v -p codesigning." >&2
        exit 2
    fi
    sign_args=(--sign "$identity" --timestamp --options runtime)
fi
../../scripts/audio/build-apple.sh
../../scripts/core/build-apple.sh
cargo +stable build --locked --release --manifest-path ../cli/Cargo.toml --target-dir ../cli/target
export CLANG_MODULE_CACHE_PATH="$PWD/.build/module-cache"
export SWIFTPM_MODULECACHE_OVERRIDE="$PWD/.build/module-cache"
build_args=(--scratch-path .build --disable-sandbox --configuration "$configuration")
# Tour builds compile the UI-tour hooks into Release too; shipped builds never set this.
if [ "${PODLIST_UI_TOUR_BUILD:-}" = 1 ]; then build_args+=(-Xswiftc -DPODLIST_UI_TOUR); fi
swift build "${build_args[@]}" --product PodListMac
swift build "${build_args[@]}" --product podlist-mcp
swift build "${build_args[@]}" --product PodListShare
bin_dir="$(swift build "${build_args[@]}" --show-bin-path)"
app="$PWD/.build/PodList.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" .build/app-intents
cp -f "$bin_dir/PodListMac" "$app/Contents/MacOS/PodListMac"
cp -f "$bin_dir/podlist-mcp" "$app/Contents/MacOS/podlist-mcp"
cp -f ../cli/target/release/podlist-cli "$app/Contents/MacOS/"
cp -f Resources/PodList.icns "$app/Contents/Resources/PodList.icns"
# SwiftPM resource bundles (Bundle.module looks in Contents/Resources). Without them the
# first edit traps when protocol validation loads its schema.
for bundle in "$bin_dir"/*.bundle; do
    rm -rf "$app/Contents/Resources/$(basename "$bundle")"
    cp -R "$bundle" "$app/Contents/Resources/"
done
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>app.podlist.mac</string>
<key>CFBundleName</key><string>PodList</string>
<key>CFBundleDisplayName</key><string>PodList</string>
<key>CFBundleExecutable</key><string>PodListMac</string>
<key>CFBundleIconFile</key><string>PodList.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>NSHumanReadableCopyright</key><string>© 2026 PodList</string>
<key>LSMinimumSystemVersion</key><string>26.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSAccentColorName</key><string>AccentColor</string>
<key>CFBundleDocumentTypes</key><array><dict>
<key>CFBundleTypeName</key><string>OPML Podcast Subscriptions</string>
<key>CFBundleTypeRole</key><string>Viewer</string>
<key>LSHandlerRank</key><string>Alternate</string>
<key>LSItemContentTypes</key><array><string>org.opml</string></array>
</dict></array>
<key>UTImportedTypeDeclarations</key><array><dict>
<key>UTTypeIdentifier</key><string>org.opml</string>
<key>UTTypeDescription</key><string>OPML Podcast Subscriptions</string>
<key>UTTypeConformsTo</key><array><string>public.xml</string></array>
<key>UTTypeTagSpecification</key><dict>
<key>public.filename-extension</key><array><string>opml</string></array>
<key>public.mime-type</key><string>text/x-opml</string>
</dict>
</dict></array>
<key>UTExportedTypeDeclarations</key><array><dict>
<key>UTTypeIdentifier</key><string>app.podlist.episode</string>
<key>UTTypeDescription</key><string>PodList Episode</string>
<key>UTTypeConformsTo</key><array><string>public.data</string></array>
</dict></array>
</dict></plist>
PLIST
# The default host bundle leaves out discoverable integrations. Remove the plugin
# too when rebuilding a previously opted-in bundle.
rm -rf "$app/Contents/PlugIns/PodListShare.appex"
if [ "${PODLIST_SYSTEM_INTEGRATION:-0}" = 1 ]; then
    /usr/libexec/PlistBuddy -c "Merge '$scripts/system-integration-keys.plist'" "$app/Contents/Info.plist"
    /bin/bash "$scripts/embed-mac-share-extension.sh" "$app" "$bin_dir/PodListShare" "${sign_args[@]}"
fi
# SwiftPM builds executables and module resources, not the main app's asset
# catalogue. Compile the global accent into the main bundle before signing.
# NSAccentColorName lets macOS use it for Multicolor and honor other system accents.
xcrun actool "$PWD/Resources/MacAssets.xcassets" \
    --compile "$app/Contents/Resources" \
    --platform macosx --minimum-deployment-target 26.0 \
    --target-device mac --accent-color AccentColor \
    --output-partial-info-plist "$PWD/.build/accent-info.plist"
[ -s "$app/Contents/Resources/Assets.car" ] || { echo "Missing compiled accent catalogue" >&2; exit 1; }
# Verify the packaged catalogue, not just the source JSON or an old Assets.car.
xcrun assetutil --info "$app/Contents/Resources/Assets.car" > "$PWD/.build/accent-assets.json"
python3 - "$PWD/.build/accent-assets.json" <<'PYACCENT'
import json, sys
with open(sys.argv[1]) as file:
    colors = [entry for entry in json.load(file) if entry.get('Name') == 'AccentColor']
expected = {
    'NSAppearanceNameSystem': (43, 80, 200, 255),
    'NSAppearanceNameDarkAqua': (54, 82, 208, 255),
    'NSAppearanceNameAccessibilitySystem': (25, 58, 155, 255),
    'NSAppearanceNameAccessibilityDarkAqua': (43, 67, 186, 255),
}
actual = {entry.get('Appearance', 'NSAppearanceNameSystem'):
          tuple(round(value * 255) for value in entry.get('Color components', []))
          for entry in colors if entry.get('Colorspace') == 'srgb'}
if len(colors) != 4 or actual != expected:
    raise SystemExit(f'Compiled AccentColor variants do not match the selection palette: {actual}')
print('Verified four compiled AccentColor variants in the app bundle')
PYACCENT
# SwiftPM emits compiler constant values on the Xcode build engine, but does not
# run the app metadata packaging phase. Collect only this executable's values.
python3 - "$configuration" <<'PY'
from pathlib import Path
import platform
import sys
root = Path.cwd()
files = sorted((root / 'Sources/PodListMac').glob('*.swift'))
configuration = sys.argv[1].capitalize()
const = sorted((root / '.build/out/Intermediates.noindex/PodList.build' / configuration)
               .glob(f'PodListMac*.build/Objects-normal/{platform.machine()}/*.swiftconstvalues'))
if not const:
    raise SystemExit('No App Intents compiler metadata found. Use the Xcode SwiftPM build engine (Swift 6.4+).')
(root / '.build/app-intents/sources').write_text(''.join(str(p) + '\n' for p in files))
(root / '.build/app-intents/constants').write_text(''.join(str(p) + '\n' for p in const))
PY
sdk="$(xcrun --sdk macosx --show-sdk-path)"
toolchain="$(dirname "$(dirname "$(xcrun --find swiftc)")")"
xcode_version="$(xcodebuild -version | awk '/Build version/ { print $3 }')"
triple="$(swift -print-target-info | python3 -c 'import json,sys; print(json.load(sys.stdin)["target"]["triple"])')"
rm -rf "$app/Contents/Resources/Metadata.appintents"
xcrun appintentsmetadataprocessor \
    --output "$app/Contents/Resources" \
    --toolchain-dir "$toolchain" --module-name PodListMac \
    --sdk-root "$sdk" --xcode-version "$xcode_version" \
    --platform-family macOS --deployment-target 26.0 --target-triple "$triple" \
    --source-file-list "$PWD/.build/app-intents/sources" \
    --swift-const-vals-list "$PWD/.build/app-intents/constants"
python3 - "$app/Contents/Resources/Metadata.appintents/extract.actionsdata" <<'PYMETA'
import json, sys
with open(sys.argv[1]) as file:
    metadata = json.load(file)
if not metadata.get('actions') or not metadata.get('entities') or not metadata.get('autoShortcuts'):
    raise SystemExit('App Intents extraction did not produce actions, entities and shortcuts.')
print(f"Extracted {len(metadata['actions'])} intents, {len(metadata['entities'])} entities, {len(metadata['autoShortcuts'])} shortcuts")
PYMETA
for bundle in "$bin_dir"/*.bundle; do
    [ -d "$app/Contents/Resources/$(basename "$bundle")" ] || { echo "Missing $(basename "$bundle") in the app" >&2; exit 1; }
done
codesign --force "${sign_args[@]}" --identifier app.podlist.mac.mcp "$app/Contents/MacOS/podlist-mcp"
codesign --force "${sign_args[@]}" --identifier app.podlist.mac.cli "$app/Contents/MacOS/podlist-cli"
codesign --force "${sign_args[@]}" "$app"
codesign --verify --deep --strict "$app"
printf 'Built %s\n' "$app"
