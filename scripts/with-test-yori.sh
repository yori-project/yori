#!/usr/bin/env bash
# Run a command with `YORI_BIN` naming the `yori` the app's tests, smoke
# checks and scenarios run: the one it names already, else a release's,
# fetched and checked by the scenario runner (`yori-app-scenario fetch
# yori`): the latest, or the one `YORI_DAEMON_RELEASE` names. With
# `--relay` first, `YORI_RELAY_BIN` too, the relay program, `yori-relay`,
# that the `relay` smoke check starts, by the same rule
# (`fetch yori-relay`, `YORI_RELAY_RELEASE`); without it a set
# `YORI_RELAY_BIN` is passed on as it is, and nothing else needs one.
#
#   scripts/with-test-yori.sh cargo nextest run
#   scripts/with-test-yori.sh --relay scripts/app-smoke.sh x11 1
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
cd "$repo"

relay_too=false
if [ "${1:-}" = --relay ]; then
    relay_too=true
    shift
fi

fetched() {
    # As every test build asks for it (docs/engineering/testing.md, "One build").
    cargo build --quiet --locked --workspace --bin yori-app-scenario
    "$(cd "${CARGO_TARGET_DIR:-target}" && pwd -P)/debug/yori-app-scenario" fetch "$1"
}

if [ -z "${YORI_BIN:-}" ]; then
    YORI_BIN="$(fetched yori)"
    export YORI_BIN
fi
if $relay_too && [ -z "${YORI_RELAY_BIN:-}" ]; then
    YORI_RELAY_BIN="$(fetched yori-relay)"
    export YORI_RELAY_BIN
fi
exec "$@"
