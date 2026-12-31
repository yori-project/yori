# The app's own recipes and rules, named for it, imported by its justfile
# (which gives them their plain names) with the shared parts. The app's
# integration tests are one binary, `smoke`.

# The app reaches only what it may (app-reaches-its-allowlist), the
# scenario harness's app end too (app-scenario-end-apart), and the app,
# which ships, turns no `harness` feature on (ships-without-harness) and
# is linted on its own, warnings denied, without the features only its
# tests and the scenario harness turn on.
# The app's rules, which its `check` runs.
app-rules: app-reaches-its-allowlist app-scenario-end-apart (ships-without-harness "yori-app")
    cargo clippy --locked -p yori-app -- -D warnings
    if [[ "{{os()}}-{{arch()}}" == macos-aarch64 ]]; then cargo clippy --locked -p yori-app --features distributed-panels -- -D warnings; fi

# Fail, naming what was found, unless the app reaches exactly its own
# crates, those `yori-client` needs, `yori-install-folders` (the rule
# its installer follows), and `yori-release` (signed browser manifest
# verification), through a normal, build or dev dependency alike:
# the app takes the daemon's published crates and runs it only as a
# program, so it stands alone. `cargo tree` builds nothing.
app-reaches-its-allowlist:
    #!/usr/bin/env bash
    set -euo pipefail
    allowed=$(printf '%s\n' yori-app yori-automation yori-chat yori-client yori-install-folders yori-net yori-proto yori-relay-client yori-relay-protocol yori-release yori-sandbox yori-version yori-vt | sort)
    app=$(cargo tree --locked -e normal,build,dev --prefix none -f '{p}' -p yori-app | awk '/^yori-/ { print $1 }' | sort -u)
    failed=0
    for crate in $(comm -23 <(echo "$app") <(echo "$allowed")); do echo "yori-app reaches $crate"; failed=1; done
    for crate in $(comm -13 <(echo "$app") <(echo "$allowed")); do echo "yori-app no longer reaches $crate"; failed=1; done
    exit "$failed"

# Fail, naming what was found, if the scenario harness's app end reaches
# a Yori crate beyond its allowlist, through a normal, build or dev
# dependency alike: it reaches no `yori-daemon`, `yori-relay` or
# `yori-relay-program`, so it stands alone. A crate it comes to need is
# added here with the reason. `cargo tree` builds nothing.
app-scenario-end-apart: (reaches-only "yori-app-scenarios" "yori-app" "yori-automation" "yori-chat" "yori-client" "yori-install-folders" "yori-net" "yori-proto" "yori-relay-client" "yori-relay-protocol" "yori-release" "yori-sandbox" "yori-scenario" "yori-scenario-macros" "yori-version" "yori-vt")

# The app's smoke checks on a display server of their own,
# never yours: `just app-smoke` (X11 under Xvfb), `just app-smoke wayland`
# (a headless sway for each check at once), `just app-smoke both` (Linux:
# the two at the same time, each in a capped scope of its own, its lines
# prefixed `[x11]` or `[wayland]`), `just app-smoke x11 20` for 20 runs in
# a row, and check names after that to run only those. With the programs
# they run, the relay among them (scripts/with-test-yori.sh --relay). In a
# capped scope on Linux.
app-smoke backend="x11" runs="1" *checks: rustup before-build
    scripts/capped.sh scripts/with-test-yori.sh --relay scripts/app-smoke.sh {{ backend }} {{ runs }} {{ checks }}

# The harness's app-actor tests. On Linux they run in
# `just check` too, each run on an Xvfb of its own; on the Mac an app's
# window opens on the logged-in display, so `just check` skips them and
# this runs them (YORI_TEST_APP_WINDOWS=1). In a capped scope on Linux.
app-actor: rustup before-build
    YORI_TEST_APP_WINDOWS=1 scripts/capped.sh scripts/with-test-yori.sh cargo nextest run --locked -E 'package(yori-app-scenarios) & binary(integration) & test(/^(app|watchdog)::/)'

# Run the private Notebook scenario on its own display and keep three local screenshots.
panel-demo: rustup before-build
    mkdir -p target/panel-demo
    YORI_SHOTS="$PWD/target/panel-demo" YORI_BIN="${YORI_BIN:-$(command -v yori)}" scripts/capped.sh scripts/scenario.sh run S-090 --json

# Open an interactive scratch window on a private display. Installation requires a click.
panel-try source="fixture": rustup before-build
    cargo build --locked --workspace --bin yori-app --example panel-try
    scripts/capped.sh "${CARGO_TARGET_DIR:-target}/debug/examples/panel-try" "${CARGO_TARGET_DIR:-target}/debug/yori-app" {{quote(source)}}

# Exercise two local fixture packages in one daemonless Linux app.
panel-proof: rustup before-build
    cargo build --locked --workspace --bin yori-app --example panel-try
    scripts/capped.sh xvfb-run -a -s "-screen 0 1280x900x24" env -u WAYLAND_DISPLAY YORI_PANEL_PROOF_XVFB=1 "${CARGO_TARGET_DIR:-target}/debug/examples/panel-try" "${CARGO_TARGET_DIR:-target}/debug/yori-app" proof

registry-proof: rustup before-build
    cargo build --locked --workspace --bin yori-app --example panel-try
    scripts/capped.sh xvfb-run -a -s "-screen 0 1280x900x24" env -u WAYLAND_DISPLAY YORI_PANEL_PROOF_XVFB=1 "${CARGO_TARGET_DIR:-target}/debug/examples/panel-try" "${CARGO_TARGET_DIR:-target}/debug/yori-app" registry

