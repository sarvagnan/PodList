#!/bin/sh
# Package the native Linux binaries staged by build.sh. No root or install needed.
set -eu
cd "$(dirname "$0")/.."
src="$PWD/target/PodList-GPUI-linux/bin"
version=${PODLIST_PACKAGE_VERSION:-$(awk -F'"' '/^version = / {print $2; exit}' Cargo.toml)}
dpkg --validate-version "$version"
arch=$(dpkg --print-architecture)
out="$PWD/target/podlist-gpui_${version}_${arch}.deb"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root=$work/pkg
install -Dm755 "$src/podlist" "$root/usr/bin/podlist-gpui"
install -Dm755 "$src/podlist-cli" "$root/usr/bin/podlist"
install -Dm755 "$src/podlist-mcp" "$root/usr/bin/podlist-mcp"
install -Dm644 ../apple/Resources/PodListIcon.svg "$root/usr/share/icons/hicolor/scalable/apps/app.podlist.gpui.svg"
install -Dm644 assets/icons/LICENSE-lucide "$root/usr/share/doc/podlist-gpui/LICENSE-lucide"
install -Dm644 ../../LICENSE "$root/usr/share/doc/podlist-gpui/copyright"
install -Dm644 target/PodList-GPUI-linux/podlist.desktop "$root/usr/share/applications/app.podlist.gpui.desktop"
sed -i 's/^Exec=podlist /Exec=podlist-gpui /' "$root/usr/share/applications/app.podlist.gpui.desktop"
desktop-file-validate "$root/usr/share/applications/app.podlist.gpui.desktop"
install -Dm644 target/PodList-GPUI-linux/app.podlist.gpui.metainfo.xml "$root/usr/share/metainfo/app.podlist.gpui.metainfo.xml"
# GNOME Software and Discover read this listing. Validate where appstream is
# installed. PodList has no public homepage yet.
if command -v appstreamcli >/dev/null; then
    appstreamcli validate --no-net --explain --override=url-homepage-missing=info \
        "$root/usr/share/metainfo/app.podlist.gpui.metainfo.xml"
fi
cd "$work"
mkdir debian "$root/DEBIAN"
echo "Source: podlist-gpui" > debian/control
# Derive library versions from this build instead of guessing a distro baseline.
deps=$(dpkg-shlibdeps -O "$root"/usr/bin/*)
depends=${deps#shlibs:Depends=}
test -n "$depends"
cat > "$root/DEBIAN/control" <<CONTROL
Package: podlist-gpui
Version: $version
Architecture: $arch
Maintainer: PodList Contributors <podlist@localhost>
Section: sound
Priority: optional
Depends: $depends, ca-certificates
Recommends: default-dbus-session-bus | dbus-session-bus, gnome-keyring | ksecretd
Description: PodList desktop podcast player and command-line control
 Browse, manage and play a local or connected podcast library.
CONTROL
dpkg-deb --root-owner-group --build "$root" "$out"
