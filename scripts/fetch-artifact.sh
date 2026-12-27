#!/usr/bin/env bash
# Download and unpack an artifact of this workflow run over many connections.
# Outside GitHub's network its storage gives each one well under 1 MB/s, too
# slow for actions/download-artifact, which uses one.
#
# Usage: scripts/fetch-artifact.sh <artifact> <folder>
# Needs GH_TOKEN, GITHUB_REPOSITORY and GITHUB_RUN_ID.

set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: $0 <artifact> <folder>" >&2
  exit 2
fi

readonly connections=48
readonly part_bytes=$((2 * 1024 * 1024))
name="$1"
folder="$2"
work="$(mktemp -d "${RUNNER_TEMP:-/tmp}/yori-artifact.XXXXXX")"
trap 'rm -rf "$work"' EXIT

main() {
  local id size digest url
  read -r id size digest < <(gh api "repos/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID/artifacts?name=$name" \
    --jq '.artifacts | max_by(.id) | "\(.id) \(.size_in_bytes) \(.digest)"')
  # The storage's own address, which must not be sent the token.
  url="$(curl --fail --silent --show-error --output /dev/null --write-out '%{redirect_url}' \
    --config - "https://api.github.com/repos/$GITHUB_REPOSITORY/actions/artifacts/$id/zip" \
    <<< "header = \"Authorization: Bearer $GH_TOKEN\"")"
  download "$url" "$size"
  echo "${digest#sha256:}  $work/artifact.zip" | shasum -a 256 -c -
  mkdir -p "$folder"
  unzip -q "$work/artifact.zip" -d "$folder"
}

# Small parts, so that a slow connection holds back little of the whole.
download() {
  local url="$1" size="$2" first
  # shellcheck disable=SC2016  # each inner bash expands its own arguments
  for ((first = 0; first < size; first += part_bytes)); do
    printf '%012d %d\n' "$first" "$((first + part_bytes - 1))"
  done | URL="$url" WORK="$work" xargs -n 2 -P "$connections" bash -c '
    curl --fail --silent --show-error --retry 5 --retry-all-errors --speed-limit 20000 --speed-time 15 \
      --range "$((10#$1))-$2" --output "$WORK/part-$1" "$URL"' _
  cat "$work"/part-* > "$work/artifact.zip"
}

main
