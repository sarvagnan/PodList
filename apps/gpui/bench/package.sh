#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
root="$PWD/target/full"
swift="$root/apple/.build/release"
PODLIST_SWIFT_CONFIG=benchmark cargo build --release --locked --features verify --bin podlist -j 3
for name in gpui native; do
    app="$root/$name.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    if [ "$name" = gpui ]; then
        binary="target/release/podlist"
        id="app.podlist.uitour.gpui.full"
        mkdir -p "$app/Contents/Frameworks"
        cp -f "$swift/libPodListGPUI.dylib" "$app/Contents/Frameworks/"
        codesign --force --sign - "$app/Contents/Frameworks/libPodListGPUI.dylib"
    else
        binary="$swift/PodListMac"
        id="app.podlist.uitour.desktopnative"
    fi
    cp -f "$binary" "$app/Contents/MacOS/$name"
    for bundle in "$swift"/PodList_PodList*.bundle; do
        ditto "$bundle" "$app/Contents/Resources/$(basename "$bundle")"
    done
    cat > "$app/Contents/Info.plist" <<PLIST
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$id</string>
<key>CFBundleName</key><string>Desktop Trial $name</string>
<key>CFBundleExecutable</key><string>$name</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
<key>NSAppTransportSecurity</key><dict><key>NSAllowsLocalNetworking</key><true/></dict>
</dict></plist>
PLIST
    codesign --force --sign - "$app"
done
clang -O2 bench/footprint.c -o "$root/footprint"
