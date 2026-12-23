# The app's developer commands. `just` lists them.
#
# Everything here that starts Yori uses a scratch YORI_HOME, never your real
# one, except `install`, which is for your own setup.
#
# The recipes are in parts: just/workspace.just, which every Yori
# repository shares, and just/app.just, the app's own, named for it. This
# imports them and gives the app's their plain names.

import "just/workspace.just"
import "just/app.just"

# Where `just install` puts `yori` (and, on Linux, the app beside it).
# Override with YORI_INSTALL_DIR or `just install_dir=/some/dir install`.

install_dir := env("YORI_INSTALL_DIR", home_directory() / ".local" / "bin")

# Where `just install` puts Yori.app on macOS: ~/Applications unless set
# with YORI_APPS_DIR or `just apps_dir=/some/dir install`. (On Linux the
# app's launcher and icons go in XDG_DATA_HOME, else ~/.local/share.) Left
# empty here so the install can tell a given folder from the default: an
# install into another install_dir or YORI_HOME must give it.

apps_dir := env("YORI_APPS_DIR", "")

alias build := workspace-build
alias test := workspace-test

# Nothing: the app's crates need no tool beyond the pinned toolchain
# (`yori-vt` installs the Zig it builds with itself).
[private]
before-build:

# No test starts a build of its own that the test build doesn't make.
[private]
before-tests:

# The app's rules, then fmt, clippy, tests and cargo-deny over the whole
# workspace. The test build also makes the app and scenario runner the
# tests, `just scenarios` and `just app-smoke` then run.
# Everything a pull request must pass except scenarios: fmt, clippy, tests, cargo-deny, the app's rules.
check: check-source workspace-check-tests workspace-check-docs

# Release builds run this group alongside the tests on another runner.
[private]
check-source: rustup sweep app-rules before-build workspace-lint

# The runner (scripts/scenario.sh) and the app it builds before it runs
# anything are the ones `just check` built, or rebuilt where the code
# changed since, so the scenarios test the current code. Its machines run
# the `yori` YORI_BIN names, else a release's. In a capped scope on Linux;
# each machine also gets a capped slice.
# Run scenarios: `just scenarios` for all of them, `just scenarios fast` for a tag.
scenarios tag="all": rustup
    scripts/capped.sh scripts/scenario.sh run {{ if tag == "all" { "--all" } else { "--tag " + quote(tag) } }}

# The scenario runner with these arguments, built as `just scenarios`
# builds it: `just scenario run S-050 --json`, `just scenario list`
# (docs/engineering/scenarios.md, "Running"). In a capped scope on Linux.
scenario +args: rustup
    scripts/capped.sh scripts/scenario.sh {{ args }}

# Build the app in release mode (no tests); install it (on Linux beside
# `yori` with a launcher, on macOS Yori.app in apps_dir) and the `yori` it
# runs (YORI_INSTALL_FROM, else YORI_BIN, else the latest release's) into
# install_dir (~/.local/bin), each atomically; and restart the daemon onto
# that `yori`, keeping every terminal. A running app is never stopped: it
# says to quit and reopen. `just install --force` installs an older build
# or another protocol generation too. A trial install (another
# install_dir, YORI_HOME or HOME) must move every folder, none a real one,
# or nothing is written. `just install --real`: The folders given are
# your real setup, not a trial install: install there even outside the
# defaults (a relative or empty folder is still refused).
# Install the app and its yori, and restart the daemon onto it.
install *flags: rustup
    YORI_APPS_DIR="{{ apps_dir }}" scripts/install.sh {{ flags }} "{{ install_dir }}"

# Say which texts each language pack lacks, and what in it can't be used.
languages: rustup
    cargo build --locked --workspace --bin yori-app-languages
    "${CARGO_TARGET_DIR:-target}/debug/yori-app-languages"

# Prepare a clean checkout with published Yori versions, leaving the diff for review.
prepare-release version packages="": rustup
    cargo build --locked --workspace --bin yori-release-prep
    "${CARGO_TARGET_DIR:-target}/debug/yori-release-prep" {{quote(version)}} {{ if packages == "" { "" } else { quote(packages) } }}
