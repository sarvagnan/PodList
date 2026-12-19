#!/bin/sh
set -eu
cd "$(dirname "$0")"
export PODLIST_BUILD_GPUI=1
export PODLIST_SWIFT_CONFIG=release
id=app.podlist.gpui
name="PodList GPUI"
features=native
dist="../apple/.build/release"
build_swift_bridge() {
    for product in PodListGPUI podlist-mcp; do
        swift build --package-path ../apple -c "$PODLIST_SWIFT_CONFIG" --product "$product" -j 3 "$@"
    done
}
if [ "${1:-}" = --test ]; then
    export PODLIST_SWIFT_CONFIG=debug
    id=app.podlist.uitour.gpui.test
    name="PodList GPUI Test"
    features=native,capture,verify
    dist="../apple/.build/debug"
elif [ "${1:-}" = --try ]; then
    id=app.podlist.uitour.gpui.try
    name="PodList GPUI Try"
    dist="$PWD/target/try-swift/release"
elif [ "$#" -ne 0 ]; then
    echo "Usage: $0 [--test|--try]" >&2
    exit 2
fi
sh ../../scripts/audio/build-apple.sh
if [ "${1:-}" = --try ]; then
    build_swift_bridge --scratch-path "$PWD/target/try-swift" -Xswiftc -DPODLIST_UI_TOUR
    export PODLIST_SWIFT_CONFIG=try
else
    build_swift_bridge
fi
cargo build --release --locked --bin podlist --features "$features" -j 3
bundle="target/$name.app"
contents="$bundle/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources" "$contents/Frameworks"
cp -f target/release/podlist "$contents/MacOS/"
cp -f "$dist/podlist-mcp" "$contents/MacOS/"
cp -f "$dist/libPodListGPUI.dylib" "$contents/Frameworks/"
for resource in "$dist"/PodList_PodList*.bundle; do
    ditto "$resource" "$contents/Resources/$(basename "$resource")"
done
cp -f ../apple/Resources/PodList.icns "$contents/Resources/"
cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$id</string>
<key>CFBundleName</key><string>$name</string>
<key>CFBundleExecutable</key><string>podlist</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>PodList.icns</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>LSMinimumSystemVersion</key><string>26.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSAppTransportSecurity</key><dict><key>NSAllowsLocalNetworking</key><true/><key>NSAllowsArbitraryLoadsForMedia</key><true/></dict>
</dict></plist>
PLIST
if [ "$id" = app.podlist.gpui ]; then
    plutil -insert CFBundleURLTypes -json '[{"CFBundleURLName":"PodList destinations","CFBundleURLSchemes":["podlist"],"CFBundleTypeRole":"Viewer","LSHandlerRank":"Alternate"}]' "$contents/Info.plist"
    plutil -insert CFBundleDocumentTypes -json '[{"CFBundleTypeName":"OPML","CFBundleTypeExtensions":["opml"],"CFBundleTypeRole":"Viewer","LSHandlerRank":"Alternate"}]' "$contents/Info.plist"
fi
codesign --force --sign - "$contents/MacOS/podlist-mcp"
codesign --force --sign - "$contents/Frameworks/libPodListGPUI.dylib"
codesign --force --sign - "$bundle"
codesign --verify --deep --strict "$bundle"
echo "$PWD/$bundle"
