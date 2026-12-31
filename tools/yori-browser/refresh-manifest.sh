#!/usr/bin/env bash
# Refresh tools/yori-browser/browser-manifest.toml with exact archive sizes,
# SHA-256 digests, incremented sequence, and a 90-day expires_at timestamp.
#
# Usage: tools/yori-browser/refresh-manifest.sh <sequence>
set -euo pipefail

if [ "$#" -ne 1 ]; then
    echo "usage: $0 <sequence>" >&2
    exit 2
fi

seq="$1"
script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
out="$script_dir/browser-manifest.toml"
cef_ver="156.0.35+gee5e2fa+chromium-156.0.8078.149"
cef_url_ver="156.0.35%2Bgee5e2fa%2Bchromium-156.0.8078.149"
mac_url="https://cef-builds.spotifycdn.com/cef_binary_${cef_url_ver}_macosarm64_minimal.tar.xz"
win_url="https://cef-builds.spotifycdn.com/cef_binary_${cef_url_ver}_windows64_minimal.tar.xz"

work="$(mktemp -d "${RUNNER_TEMP:-/tmp}/yori-browser-manifest-XXXXXX")"
trap 'rm -rf "$work"' EXIT

curl --fail --silent --show-error --location --output "$work/mac.tar.xz" "$mac_url"
curl --fail --silent --show-error --location --output "$work/win.tar.xz" "$win_url"

mac_size="$(wc -c < "$work/mac.tar.xz" | tr -d ' ')"
win_size="$(wc -c < "$work/win.tar.xz" | tr -d ' ')"
mac_sha="$(shasum -a 256 "$work/mac.tar.xz" | awk '{print $1}')"
win_sha="$(shasum -a 256 "$work/win.tar.xz" | awk '{print $1}')"
expires_at="$(( $(date +%s) + 90 * 24 * 3600 ))"

cat > "$out" <<EOF
# Release-signed browser runtime manifest (T10h.8, Q5).
# Signed as browser-manifest.toml.minisig by the release workflow.
version = "$cef_ver"
sequence = $seq
expires_at = $expires_at

[macos_aarch64]
url = "$mac_url"
size = $mac_size
sha256 = "$mac_sha"

[windows_x86_64]
url = "$win_url"
size = $win_size
sha256 = "$win_sha"
EOF

echo "Wrote $out (sequence=$seq, expires_at=$expires_at)"
