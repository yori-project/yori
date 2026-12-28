#!/usr/bin/env bash
# Build the Linux out-of-process yori-browser helper against pinned CEF 156
# minimal and stage the self-contained /opt/yori-browser payload.
#
# Usage: tools/yori-browser/build-linux.sh <x86_64|aarch64> <out-dir>
set -euo pipefail

if [ "$#" -ne 2 ]; then
    echo "usage: $0 <x86_64|aarch64> <out-dir>" >&2
    exit 2
fi

arch="$1"
out_dir="$2"
script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"

CEF_VER="156.0.35%2Bgee5e2fa%2Bchromium-156.0.8078.149"
case "$arch" in
    x86_64|amd64)
        cef_arch="linux64"
        cef_sha256="97cfc0203daef493db706a177155d45ff086f6f34c6cf7dda9869c11f8cae663"
        ;;
    aarch64|arm64)
        cef_arch="linuxarm64"
        cef_sha256="0b846011517d8e712add0ecb2b5642c8bc23e10c0885c45eca78819a58e2a575"
        ;;
    *)
        echo "unsupported Linux arch: $arch" >&2
        exit 1
        ;;
esac

cache_root="${HOME}/.cache/yori/cef-156.0.35-${cef_arch}"
if [ ! -f "$cache_root/Release/libcef.so" ]; then
    work="$(mktemp -d "${RUNNER_TEMP:-/tmp}/yori-cef-linux-XXXXXX")"
    trap 'rm -rf "$work"' EXIT
    tarball="$work/cef.tar.xz"
    url="https://cef-builds.spotifycdn.com/cef_binary_${CEF_VER}_${cef_arch}_minimal.tar.xz"
    curl --fail --silent --show-error --location --output "$tarball" "$url"
    echo "${cef_sha256}  ${tarball}" | sha256sum -c -
    mkdir -p "$cache_root"
    tar -xJf "$tarball" -C "$cache_root" --strip-components=1
fi

mkdir -p "$out_dir"
cxx="${CXX:-g++}"
"$cxx" -std=c++17 -O2 -x c++ \
    -I"$script_dir" \
    -I"$cache_root" \
    "$script_dir/main.mm" \
    -L"$cache_root/Release" \
    -lcef -lpthread -lrt -ldl \
    -Wl,-rpath,'$ORIGIN' \
    -o "$out_dir/yori-browser"
chmod 0755 "$out_dir/yori-browser"

# Stage runtime binaries and resources from CEF Release/ and Resources/.
for item in \
    libcef.so \
    libEGL.so \
    libGLESv2.so \
    libvk_swiftshader.so \
    libvulkan.so.1 \
    vk_swiftshader_icd.json \
    v8_context_snapshot.bin \
    snapshot_blob.bin; do
    if [ -e "$cache_root/Release/$item" ]; then
        cp -a "$cache_root/Release/$item" "$out_dir/"
    fi
done

# Strip debug symbols from staged libraries so Linux packages stay compact (I4).
if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "$out_dir/yori-browser" "$out_dir"/*.so "$out_dir"/*.so.* 2>/dev/null || true
fi

for item in \
    icudtl.dat \
    chrome_100_percent.pak \
    chrome_200_percent.pak \
    resources.pak \
    locales; do
    if [ -e "$cache_root/Resources/$item" ]; then
        cp -a "$cache_root/Resources/$item" "$out_dir/"
    fi
done

if [ -f "$cache_root/LICENSE.txt" ]; then
    cp "$cache_root/LICENSE.txt" "$out_dir/LICENSE-CEF.txt"
fi
# Record a 90-day expiry window for the packaged browser runtime (T10h.8, Q5).
echo $(( $(date +%s) + 90 * 24 * 3600 )) > "$out_dir/expires_at"
find "$out_dir" -type d -exec chmod 0755 {} +
find "$out_dir" -type f ! -name 'yori-browser' -exec chmod 0644 {} +
chmod 0755 "$out_dir/yori-browser"
