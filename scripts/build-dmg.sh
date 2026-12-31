#!/usr/bin/env bash
# Check the staged bundle against the draft, sign it and package it into a
# drag-to-Applications .dmg. Runs on Linux, with the tools of
# .github/actions/mac-image-tools (docs/designs/linux-signing.md).
#
# Usage: scripts/build-dmg.sh <contents> <checked-files> <version> <signing> <out.dmg>
#
# <signing> is `ad-hoc`, which needs no credentials, or `developer-id`, which
# also notarizes and staples the image and needs all of:
#   APPLE_CERTIFICATE_P12       base64-encoded Developer ID Application .p12
#   APPLE_CERTIFICATE_PASSWORD  password for the .p12
#   APPLE_SIGNING_IDENTITY      e.g. "Developer ID Application: Name (TEAMID)"
#   APPLE_TEAM_ID               10-character Apple Developer Team ID
#   APPLE_NOTARY_KEY            App Store Connect API key, as the JSON written by
#                               `rcodesign encode-app-store-connect-api-key`

set -euo pipefail

readonly credentials=(
  APPLE_CERTIFICATE_P12
  APPLE_CERTIFICATE_PASSWORD
  APPLE_SIGNING_IDENTITY
  APPLE_TEAM_ID
  APPLE_NOTARY_KEY
)
# The programs started below get the credentials only as files made for them.
export -n "${credentials[@]}"

readonly notary_wait_seconds=1200

if [ "$#" -ne 5 ] || [[ "$4" != developer-id && "$4" != ad-hoc ]]; then
  echo "usage: $0 <contents> <checked-files> <version> <developer-id|ad-hoc> <out.dmg>" >&2
  exit 2
fi

contents="$1"
checked="$2"
version="$3"
signing="$4"
out_dmg="$5"

work="$(mktemp -d "${RUNNER_TEMP:-/tmp}/yori-dmg.XXXXXX")"
trap 'rm -rf "$work"' EXIT
readonly signer="$work/signer.pem"

main() {
  local stage="$work/stage"
  local bundle="$stage/Yori.app"
  mkdir -p "$stage" "$(dirname "$out_dmg")"

  if [ "$signing" = developer-id ]; then
    require_credentials
    prepare_signer
  fi
  stage_bundle "$bundle"
  sign_bundle "$bundle"
  create_dmg "$stage" "$out_dmg"
  if [ "$signing" = developer-id ]; then
    rcodesign sign --pem-file "$signer" "$out_dmg"
    notarize_and_staple "$out_dmg"
  fi
}

require_credentials() {
  local name missing=()
  for name in "${credentials[@]}"; do
    if [ -z "${!name:-}" ]; then missing+=("$name"); fi
  done
  if [ "${#missing[@]}" -gt 0 ]; then
    echo "::error::incomplete Apple signing configuration; missing: ${missing[*]}" >&2
    exit 1
  fi
}

# rcodesign signs with the first certificate it finds, so only the leaf goes
# in. `-legacy` reads the encryption Keychain Access exports with as well as
# the current one, which rcodesign can't read itself.
prepare_signer() {
  local p12="$work/certificate.p12" subject
  (
    umask 077
    base64 --decode --ignore-garbage <<< "$APPLE_CERTIFICATE_P12" > "$p12"
    openssl pkcs12 -legacy -in "$p12" -clcerts -nodes -passin fd:3 -out "$signer" 3<<< "$APPLE_CERTIFICATE_PASSWORD"
  )
  rm -f "$p12"
  subject="$(openssl x509 -in "$signer" -noout -subject -nameopt multiline,utf8,-esc_msb)"
  require_subject "$subject" commonName "$APPLE_SIGNING_IDENTITY"
  require_subject "$subject" organizationalUnitName "$APPLE_TEAM_ID"
}

require_subject() {
  local subject="$1" field="$2" wanted="$3" found
  found="$(sed -nE "s/^ *$field += //p" <<< "$subject")"
  if [ "$found" != "$wanted" ]; then
    echo "::error::the signing certificate's $field isn't the configured one" >&2
    exit 1
  fi
}

