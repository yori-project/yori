#!/usr/bin/env bash
# The app's smoke checks (docs/engineering/testing.md), on a
# display server of their own, never the one you're looking at:
#
#   scripts/app-smoke.sh [x11|wayland|both] [runs] [check...]
#
# On Linux it starts Xvfb (x11, the default) or three headless sways
# (wayland: one for each check that runs at once, each with a scratch
# runtime folder of its own), runs crates/app/tests/smoke.rs's ignored
# checks `runs` times in a row (default 1), and stops the servers. `just
# app-smoke` runs it in the capped scope. On macOS the app's windows open in
# the logged-in session, so no server is started.
#
# `both` (Linux only) runs the x11 and the wayland run at the same time,
# each this script in a capped scope of its own, with its own display
# servers, runtime folder and test process. Each one's lines are prefixed
# `[x11] ` or `[wayland] ` (its JSON result lines, which name their
# backend, aren't); it fails if either does, and says which. The two share
# only a folder of locks (`YORI_SMOKE_SHARED`), so a check that runs alone
# (`idle`) has the whole host: no check of either backend beside it.
set -euo pipefail

backend="${1:-x11}"
runs="${2:-1}"
shift $(($# < 2 ? $# : 2))
checks=("$@")

case "$backend" in x11 | wayland | both) ;; *)
    echo "app-smoke: the backend is x11, wayland or both, not $backend" >&2
    exit 2
    ;;
esac

# The smoke checks' binary and the app it opens, as `just check`'s test
# build built them (the whole workspace's features, only this test): built
# again only where the code changed since (docs/engineering/testing.md,
# "One build").
cargo test --locked --quiet --workspace --test smoke --no-run