# The runner is its own package, so the workspace checks do not reach it.
[private]
portable-runner-check:
    cd crates/app/panels/portable && just check

# Build and ad-hoc sign the macOS Apple Virtualization.framework helper
# (`yori-vm`) beside the debug app binary.
sandbox-helper:
    crates/sandbox/macos/build-yori-vm.sh "${CARGO_TARGET_DIR:-target}/debug/yori-vm"

# Build the runner that a `panels` build embeds, for this machine.
[private]
portable-runner:
    cd crates/app/panels/portable && cargo build --locked --release --target {{ portable_target }}

portable_target := if os() == "macos" { "aarch64-apple-darwin" } else { "x86_64-unknown-linux-musl" }

# Every check that needs a real portable panel, against a fixture that the
# plugin catalogue's `portable-demo` staged: hostile guests, a full notebook,
# offline reopening, blocking, the app window and S-090.
portable-check fixture: rustup before-build portable-runner-check portable-runner
    #!/usr/bin/env bash
    set -euo pipefail
    pin() { shasum -a 256 "$1" | cut -d' ' -f1; }
    export YORI_TEST_PANEL="$(cd {{ quote(fixture) }} && pwd -P)"
    export YORI_PANEL_RUNNER="$PWD/crates/app/panels/portable/target/{{ portable_target }}/release/panel-runner"
    export YORI_PANEL_RUNNER_SHA256="$(pin "$YORI_PANEL_RUNNER")"
    export YORI_PORTABLE_ROOT_SHA256="$(pin "$YORI_TEST_PANEL/root.json")"
    export YORI_PORTABLE_RELEASES_SHA256="$(pin "$YORI_TEST_PANEL/packages.json")"
    scratch="$(mktemp -d /tmp/yori-XXXXXX)"
    trap 'rm -rf "$scratch"' EXIT
    export YORI_HOME="$scratch/home" YORI_CONFIG_HOME="$scratch/config"
    cargo build --locked --workspace --bin yori-app --example panel-try
    for check in catalog_install_offline_reopen_and_block a_full_notebook_saves_moves_and_reopens a_native_notebook_moves_with_its_notes notebook_round_trips; do
        YORI_APP_HOME="$scratch/$check" cargo test --locked --workspace --lib "$check" -- --ignored --nocapture
    done
    if [[ "$(uname)" == Linux ]]; then
        cargo test --locked --workspace --lib portable::sandbox_tests -- --ignored
    fi
    window=()
    if [[ "$(uname)" == Linux ]]; then window=(xvfb-run -a -s "-screen 0 1280x900x24" env -u WAYLAND_DISPLAY); fi
    app="${CARGO_TARGET_DIR:-target}/debug"
    scripts/capped.sh ${window[@]+"${window[@]}"} "$app/examples/panel-try" "$app/yori-app" portable-proof
    unset YORI_HOME YORI_CONFIG_HOME
    YORI_BIN="${YORI_BIN:-$(command -v yori)}" scripts/capped.sh scripts/scenario.sh run S-090 --json

# Install, update, block and remove any portable plugin in the app window,
# against a fixture that the plugin catalogue's `pack` made from the steps
# `listed`, `approved`, `updated` and `blocked`.
portable-lifecycle fixture: rustup before-build portable-runner
    #!/usr/bin/env bash
    set -euo pipefail
    pin() { shasum -a 256 "$1" | cut -d' ' -f1; }
    export YORI_TEST_PANEL="$(cd {{ quote(fixture) }} && pwd -P)"
    export YORI_PANEL_RUNNER="$PWD/crates/app/panels/portable/target/{{ portable_target }}/release/panel-runner"
    export YORI_PANEL_RUNNER_SHA256="$(pin "$YORI_PANEL_RUNNER")"
    export YORI_PORTABLE_ROOT_SHA256="$(pin "$YORI_TEST_PANEL/root.json")"
    export YORI_PORTABLE_RELEASES_SHA256="$(pin "$YORI_TEST_PANEL/packages.json")"
    cargo build --locked --workspace --bin yori-app --example panel-try
    window=()
    if [[ "$(uname)" == Linux ]]; then window=(xvfb-run -a -s "-screen 0 1280x900x24" env -u WAYLAND_DISPLAY); fi
    app="${CARGO_TARGET_DIR:-target}/debug"
    scripts/capped.sh ${window[@]+"${window[@]}"} "$app/examples/panel-try" "$app/yori-app" portable-lifecycle

# Run the real feature-off binary, separate from harness dev-dependencies.
panels-disabled: rustup before-build
    cargo build --locked --workspace --example panel-try
    cargo build --locked -p yori-app --bin yori-app
    scripts/capped.sh xvfb-run -a env -u WAYLAND_DISPLAY strace -f -qq -e connect,sendto -o "${CARGO_TARGET_DIR:-target}/panel-default.trace" "${CARGO_TARGET_DIR:-target}/debug/examples/panel-try" "${CARGO_TARGET_DIR:-target}/debug/yori-app" disabled
    test -s "${CARGO_TARGET_DIR:-target}/panel-default.trace" && ! grep -E 'sa_family=AF_INET6?' "${CARGO_TARGET_DIR:-target}/panel-default.trace"

# Write crates/app/layouts/layout-schema-<n>.json again, from the rules the
# app reads a layout by (crates/app/layouts/README.md). In a capped scope on
# Linux.
layout-schema: rustup before-build
    scripts/capped.sh cargo test --locked --workspace --lib -- --ignored --exact model::layouts::tests::schema::write_the_shipped_schema