# Artifact transport drops modes. Rebuild only the four expected files
# in a fresh tree, never executing the installer on the signing runner.
stage_bundle() {
  local dest="$1/Contents" file
  if [ ! -d "$contents" ] || [ -n "$(find "$contents" ! -type f ! -type d -print)" ]; then
    echo "::error::unexpected file type in bundle" >&2
    exit 1
  fi
  (cd "$contents" && find . -type f | LC_ALL=C sort) > "$work/files"
  local has_browser=0 has_tools=0 has_vm=0
  if unzip -Z1 "$checked/Yori-macos-aarch64.zip" | grep -qx YoriBrowser; then
    has_browser=1
  fi
  if [ -f "$checked/yori-vm-macos-aarch64" ]; then
    has_vm=1
  fi
  if [ -f "$checked/yori-browser-tools-macos-aarch64.tar.zst" ] && [ -f "$contents/Resources/yori-browser-tools-macos-aarch64.tar.zst" ]; then
    has_tools=1
  fi
  {
    printf '%s\n' ./Info.plist
    if [ "$has_browser" -eq 1 ]; then printf '%s\n' ./MacOS/YoriBrowser; fi
    if [ "$has_vm" -eq 1 ]; then printf '%s\n' ./MacOS/yori-vm; fi
    printf '%s\n' ./MacOS/yori ./MacOS/yori-app ./Resources/Yori.icns
    if [ "$has_tools" -eq 1 ]; then printf '%s\n' ./Resources/yori-browser-tools-macos-aarch64.tar.zst; fi
  } | LC_ALL=C sort | diff -u - "$work/files"
  mkdir -p "$dest/MacOS" "$dest/Resources"
  for file in Info.plist Resources/Yori.icns MacOS/yori MacOS/yori-app; do
    cp "$contents/$file" "$dest/$file"
  done
  chmod 644 "$dest/Info.plist" "$dest/Resources/Yori.icns"
  chmod 755 "$dest/MacOS/yori" "$dest/MacOS/yori-app"
  cmp "$checked/yori-macos-aarch64" "$dest/MacOS/yori"
  unzip -p "$checked/Yori-macos-aarch64.zip" yori-app | cmp - "$dest/MacOS/yori-app"
  if [ "$has_browser" -eq 1 ]; then
    cp "$contents/MacOS/YoriBrowser" "$dest/MacOS/YoriBrowser"
    chmod 755 "$dest/MacOS/YoriBrowser"
    unzip -p "$checked/Yori-macos-aarch64.zip" YoriBrowser | cmp - "$dest/MacOS/YoriBrowser"
  fi
  if [ "$has_vm" -eq 1 ]; then
    cp "$contents/MacOS/yori-vm" "$dest/MacOS/yori-vm"
    chmod 755 "$dest/MacOS/yori-vm"
    cmp "$checked/yori-vm-macos-aarch64" "$dest/MacOS/yori-vm"
    unzip -p "$checked/Yori-macos-aarch64.zip" yori-vm | cmp - "$dest/MacOS/yori-vm"
  fi
  if [ "$has_tools" -eq 1 ]; then
    cp "$contents/Resources/yori-browser-tools-macos-aarch64.tar.zst" "$dest/Resources/yori-browser-tools-macos-aarch64.tar.zst"
    chmod 644 "$dest/Resources/yori-browser-tools-macos-aarch64.tar.zst"
    cmp "$checked/yori-browser-tools-macos-aarch64.tar.zst" "$dest/Resources/yori-browser-tools-macos-aarch64.tar.zst"
  fi
  check_plist "$dest/Info.plist"
}

check_plist() {
  python3 -I - "$1" "$version" <<'PYTHON'
import plistlib
import sys

path, version = sys.argv[1:]
wanted = {
    "CFBundleExecutable": "yori-app",
    "CFBundleIdentifier": "io.github.matthammond96.yori",
    "CFBundleVersion": version,
    "CFBundleShortVersionString": version,
}
with open(path, "rb") as file:
    plist = plistlib.load(file)
wrong = {key: plist.get(key) for key, value in wanted.items() if plist.get(key) != value}
if wrong:
    sys.exit(f"::error::unexpected Info.plist values: {wrong}")
PYTHON
}

# yori first: signing the bundle signs it again and keeps only the flags
# its own signature already has. The main app bundle gets audio-input
# entitlement for M10i microphone pass-through under Hardened Runtime.
sign_bundle() {
  local bundle="$1" flags=() repo_root entitlements vm_entitlements
  repo_root="$(cd "$(dirname "$0")/.." && pwd)"
  entitlements="$repo_root/crates/app/assets/entitlements.plist"
  vm_entitlements="$repo_root/crates/app/assets/yori-vm.entitlements"
  if [ "$signing" = developer-id ]; then
    flags=(--pem-file "$signer" --code-signature-flags runtime)
  fi
  rcodesign sign "${flags[@]}" "$bundle/Contents/MacOS/yori"
  if [ -f "$bundle/Contents/MacOS/YoriBrowser" ]; then
    rcodesign sign "${flags[@]}" "$bundle/Contents/MacOS/YoriBrowser"
  fi
  if [ -f "$bundle/Contents/MacOS/yori-vm" ]; then
    rcodesign sign "${flags[@]}" --entitlements-xml-path "$vm_entitlements" "$bundle/Contents/MacOS/yori-vm"
  fi
  rcodesign sign "${flags[@]}" --entitlements-xml-path "$entitlements" "$bundle"
}

create_dmg() {
  local stage="$1" dest="$2" volume="$work/volume.hfs"
  local payload_kib metadata_kib=$((32 * 1024))
  payload_kib="$(du -ks --apparent-size "$stage" | cut -f1)"
  truncate -s "$((payload_kib + metadata_kib))K" "$volume"
  mkfs.hfsplus -v Yori "$volume"
  hfsplus "$volume" addall "$stage" /
  hfsplus "$volume" symlink /Applications /Applications
  rm -f "$dest"
  dmg build "$volume" "$dest"
}

notarize_and_staple() {
  local key="$work/notary-key.json"
  (umask 077 && printf '%s' "$APPLE_NOTARY_KEY" > "$key")
  rcodesign notary-submit --api-key-file "$key" --max-wait-seconds "$notary_wait_seconds" --staple "$1"
}

main
