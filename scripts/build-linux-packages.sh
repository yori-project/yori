#!/usr/bin/env bash
# Assemble self-contained Linux .deb and .rpm packages (bundling yori-app,
# yori, desktop launcher, hicolor icons, and licence notices) for x86_64 or
# aarch64 without executing either target binary.
#
# Usage: scripts/build-linux-packages.sh <arch> <yori-app> <yori-app-install> <yori> <out-dir>

set -euo pipefail
umask 022

if [ "$#" -ne 5 ]; then
  echo "usage: $0 <x86_64|aarch64> <yori-app> <yori-app-install> <yori> <out-dir>" >&2
  exit 2
fi

arch="$1"
app_bin="$2"
installer_bin="$3"
yori_bin="$4"
out_dir="$5"

case "$arch" in
  x86_64|amd64)
    deb_arch="amd64"
    rpm_arch="x86_64"
    ;;
  aarch64|arm64)
    deb_arch="arm64"
    rpm_arch="aarch64"
    ;;
  *)
    echo "::error::unsupported Linux architecture: $arch (expected x86_64 or aarch64)" >&2
    exit 1
    ;;
esac

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

for path in "$app_bin" "$installer_bin" "$yori_bin" \
  "$repo_root/LICENSE-MIT" "$repo_root/LICENSE-APACHE" "$repo_root/THIRD_PARTY_NOTICES.md"; do
  if [ ! -f "$path" ]; then
    echo "::error::missing required input file: $path" >&2
    exit 1
  fi
done

for tool in dpkg-deb rpmbuild rpm; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "::error::required packaging tool not found: $tool" >&2
    exit 1
  fi
done

work="$(mktemp -d "${RUNNER_TEMP:-/tmp}/yori-linux-pkg.XXXXXX")"
trap 'rm -rf "$work"' EXIT

detect_min_glibc() {
  local binary="$1"
  local max_ver=""
  if command -v readelf >/dev/null 2>&1; then
    max_ver="$(readelf -V "$binary" 2>/dev/null \
      | grep -oE 'GLIBC_[0-9]+\.[0-9]+(\.[0-9]+)?' \
      | sed 's/^GLIBC_//' \
      | sort -Vu \
      | tail -n 1 || true)"
  fi
  echo "${max_ver:-2.34}"
}

build_deb() {
  local stage="$1"
  local min_glibc="$2"
  local dest="$out_dir/Yori-linux-${deb_arch}.deb"
  local deb_root="$work/deb"
  local doc_dir="$deb_root/usr/share/doc/yori"

  mkdir -p "$deb_root/DEBIAN" "$doc_dir"
  cp -a "$stage/usr" "$deb_root/"
  if [ -d "$stage/opt" ]; then cp -a "$stage/opt" "$deb_root/"; fi
  if [ -d "$stage/etc" ]; then cp -a "$stage/etc" "$deb_root/"; fi
  install -m 0644 "$repo_root/LICENSE-MIT" "$doc_dir/LICENSE-MIT"
  install -m 0644 "$repo_root/LICENSE-APACHE" "$doc_dir/LICENSE-APACHE"
  install -m 0644 "$repo_root/THIRD_PARTY_NOTICES.md" "$doc_dir/THIRD_PARTY_NOTICES.md"
  cat > "$doc_dir/copyright" <<'EOF'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: yori
Source: https://github.com/yori-project/yori

Files: *
Copyright: Yori Project contributors
License: MIT or Apache-2.0
 See /usr/share/doc/yori/LICENSE-MIT, /usr/share/doc/yori/LICENSE-APACHE,
 and /usr/share/doc/yori/THIRD_PARTY_NOTICES.md for full licence texts.
EOF
  chmod 0644 "$doc_dir/copyright"

  local installed_kib
  installed_kib="$(du -sk "$deb_root/usr" $([ -d "$deb_root/opt" ] && echo "$deb_root/opt") | awk '{s+=$1} END {print s}')"
  "$installer_bin" deb-control "$arch" "$installed_kib" "$min_glibc" > "$deb_root/DEBIAN/control"
  chmod 0644 "$deb_root/DEBIAN/control"
  if [ -f "$deb_root/etc/apparmor.d/yori-browser" ]; then
    echo "/etc/apparmor.d/yori-browser" > "$deb_root/DEBIAN/conffiles"
    chmod 0644 "$deb_root/DEBIAN/conffiles"
    cat > "$deb_root/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if [ -f /etc/apparmor.d/yori-browser ] && command -v apparmor_parser >/dev/null 2>&1; then
  apparmor_parser -r /etc/apparmor.d/yori-browser || true
fi
EOF
    chmod 0755 "$deb_root/DEBIAN/postinst"
  fi
  find "$deb_root" -type d -exec chmod 0755 {} +

  dpkg-deb --root-owner-group -Zxz --build "$deb_root" "$dest"
  dpkg-deb --info "$dest"
  dpkg-deb --contents "$dest"
}

build_rpm() {
  local stage="$1"
  local dest="$out_dir/Yori-linux-${rpm_arch}.rpm"
  local rpm_top="$work/rpm"

  mkdir -p "$rpm_top"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
  "$installer_bin" rpm-spec "$stage" "$repo_root" > "$rpm_top/SPECS/yori.spec"

  rpmbuild \
    --define "_topdir $rpm_top" \
    --target "${rpm_arch}-linux" \
    -bb "$rpm_top/SPECS/yori.spec"

  local built=("$rpm_top/RPMS/$rpm_arch"/yori-*.rpm)
  if [ "${#built[@]}" -ne 1 ] || [ ! -f "${built[0]}" ]; then
    echo "::error::expected exactly one built RPM in $rpm_top/RPMS/$rpm_arch" >&2
    exit 1
  fi
  cp "${built[0]}" "$dest"
  rpm -qip "$dest"
  rpm -qpR "$dest"
  rpm -qlp "$dest"
}

main() {
  mkdir -p "$out_dir"
  local stage="$work/stage"
  "$installer_bin" stage-linux "$app_bin" "$yori_bin" "$stage"
  mkdir -p "$stage/usr/lib/yori" "$stage/opt/yori-browser" "$stage/etc/apparmor.d"
  install -m 0644 "$repo_root/tools/yori-browser/apparmor.profile" "$stage/etc/apparmor.d/yori-browser"
  if [ -n "${YORI_BROWSER_DIR:-}" ] && [ -d "$YORI_BROWSER_DIR" ]; then
    cp -a "$YORI_BROWSER_DIR/." "$stage/opt/yori-browser/"
    # GitHub artifact upload strips execute bits; restore +x on the browser helper.
    chmod 0755 "$stage/opt/yori-browser/yori-browser"
  fi
  if [ -n "${YORI_BROWSER_TOOLS_PKG:-}" ] && [ -f "$YORI_BROWSER_TOOLS_PKG" ]; then
    install -m 0644 "$YORI_BROWSER_TOOLS_PKG" "$stage/usr/lib/yori/$(basename "$YORI_BROWSER_TOOLS_PKG")"
  fi

  local min_glibc
  min_glibc="$(detect_min_glibc "$app_bin")"
  build_deb "$stage" "$min_glibc"
  build_rpm "$stage"
}

main
