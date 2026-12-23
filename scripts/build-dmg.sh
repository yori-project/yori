#!/usr/bin/env bash
# Check the staged bundle against the draft, sign it and package it
# into a drag-to-Applications .dmg, and—when Apple Developer ID credentials
# are configured—notarize and staple the .dmg for Gatekeeper.
#
# Usage: scripts/build-dmg.sh <contents> <checked-files> <version> <out.dmg>
#
# Signing credentials (all six set -> Developer ID + notarization; all six
# empty -> ad-hoc signed .dmg with a notice; partial configuration -> error):
#   APPLE_CERTIFICATE_P12       base64-encoded Developer ID Application .p12
#   APPLE_CERTIFICATE_PASSWORD  password for the .p12
#   APPLE_SIGNING_IDENTITY      e.g. "Developer ID Application: Name (TEAMID)"
#   APPLE_ID                    Apple account email for notarytool
#   APPLE_APP_PASSWORD          app-specific password for notarytool
#   APPLE_TEAM_ID               10-character Apple Developer Team ID

set -euo pipefail

if [ "$#" -ne 4 ]; then
  echo "usage: $0 <contents> <checked-files> <version> <out.dmg>" >&2
  exit 2
fi

contents="$1"
checked="$2"
version="$3"
out_dmg="$4"

work="$(mktemp -d "${RUNNER_TEMP:-/tmp}/yori-dmg.XXXXXX")"
keychain=""

cleanup() {
  if [ -n "$keychain" ] && [ -f "$keychain" ]; then
    security delete-keychain "$keychain" >/dev/null 2>&1 || true
  fi
  rm -rf "$work"
}
trap cleanup EXIT

detect_signing_mode() {
  local vars=(
    APPLE_CERTIFICATE_P12
    APPLE_CERTIFICATE_PASSWORD
    APPLE_SIGNING_IDENTITY
    APPLE_ID
    APPLE_APP_PASSWORD
    APPLE_TEAM_ID
  )
  local set_count=0
  local missing=()
  local name
  for name in "${vars[@]}"; do
    if [ -n "${!name:-}" ]; then
      set_count=$((set_count + 1))
    else
      missing+=("$name")
    fi
  done
  if [ "$set_count" -eq "${#vars[@]}" ]; then
    echo "developer-id"
  elif [ "$set_count" -eq 0 ]; then
    echo "ad-hoc"
  else
    echo "::error::incomplete Apple signing configuration; missing: ${missing[*]}" >&2
    exit 1
  fi
}

setup_keychain() {
  local kc_pass cert_file
  keychain="$work/signing.keychain-db"
  kc_pass="$(openssl rand -hex 24)"
  cert_file="$work/certificate.p12"

  (
    umask 077
    printf '%s' "$APPLE_CERTIFICATE_P12" | tr -d '[:space:]' | base64 --decode > "$cert_file"
  )

  security create-keychain -p "$kc_pass" "$keychain"
  security set-keychain-settings -lut 21600 "$keychain"
  security unlock-keychain -p "$kc_pass" "$keychain"
  security import "$cert_file" \
    -P "$APPLE_CERTIFICATE_PASSWORD" \
    -A -t cert -f pkcs12 -k "$keychain"
  rm -f "$cert_file"
  security set-key-partition-list -S apple-tool:,apple: -k "$kc_pass" "$keychain" >/dev/null

  local existing=()
  local line
  while IFS= read -r line; do
    line="${line#"${line%%[![:space:]]*}"}"
    line="${line%\"}"
    line="${line#\"}"
    if [ -n "$line" ]; then
      existing+=("$line")
    fi
  done < <(security list-keychains -d user)
  security list-keychains -d user -s "$keychain" "${existing[@]}"
}

