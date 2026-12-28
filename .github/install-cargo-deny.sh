#!/bin/sh
set -eu

version=0.22.3
package="cargo-deny-$version-x86_64-unknown-linux-musl"
curl -fsSL --retry 3 "https://github.com/EmbarkStudios/cargo-deny/releases/download/$version/$package.tar.gz" -o "$RUNNER_TEMP/deny.tgz"
echo "f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c  $RUNNER_TEMP/deny.tgz" | sha256sum -c -
tar -xzf "$RUNNER_TEMP/deny.tgz" -C ~/.cargo/bin --strip-components=1 "$package/cargo-deny"
