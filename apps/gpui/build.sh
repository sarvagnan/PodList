#!/bin/sh
set -eu
cd "$(dirname "$0")"

id=app.podlist.gpui
name="PodList GPUI"
features=native

if [ "${1:-}" = --test ]; then
    id=app.podlist.uitour.gpui.test
    name="PodList GPUI Test"
    features=verify
elif [ "${1:-}" = --try ]; then
    id=app.podlist.uitour.gpui.try
    name="PodList GPUI Try"
elif [ "$#" -ne 0 ]; then
    echo "Usage: $0 [--test|--try]" >&2
    exit 2
fi

os="$(uname -s)"
if [ "$os" = Darwin ] && [ -z "${TOOLCHAINS:-}" ]; then
    if ! xcrun -sdk macosx metal --version >/dev/null 2>&1; then
        metal_tc="$(xcodebuild -showComponent MetalToolchain 2>/dev/null | sed -n 's/^Toolchain Identifier: //p' | head -n 1 || true)"
        if [ -n "$metal_tc" ]; then
            export TOOLCHAINS="$metal_tc"
        fi
    fi
fi

cargo build --release --locked --bin podlist --bin podlist-mcp --features "$features" -j "${CARGO_BUILD_JOBS:-3}"
cargo build --release --locked --manifest-path ../cli/Cargo.toml --target-dir ../cli/target
cli=../cli/target/release/podlist-cli

if [ "$os" = Darwin ]; then
    bundle="target/$name.app"
    contents="$bundle/Contents"
    rm -rf "$bundle"
    mkdir -p "$contents/MacOS" "$contents/Resources"
    cp -f target/release/podlist "$contents/MacOS/"
    cp -f target/release/podlist-mcp "$contents/MacOS/"
    cp -f "$cli" "$contents/MacOS/"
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
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSAppTransportSecurity</key><dict><key>NSAllowsLocalNetworking</key><true/><key>NSAllowsArbitraryLoadsForMedia</key><true/></dict>
</dict></plist>
PLIST
    if [ "$id" = app.podlist.gpui ]; then
        plutil -insert CFBundleURLTypes -json '[{"CFBundleURLName":"PodList destinations","CFBundleURLSchemes":["podlist"],"CFBundleTypeRole":"Viewer","LSHandlerRank":"Alternate"}]' "$contents/Info.plist"
        plutil -insert CFBundleDocumentTypes -json '[{"CFBundleTypeName":"OPML","CFBundleTypeExtensions":["opml"],"CFBundleTypeRole":"Viewer","LSHandlerRank":"Alternate"}]' "$contents/Info.plist"
    fi
    codesign --force --sign - "$contents/MacOS/podlist-mcp"
    codesign --force --sign - "$contents/MacOS/podlist-cli"
    codesign --force --sign - "$contents/MacOS/podlist"
    codesign --force --sign - "$bundle"
    codesign --verify --deep --strict "$bundle"
    echo "$PWD/$bundle"
else
    out="target/PodList-GPUI-linux"
    rm -rf "$out"
    mkdir -p "$out/bin"
    cp -f target/release/podlist "$out/bin/"
    cp -f target/release/podlist-mcp "$out/bin/"
    cp -f "$cli" "$out/bin/"
    cp -f assets/icons/LICENSE-lucide ../../LICENSE "$out/"
    # One running PodList per profile receives later launches, links, OPML
    # files and these actions (src/client/activation.rs). StartupWMClass and
    # the installed file name match the app id the window sets.
    cat > "$out/podlist.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=$name
GenericName=Podcast Player
Comment=Browse, manage and play your podcast library
Icon=app.podlist.gpui
Exec=podlist %u
Categories=Audio;AudioVideo;Player;
Keywords=podcast;episode;playlist;OPML;RSS;
MimeType=x-scheme-handler/podlist;text/x-opml+xml;
StartupNotify=true
StartupWMClass=app.podlist.gpui
SingleMainWindow=true
Actions=play-pause;skip-back;skip-forward;active-playlist;

[Desktop Action play-pause]
Name=Play or Pause
Exec=podlist --action=play-pause

[Desktop Action skip-back]
Name=Skip Back 15 Seconds
Exec=podlist --action=skip-back

[Desktop Action skip-forward]
Name=Skip Forward 30 Seconds
Exec=podlist --action=skip-forward

[Desktop Action active-playlist]
Name=Go to Active Playlist
Exec=podlist --action=active-playlist
DESKTOP
    cp -f packaging/app.podlist.gpui.metainfo.xml "$out/"
    echo "$PWD/$out"
fi