# Artifact transport drops modes. Rebuild only the four expected files
# in a fresh tree, never executing the installer on the signing runner.
stage_bundle() {
  local dest="$1/Contents" file plist
  if [ ! -d "$contents" ] || [ -n "$(find "$contents" ! -type f ! -type d -print)" ]; then
    echo "::error::unexpected file type in bundle" >&2
    exit 1
  fi
  (cd "$contents" && find . -type f | LC_ALL=C sort) > "$work/files"
  printf '%s\n' ./Info.plist ./MacOS/yori ./MacOS/yori-app ./Resources/Yori.icns | diff -u - "$work/files"
  mkdir -p "$dest/MacOS" "$dest/Resources"
  for file in Info.plist Resources/Yori.icns MacOS/yori MacOS/yori-app; do
    cp "$contents/$file" "$dest/$file"
  done
  chmod 755 "$dest/MacOS/yori" "$dest/MacOS/yori-app"
  cmp "$checked/yori-macos-aarch64" "$dest/MacOS/yori"
  unzip -p "$checked/Yori-macos-aarch64.zip" yori-app | cmp - "$dest/MacOS/yori-app"
  plist="$dest/Info.plist"
  plutil -lint "$plist"
  [[ "$(plutil -extract CFBundleExecutable raw "$plist")" == yori-app ]]
  [[ "$(plutil -extract CFBundleIdentifier raw "$plist")" == io.github.matthammond96.yori ]]
  [[ "$(plutil -extract CFBundleVersion raw "$plist")" == "$version" ]]
  [[ "$(plutil -extract CFBundleShortVersionString raw "$plist")" == "$version" ]]
}

sign_bundle_developer_id() {
  local bundle="$1"
  local flags=(--force --options runtime --timestamp --keychain "$keychain" --sign "$APPLE_SIGNING_IDENTITY")
  codesign "${flags[@]}" "$bundle/Contents/MacOS/yori"
  codesign "${flags[@]}" "$bundle/Contents/MacOS/yori-app"
  codesign "${flags[@]}" "$bundle"
  codesign --verify --deep --strict --verbose=2 "$bundle"
}

sign_bundle_ad_hoc() {
  local bundle="$1"
  local flags=(--force --sign - --timestamp=none)
  codesign "${flags[@]}" "$bundle/Contents/MacOS/yori"
  codesign "${flags[@]}" "$bundle/Contents/MacOS/yori-app"
  codesign "${flags[@]}" "$bundle"
  codesign --verify --deep --strict "$bundle"
}

create_dmg() {
  local stage="$1"
  local dest="$2"
  mkdir -p "$(dirname "$dest")"
  rm -f "$dest"

  # Automatic sizing can leave too little room for filesystem metadata.
  # Use apparent size so compressed or cloned source files count in full.
  local payload_kib capacity_kib
  local metadata_kib=$((32 * 1024))
  payload_kib="$(du -Aks "$stage" | cut -f1)"
  [[ "$payload_kib" =~ ^[1-9][0-9]*$ ]] || { echo "::error::invalid bundle size" >&2; return 1; }
  capacity_kib=$((payload_kib + metadata_kib))

  # macOS runners occasionally hit a transient "Resource busy" from Spotlight
  # indexing the freshly mounted image; retry a few times before failing.
  local attempt
  for attempt in 1 2 3; do
    if hdiutil create -size "${capacity_kib}k" -volname "Yori" -srcfolder "$stage" \
      -ov -format UDZO -imagekey zlib-level=9 "$dest"; then
      return 0
    fi
    if [ "$attempt" -lt 3 ]; then
      sleep 2
    fi
  done
  echo "::error::hdiutil create failed after 3 attempts" >&2
  return 1
}

notarize_and_staple_dmg() {
  local dmg="$1"
  codesign --force --timestamp --keychain "$keychain" --sign "$APPLE_SIGNING_IDENTITY" "$dmg"
  codesign --verify --verbose=2 "$dmg"
  xcrun notarytool submit "$dmg" \
    --apple-id "$APPLE_ID" \
    --password "$APPLE_APP_PASSWORD" \
    --team-id "$APPLE_TEAM_ID" \
    --wait
  xcrun stapler staple "$dmg"
  xcrun stapler validate "$dmg"
  spctl -a -t open --context context:primary-signature -v "$dmg"
}

main() {
  local mode stage bundle
  mode="$(detect_signing_mode)"
  stage="$work/stage"
  mkdir -p "$stage"

  bundle="$stage/Yori.app"
  stage_bundle "$bundle"
  ln -s /Applications "$stage/Applications"

  if [ "$mode" = "developer-id" ]; then
    setup_keychain
    sign_bundle_developer_id "$bundle"
  else
    echo "::notice::Apple Developer ID secrets are not configured; building an ad-hoc signed, unnotarized DMG"
    sign_bundle_ad_hoc "$bundle"
  fi

  create_dmg "$stage" "$out_dmg"

  if [ "$mode" = "developer-id" ]; then
    notarize_and_staple_dmg "$out_dmg"
  fi
  hdiutil verify "$out_dmg"
}

main