if [ "$backend" = both ]; then
    if [ "$(uname -s)" != Linux ]; then
        echo "app-smoke: both backends at once is for Linux; here the windows open in the logged-in session: just app-smoke" >&2
        exit 2
    fi
    here="$(cd "$(dirname "$0")" && pwd)"
    shared="$(mktemp -d /tmp/yori-smoke-XXXXXX)"
    chmod 700 "$shared"
    trap 'rm -rf "$shared"' EXIT
    export YORI_SMOKE_SHARED="$shared"
    started=$SECONDS
    pids=()
    for b in x11 wayland; do
        # Its lines prefixed as they come; its JSON result lines as they are.
        (
            # A job in the background of a script ignores SIGINT and SIGQUIT,
            # and passes that on to everything it runs; a shell can't catch
            # a signal it started with ignored (so the `notifications`
            # check's `notify-send` stand-in, withdrawn by SIGINT, never
            # was). As they are for one backend's run:
            trap - INT QUIT
            "$here/capped.sh" "$here/app-smoke.sh" "$b" "$runs" ${checks[@]+"${checks[@]}"} 2>&1 |
                sed -u "/^{\"run\": /!s/^/[$b] /"
        ) &
        pids+=($!)
    done
    failed=()
    if ! wait "${pids[0]}"; then failed+=(x11); fi
    if ! wait "${pids[1]}"; then failed+=(wayland); fi
    took=$((SECONDS - started))
    if [ ${#failed[@]} -gt 0 ]; then
        echo "app-smoke: both backends at once, ${took} s: ${failed[0]}${failed[1]:+ and ${failed[1]}} failed" >&2
        exit 1
    fi
    echo "app-smoke: both backends at once, ${took} s: x11 and wayland passed $runs of $runs runs"
    exit 0
fi

runtime=""
servers=()
cleanup() {
    # (Spelled so the Mac's bash 3.2 takes an empty list under `set -u`.)
    for server in ${servers[@]+"${servers[@]}"}; do
        kill "$server" 2>/dev/null || true
    done
    for server in ${servers[@]+"${servers[@]}"}; do
        wait "$server" 2>/dev/null || true
    done
    if [ -n "$runtime" ]; then rm -rf "$runtime"; fi
}
trap cleanup EXIT

if [ "$(uname -s)" = Linux ]; then
    # Only the servers this run starts, never one from the environment
    # (the person's own, or another run's).
    unset DISPLAY WAYLAND_DISPLAY YORI_SMOKE_DISPLAY YORI_SMOKE_WAYLAND YORI_SMOKE_RUNTIME
    runtime="$(mktemp -d /tmp/yori-smoke-XXXXXX)"
    chmod 700 "$runtime"
    if [ "$backend" = x11 ]; then
        command -v Xvfb >/dev/null || { echo "app-smoke: Xvfb isn't installed (apt install xvfb)" >&2; exit 1; }
        Xvfb -displayfd 3 -screen 0 1920x1280x24 -nolisten tcp 3>"$runtime/display" 2>"$runtime/server.log" &
        server=$!
        servers+=("$server")
        # Up to 90 s: it says its display only once it has started, which a
        # busy machine (a build linking, a disk under load, another
        # builder's tests) can hold up for a long while. Ended sooner if it
        # exits.
        for _ in $(seq 1800); do
            [ -s "$runtime/display" ] && break
            kill -0 "$server" 2>/dev/null || break
            sleep 0.05
        done
        [ -s "$runtime/display" ] || { echo "app-smoke: Xvfb didn't start:" >&2; cat "$runtime/server.log" >&2; exit 1; }
        export YORI_SMOKE_DISPLAY=":$(cat "$runtime/display")"
        echo "app-smoke: X11 on Xvfb $YORI_SMOKE_DISPLAY"
    else
        command -v sway >/dev/null || { echo "app-smoke: sway isn't installed (apt install sway)" >&2; exit 1; }
        cat >"$runtime/sway.conf" <<'EOF'
xwayland disable
output HEADLESS-1 resolution 1920x1280
for_window [app_id="yori"] floating enable
default_border none
EOF
        # One compositor for each check that runs at once (the tests'
        # --test-threads, below): sway places every window in the middle,
        # and a covered window draws nothing, so each check
        # has a screen, a keyboard and a clipboard of its own, in a runtime
        # folder of its own, `$runtime/<slot>`.
        slots=3
        for slot in $(seq 0 $((slots - 1))); do
            mkdir -m 700 "$runtime/$slot"
            XDG_RUNTIME_DIR="$runtime/$slot" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman \
                sway -c "$runtime/sway.conf" >"$runtime/$slot/server.log" 2>&1 &
            servers+=($!)
        done
        sockets=()
        for slot in $(seq 0 $((slots - 1))); do
            dir="$runtime/$slot"
            server="${servers[$slot]}"
            socket=""
            ipc=""
            # Up to 90 s, as for Xvfb (and about that for all three, which
            # started together): until it has made both its Wayland socket
            # and its control socket (the checks find the app's window
            # through the second), which it makes one after the other.
            for _ in $(seq 1800); do
                socket="$(cd "$dir" && ls wayland-[0-9] 2>/dev/null | head -1 || true)"
                ipc="$(cd "$dir" && ls sway-ipc.* 2>/dev/null | head -1 || true)"
                [ -n "$socket" ] && [ -n "$ipc" ] && break
                kill -0 "$server" 2>/dev/null || break
                sleep 0.05
            done
            [ -n "$socket" ] && [ -n "$ipc" ] || { echo "app-smoke: sway $slot didn't start:" >&2; tail -20 "$dir/server.log" >&2; exit 1; }
            sockets+=("$socket")
        done
        # Each slot's Wayland display, in slot order; its runtime folder
        # is `$YORI_SMOKE_RUNTIME/<slot>`.
        export YORI_SMOKE_WAYLAND="${sockets[*]}" YORI_SMOKE_RUNTIME="$runtime"
        echo "app-smoke: Wayland on $slots headless sways (${sockets[*]}), one for each check at once"
    fi
fi

passed=0
for run in $(seq "$runs"); do
    if cargo test --locked --quiet --workspace --test smoke -- --ignored --test-threads=3 "${checks[@]}"; then
        passed=$((passed + 1))
        echo "{\"run\": $run, \"backend\": \"$backend\", \"passed\": true}"
    else
        echo "{\"run\": $run, \"backend\": \"$backend\", \"passed\": false}"
        echo "app-smoke: run $run of $runs failed ($passed passed before it)" >&2
        exit 1
    fi
done
echo "app-smoke: $passed of $runs runs passed ($backend)"
