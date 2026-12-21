#!/bin/sh
# Package the disposable benchmark bundles. Never touches installed apps.
set -eu
cd "$(dirname "$0")/.."
root="$PWD/target/full"
swift="$root/apple/.build/release"
target="${CARGO_TARGET_DIR:-$PWD/target}"
# Same Metal toolchain selection as build.sh.
if [ -z "${TOOLCHAINS:-}" ] && ! xcrun -sdk macosx metal --version >/dev/null 2>&1; then
    metal_tc="$(xcodebuild -showComponent MetalToolchain 2>/dev/null | sed -n 's/^Toolchain Identifier: //p' | head -n 1 || true)"
    [ -z "$metal_tc" ] || export TOOLCHAINS="$metal_tc"
fi
cargo build --release --locked --features verify --bin podlist -j "${CARGO_BUILD_JOBS:-3}"
for name in gpui native; do
    app="$root/$name.app"
    rm -rf "$app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    if [ "$name" = gpui ]; then
        # The GPUI client runs the portable Rust session in process.
        binary="$target/release/podlist"
        id="app.podlist.uitour.gpui.full"
    else
        binary="$swift/PodListMac"
        id="app.podlist.uitour.desktopnative"
        for bundle in "$swift"/PodList_PodList*.bundle; do
            ditto "$bundle" "$app/Contents/Resources/$(basename "$bundle")"
        done
    fi
    cp -f "$binary" "$app/Contents/MacOS/$name"
    cat > "$app/Contents/Info.plist" <<PLIST
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$id</string>
<key>CFBundleName</key><string>Desktop Trial $name</string>
<key>CFBundleExecutable</key><string>$name</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
<key>NSAppSleepDisabled</key><${PODLIST_NO_APP_NAP:-true}/>
<key>NSHighResolutionCapable</key><true/>
<key>NSAppTransportSecurity</key><dict><key>NSAllowsLocalNetworking</key><true/><key>NSAllowsArbitraryLoadsForMedia</key><true/></dict>
</dict></plist>
PLIST
    codesign --force --sign - "$app"
done
clang -O2 bench/footprint.c -o "$root/footprint"
