#!/usr/bin/env bash
# The scenario runner, `yori-app-scenario` (every scenario with app
# people), built as `just check`'s test build built it, then run with
# these arguments (`just scenarios`, `just scenario`):
#
#   scripts/scenario.sh run S-050 --json
#   scripts/scenario.sh run --all
#   scripts/scenario.sh list
#
# Built with the whole workspace's features (`cargo build --workspace
# --bin yori-app-scenario`), as every test build asks for what it runs
# (docs/engineering/testing.md, "One build"), so straight after `just
# check` nothing compiles, and after an edit only what changed. Run as the
# binary cargo built, not `cargo run -p yori-app-scenarios`, which
# resolves features for the runner alone and so builds every crate it
# reaches again. The runner builds the app, when a scenario needs it, the
# same way before it runs anything.
#
# Its machines run the `yori` YORI_BIN names, else a release's, which the
# runner fetches and checks itself. YORI_SERVER_BUILD is only ever given
# here, since nothing here makes a static Linux build of `yori`: under a
# released `yori` a server gets its release's build, from the run's
# release host, and needs none; under a local one, a scenario that reaches
# a server (where Docker answers) fails at its server step, saying so,
# unless YORI_SERVER_BUILD names a static build of that `yori`'s version.
# `scripts/scenario.sh needs <ids>` prints `server` for a selection that
# needs one.
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
cd "$repo"

cargo build --locked --workspace --bin yori-app-scenario
exec "$(cd "${CARGO_TARGET_DIR:-target}" && pwd -P)/debug/yori-app-scenario" "$@"
