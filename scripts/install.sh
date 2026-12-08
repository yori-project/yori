#!/usr/bin/env bash
# Build the app in release mode and install it for this user with the
# `yori` it runs beside it, restarting the daemon onto that `yori` without
# ending any terminal (`just install`).
#
#   scripts/install.sh [--force] [--real] [DIR]     DIR defaults to ~/.local/bin
#
# No tests run here: `just check` runs them, before merging.
#
# The `yori` is the one YORI_INSTALL_FROM names, else the one YORI_BIN
# names, else the latest release's (or the one YORI_DAEMON_RELEASE
# names), fetched and checked by the scenario runner (`yori-app-scenario
# fetch yori`). YORI_INSTALL_APP_FROM=<binary> installs that app instead of
# building one (`yori-app-install` beside it does the installing). With
# YORI_INSTALL_FROM and no YORI_INSTALL_APP_FROM, only yori is installed.
# The app's smoke check `install` and its install tests give both, with a
# scratch HOME and DIR.
#
# 0. Before anything is written, each program checks its own folders,
#    both before stopping, so one run names everything to set. A trial
#    install (HOME other than your home in the user database, DIR other
#    than ~/.local/bin, or YORI_HOME other than ~/.yori) must name its
#    folders as absolute ones, none at or inside a real default folder
#    (compared by what they are, links followed), nor the real home or a
#    folder holding it, nor a folder holding HOME. The app's
#    (`yori-app-install check`): YORI_APP_HOME, and XDG_DATA_HOME on Linux
#    or YORI_APPS_DIR on macOS, and YORI_CONFIG_HOME when given. The yori
#    being installed (`yori check-install`, in scripts/install-yori.sh's
#    `places`): YORI_HOME and DIR. A relative folder is always refused.
#    --real, passed to both: The folders given are your real setup, not a
#    trial install: install there even outside the defaults (a relative
#    or empty folder is still refused).
# 1. Before anything is replaced, the running daemon is asked whether it
#    would hand over to the `yori` (`yori restart --check`, in
#    scripts/install-yori.sh's `check`, as steps 3 and 4 are its
#    `install`). Saved state only moves forward: an older build, or one
#    of another holder protocol generation, is refused, and nothing is
#    installed, unless --force.
# 2. The app (`yori-app-install app`): on Linux its icons and launcher
#    (`yori.desktop`, starting it with YORI_APP_YORI set to DIR/yori) go in
#    $XDG_DATA_HOME (else ~/.local/share), then the binary in DIR beside
#    yori, last; on macOS `Yori.app` (YORI_APP_YORI in its LSEnvironment)
#    goes in $YORI_APPS_DIR (else ~/Applications), made and signed ad hoc
#    beside the old one, then swapped in with one rename. A running app is
#    never stopped: it keeps running from the old binary or bundle.
# 3. yori: written beside the old binary and renamed over it.
# 4. `yori restart`: the daemon hands over, and attached clients, the app
#    among them, reconnect by themselves. It prints what happened.
# 5. If the app is running (its automation socket, in $YORI_APP_HOME or the
#    app's own default, answers), it says "quit and reopen Yori to use the
#    new build"; the app's sidebar footer says the same.
set -euo pipefail

force=""
real=""
while [ "${1:-}" = --force ] || [ "${1:-}" = --real ]; do
    case "$1" in
        --force) force=--force ;;
        --real) real=--real ;;
    esac
    shift
done
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
dir="${1:-${YORI_INSTALL_DIR:-$HOME/.local/bin}}"
target_dir="${CARGO_TARGET_DIR:-$repo/target}"

app="${YORI_INSTALL_APP_FROM:-}"
if [ -z "$app" ] && [ -z "${YORI_INSTALL_FROM:-}" ]; then
    echo "building the app (release)"
    (cd "$repo" && cargo build --release --locked -p yori-app)
    app="$target_dir/release/yori-app"
fi
yori="${YORI_INSTALL_FROM:-${YORI_BIN:-}}"
if [ -z "$yori" ]; then
    (cd "$repo" && cargo build --quiet --locked --workspace --bin yori-app-scenario)
    yori="$("$target_dir/debug/yori-app-scenario" fetch yori)"
fi

helper=""
if [ -n "$app" ]; then
    helper="$(dirname "$app")/yori-app-install"
    # `--version` opens no window.
    if [ ! -f "$app" ] || [ ! -x "$app" ] || ! "$app" --version >/dev/null 2>&1; then
        echo "not installed: $app is missing or isn't a working yori-app binary" >&2
        exit 1
    fi
    if [ ! -x "$helper" ]; then
        echo "not installed: $helper, which installs the app, is missing" >&2
        exit 1
    fi
fi

# Before anything is written, both checks, so one run names everything a
# trial must set: the app's folders by the app, yori's by the yori being
# installed. Then the running daemon is asked whether it would hand over.
refused=0
if [ -n "$app" ]; then
    "$helper" check "$dir" $real || refused=1
fi
"$repo/scripts/install-yori.sh" places "$yori" "$dir" $real || refused=1
if [ "$refused" != 0 ]; then
    exit 1
fi
"$repo/scripts/install-yori.sh" check "$yori" "$dir" $force $real

# The app first: if it can't be installed, nothing is replaced.
if [ -n "$app" ]; then
    mkdir -p "$dir"
    "$helper" app "$app" "$dir" $real
fi

restarted=0
"$repo/scripts/install-yori.sh" install "$yori" "$dir" $force $real || restarted=$?

# Never stopped: the person quits and reopens it when they're ready.
if [ -n "$app" ] && "$helper" running "$dir" $real; then
    echo "quit and reopen Yori to use the new build"
fi
exit "$restarted"
