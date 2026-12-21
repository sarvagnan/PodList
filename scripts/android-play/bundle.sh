#!/usr/bin/env bash
# Build an upload-signed Android App Bundle. Never publishes or touches the dogfood install.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
export JAVA_HOME="${JAVA_HOME:-/Applications/Android Studio.app/Contents/jbr/Contents/Home}"
export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"
bin="$JAVA_HOME/bin"
keys="$HOME/.config/podlist-play"
store="$keys/upload.p12"
password="$keys/upload.pass"
alias_name=podlist-upload
if [[ "${1:-}" == --init-key ]]; then
    # Explicit one-time creation only. Never silently replace a missing/incomplete key.
    (
        umask 077
        mkdir -p "$HOME/.config"
        mkdir "$keys"
        openssl rand -hex 32 > "$password"
        "$bin/keytool" -genkeypair -storetype PKCS12 -keystore "$store" \
            -storepass:file "$password" -alias "$alias_name" -keyalg RSA -keysize 3072 \
            -validity 10000 -dname "CN=PodList Upload" -noprompt
    )
    echo "Back up $keys securely before uploading."
    exit 0
fi
if [[ ! -f "$store" || ! -f "$password" ]]; then
    echo "Missing Play upload key. Restore $keys from backup or use --init-key for a NEW listing." >&2
    exit 1
fi
# Seconds since 2025-01-01 UTC. Override for reproducible build numbers.
code="${1:-$(($(date +%s) - 1735689600))}"
[[ "$code" =~ ^[1-9][0-9]{0,9}$ ]] && ((code <= 2100000000)) || { echo 'Invalid version code' >&2; exit 2; }
out="$root/dist/android/play"
mkdir -p "$out"
bundle="$out/PodList-$code.aab"
[[ ! -e "$bundle" ]] || { echo "Choose a newer version code than $code" >&2; exit 1; }
sh scripts/core/build-android.sh --android-abis
(cd apps/android && ./gradlew --max-workers=3 --console=plain -PpodlistVersionCode="$code" :app:bundleRelease)
unsigned="apps/android/app/build/outputs/bundle/release/app-release.aab"
manifest="apps/android/app/build/intermediates/merged_manifest/release/processReleaseMainManifest/AndroidManifest.xml"
grep -Fq 'package="com.podlist.app"' "$manifest" || { echo 'Wrong Play package' >&2; exit 1; }
grep -Fq "android:versionCode=\"$code\"" "$manifest" || { echo 'Unexpected version code' >&2; exit 1; }
temp="$(mktemp -d "$out/.sign.XXXXXX")"
trap 'rm -f "$temp/upload.aab" "$temp/entries"; rmdir "$temp"' EXIT
unzip -Z1 "$unsigned" > "$temp/entries"
for abi in arm64-v8a armeabi-v7a x86 x86_64; do
    for lib in podlist_core_ffi podlist_audio jnidispatch; do
        grep -Fxq "base/lib/$abi/lib$lib.so" "$temp/entries" || { echo "Missing $abi $lib" >&2; exit 1; }
    done
done
"$bin/jarsigner" -keystore "$store" -storepass:file "$password" -signedjar "$temp/upload.aab" "$unsigned" "$alias_name"
"$bin/jarsigner" -verify -strict -keystore "$store" -storepass:file "$password" "$temp/upload.aab" "$alias_name"
"$bin/keytool" -exportcert -rfc -keystore "$store" -storepass:file "$password" -alias "$alias_name" > "$out/upload-cert.pem"
mv -f "$temp/upload.aab" "$bundle"
shasum -a 256 "$bundle"
