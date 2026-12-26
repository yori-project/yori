#!/usr/bin/env bash
# Check a finished disk image with Apple's own tools. Runs on a Mac, without
# credentials (docs/designs/linux-signing.md).
#
# Usage: scripts/check-dmg.sh <image.dmg> <developer-id|ad-hoc>

set -euo pipefail

# In the signature of every release.
readonly team=SG3UWWGPGQ
# Developer ID Application, by the certificate extensions Apple marks it with.
readonly developer_id="anchor apple generic \
and certificate 1[field.1.2.840.113635.100.6.2.6] exists \
and certificate leaf[field.1.2.840.113635.100.6.1.13] exists \
and certificate leaf[subject.OU] = $team"

if [ "$#" -ne 2 ] || [[ "$2" != developer-id && "$2" != ad-hoc ]]; then
  echo "usage: $0 <image.dmg> <developer-id|ad-hoc>" >&2
  exit 2
fi

image="$1"
signing="$2"
mount="$(mktemp -d "${RUNNER_TEMP:-/tmp}/yori-image.XXXXXX")"
trap 'hdiutil detach "$mount" >/dev/null 2>&1 || true; rmdir "$mount"' EXIT

main() {
  local app="$mount/Yori.app"
  hdiutil verify "$image"
  hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$image" >/dev/null
  check_layout
  codesign --verify --deep --strict --verbose=2 "$app"
  if [ "$signing" = ad-hoc ]; then
    signature_of "$app" | grep -Fx "Signature=adhoc"
    return
  fi
  check_program "$app/Contents/MacOS/yori" yori
  check_program "$app" io.github.matthammond96.yori
  spctl --assess --type execute --verbose "$app"
  codesign --verify --strict -R="$developer_id" "$image"
  xcrun stapler validate "$image"
  spctl --assess --type open --context context:primary-signature --verbose "$image"
}

check_layout() {
  (cd "$mount" && find . -mindepth 1 -maxdepth 1 | LC_ALL=C sort) | diff -u <(printf '%s\n' ./Applications ./Yori.app) -
  [[ "$(readlink "$mount/Applications")" == /Applications ]]
}

# macOS remembers what a person allowed an app by its designated requirement,
# so it must stay the one earlier releases had.
check_program() {
  local program="$1" wanted="identifier \"$2\" and $developer_id" designated signature
  codesign --verify --strict -R="$wanted" "$program"
  designated="$(codesign --display -r- "$program" 2>/dev/null | sed -nE 's/^(# )?designated => //p')"
  diff -u <(plain_requirement "$wanted") <(plain_requirement "$designated")
  signature="$(signature_of "$program")"
  grep -E '^CodeDirectory .*flags=0x[0-9a-f]+\([^)]*runtime' <<< "$signature"
  grep -E '^Timestamp=' <<< "$signature"
}

# codesign prints an identifier with or without quotes, and `exists` as a comment.
plain_requirement() { sed -E 's,/\* exists \*/,exists,g; s/"//g' <<< "$1"; }

signature_of() { codesign --display --verbose=4 "$1" 2>&1; }

main
