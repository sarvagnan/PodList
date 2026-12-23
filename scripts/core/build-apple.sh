#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."

export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-26.0}"
cargo +stable build --release --manifest-path packages/core-ffi/Cargo.toml

lib_dir="packages/core-ffi/target/release"
out_lib="apps/apple/.build/core"
c_dir="apps/apple/Sources/PodListCoreFFI"
swift_dir="apps/apple/Sources/PodListCore"
tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

mkdir -p "$out_lib" "$c_dir/include" "$swift_dir"

root="$PWD"
(cd packages/core-ffi && cargo +stable run --release --features bindgen-cli --bin uniffi-bindgen -- \
    generate --library "$root/$lib_dir/libpodlist_core_ffi.dylib" \
    --language swift --out-dir "$tmp_dir")

sh scripts/core/copy-binding.sh "$tmp_dir/podlist_core_ffiFFI.h" "$c_dir/include/podlist_core_ffiFFI.h"
cp -f "$tmp_dir/podlist_core_ffiFFI.modulemap" "$c_dir/include/module.modulemap"
# SPM requires at least one C source file in a C target directory.
if [ ! -f "$c_dir/shim.c" ]; then
    printf '/* Anchor translation unit for SwiftPM C target PodListCoreFFI. */\n' > "$c_dir/shim.c"
fi
if ! cmp -s "$lib_dir/libpodlist_core_ffi.a" "$out_lib/libpodlist_core_ffi.a"; then
    cp -f "$lib_dir/libpodlist_core_ffi.a" "$out_lib/libpodlist_core_ffi.a"
    # SwiftPM can't track changes to the archive behind -lpodlist_core_ffi.
    # Recompile the C target so existing apps and test binaries relink.
    touch "$c_dir/shim.c"
fi
sh scripts/core/copy-binding.sh "$tmp_dir/podlist_core_ffi.swift" "$swift_dir/PodListCoreFFI.generated.swift"
echo "Generated Apple UniFFI bindings and static library in $out_lib"
