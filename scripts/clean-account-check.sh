#!/usr/bin/env bash
# Clean-account release verification for macOS and Linux (T10h.9, Q6).
# Must run under a clean OS user account (so HOME matches the user database
# for release-build guard::real() checks) with PATH=/usr/bin:/bin and no Node.js.
#
# Usage: scripts/clean-account-check.sh <macos|debian|fedora> <yori-bin> [app-bundle]
set -euo pipefail

if [ "$#" -lt 2 ]; then
    echo "usage: $0 <macos|debian|fedora> <yori-bin> [app-bundle]" >&2
    exit 2
fi

platform="$1"
yori_bin="$2"
app_bundle="${3:-}"

# Keep HOME at the account's real home and leave YORI_* unset so the release
# build's real-home guard treats this clean CI account as a real install.
unset YORI_HOME YORI_CONFIG_HOME YORI_APP_HOME
export PATH="/usr/bin:/bin"

# 1. Confirm Node.js / npx are absent on the clean PATH.
if command -v node >/dev/null 2>&1 || command -v npx >/dev/null 2>&1; then
    echo "::error::clean PATH unexpectedly contains node or npx" >&2
    exit 1
fi

# 2. Verify installed yori runs.
echo "==> Checking yori --version"
"$yori_bin" --version

# 3. Platform-specific package checks.
case "$platform" in
    macos)
        if [ -n "$app_bundle" ] && [ -d "$app_bundle" ]; then
            echo "==> Checking bundled browser-tools inside $app_bundle"
            test -f "$app_bundle/Contents/Resources/yori-browser-tools-macos-aarch64.tar.zst"
            # Verify quarantine does not block yori from unpacking bundled tools.
            xattr -w com.apple.quarantine "0081;00000000;Safari;" "$app_bundle" 2>/dev/null || true
        fi
        ;;
    debian|fedora)
        echo "==> Checking Linux packaged browser runtime and desktop hooks"
        test -x /opt/yori-browser/yori-browser
        test -f /opt/yori-browser/libcef.so
        test -f /opt/yori-browser/expires_at
        test -f /etc/apparmor.d/yori-browser
        if [ "$platform" = "debian" ]; then
            command -v canberra-gtk-play >/dev/null 2>&1 || {
                echo "::error::canberra-gtk-play missing (gnome-session-canberra recommend not installed)" >&2
                exit 1
            }
        fi
        ;;
    *)
        echo "unknown platform: $platform" >&2
        exit 2
        ;;
esac

# 4. Verify bundled browser tools unpack without Node.js or network and pass integrity check.
echo "==> Checking yori browser tools --get (bundled, offline)"
"$yori_bin" browser tools --get
status_json="$("$yori_bin" browser tools --json)"
echo "$status_json"
/usr/bin/python3 - "$status_json" <<'PY'
import json, sys
d = json.loads(sys.argv[1])
if d.get("status") != "ready":
    raise SystemExit(f"expected browser tools status=ready, got: {d}")
PY

# 5. Plant a clean agent settings folder and run yori setup-agents.
echo "==> Checking yori setup-agents plan and apply"
mkdir -p "$HOME/.claude"
"$yori_bin" setup-agents --dry-run
"$yori_bin" setup-agents
test -f "$HOME/.claude.json"
test -f "$HOME/.claude/settings.json"
test -f "$HOME/.claude/CLAUDE.md"
grep -q "remember-chat" "$HOME/.claude/settings.json"

# 6. Verify real bundled MCP server starts and answers tools/list inside a live
#    Yori terminal with PATH=/usr/bin:/bin (zero Node.js, not serve_unavailable).
echo "==> Running stand-in MCP agent inside a Yori terminal against written ~/.claude.json"
trap '"$yori_bin" stop >/dev/null 2>&1 || true' EXIT
cat > "$HOME/mcp-probe.py" <<'PY'
import json, os, subprocess, sys

cfg_path, out_path = sys.argv[1], sys.argv[2]
with open(cfg_path, "r", encoding="utf-8") as f:
    cfg = json.load(f)

entry = cfg.get("mcpServers", {}).get("yori-browser")
if not entry:
    raise SystemExit(f"~/.claude.json missing yori-browser entry: {cfg}")

cmd = [entry["command"], *entry.get("args", [])]
env = {
    "HOME": os.environ["HOME"],
    "PATH": "/usr/bin:/bin",
    "YORI_TERMINAL_TOKEN": os.environ.get("YORI_TERMINAL_TOKEN", ""),
}
proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, text=True)
assert proc.stdin and proc.stdout

def send(obj):
    proc.stdin.write(json.dumps(obj) + "\n")
    proc.stdin.flush()

send({
    "jsonrpc": "2.0",
    "id": 1,
    "method": "initialize",
    "params": {
        "protocolVersion": "2024-11-05",
        "capabilities": {},
        "clientInfo": {"name": "yori-clean-check", "version": "1.0"},
    },
})
init_reply = json.loads(proc.stdout.readline())
send({"jsonrpc": "2.0", "method": "notifications/initialized"})
send({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}})
tools_reply = json.loads(proc.stdout.readline())
proc.terminate()
try:
    proc.wait(timeout=5)
except subprocess.TimeoutExpired:
    proc.kill()

with open(out_path, "w", encoding="utf-8") as f:
    json.dump({"init": init_reply, "tools": tools_reply}, f)
PY
"$yori_bin" new --name clean-check -- /usr/bin/python3 "$HOME/mcp-probe.py" "$HOME/.claude.json" "$HOME/mcp-result.json"

for _ in $(seq 1 30); do
    [ -f "$HOME/mcp-result.json" ] && break
    sleep 0.5
done
test -f "$HOME/mcp-result.json"
/usr/bin/python3 - "$HOME/mcp-result.json" <<'PY'
import json, sys
data = json.load(open(sys.argv[1], "r", encoding="utf-8"))
init_res = data.get("init", {}).get("result", {})
if "instructions" in init_res:
    raise SystemExit(f"MCP server ran in unavailable fallback mode: {init_res}")
tools = data.get("tools", {}).get("result", {}).get("tools", [])
if not tools:
    raise SystemExit(f"MCP tools/list returned zero browser tools: {data}")
print(f"Stand-in MCP verified {len(tools)} real browser tools without Node.js!")
PY

echo "==> Clean-account check passed on $platform"
