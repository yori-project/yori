# Design T10h.9: Clean-account release check

Gate: [M10h](../gates/M10h.md) (Q6, Q7) · Status: **Built**

## Goal

Prove every release's actual packaged files (`.dmg`, `.deb`, `.rpm`, `.zip`) on
fresh accounts with `PATH=/usr/bin:/bin`, no Node.js, no `~/.local/bin`, and no
pre-existing agent settings before the draft release is published. Any failure
keeps the release a draft.

## Platforms (parallel, 15-minute budget)

| Job | Runner | Artifact | What is verified |
|---|---|---|---|
| `macos-arm64` | `macos-15` | `Yori-macos-aarch64.dmg` | Mount + install `Yori.app`, Gatekeeper assessment, quarantine attribute check while `yori` unpacks bundled `yori-browser-tools-macos-aarch64.tar.zst`, `yori setup-agents`, stand-in MCP client speaking JSON-RPC with no Node.js |
| `ubuntu-x86_64` | `ubuntu-24.04` | `yori_*_amd64.deb` | `apt-get install -y` (with recommends), `/opt/yori-browser/yori-browser`, `/opt/yori-browser/expires_at`, `/etc/apparmor.d/yori-browser`, `canberra-gtk-play`, `yori browser tools` unpack from `/usr/lib/yori`, `yori setup-agents`, stand-in MCP client |
| `ubuntu-arm64` | `ubuntu-24.04-arm` | `yori_*_arm64.deb` | Same as `ubuntu-x86_64` on arm64 |
| `fedora-x86_64` | `ubuntu-24.04` (`fedora:41` container) | `yori-*.x86_64.rpm` | `dnf install -y`, `/opt/yori-browser/yori-browser`, `/opt/yori-browser/expires_at`, `yori browser tools` unpack from `/usr/lib/yori`, `yori setup-agents`, stand-in MCP client |
| `windows-x86_64` | `windows-latest` | `Yori-windows-x86_64.zip` | Extract zip into a clean directory with spaces, verify `Yori.exe --version`, `YoriBrowser.dll` beside `Yori.exe`, and licence notices |

## Stand-in MCP agent

Implemented with Python 3 standard library only (zero Node.js, zero third-party
packages):

1. Starts in a clean `HOME` with `PATH=/usr/bin:/bin`, confirming `node` and
   `npx` are not on `PATH`.
2. Creates an empty known-agent settings folder (`$HOME/.claude`)
   and runs `yori setup-agents`.
3. Reads the real settings file written by `yori setup-agents`
   (`$HOME/.claude.json`) and verifies the `SessionStart` hook in
   `$HOME/.claude/settings.json` and instructions in `$HOME/.claude/CLAUDE.md`,
   extracting the exact `command` and `args` configured for `yori-browser`.
4. Launches that exact command with `PATH=/usr/bin:/bin`, sends an MCP
   `initialize` JSON-RPC request over stdio, and verifies a valid JSON-RPC
   `result` response with `serverInfo` and `capabilities`.

## Skipped platforms (Q7)

If a runner platform is unavailable, the owner may re-run via
`workflow_dispatch` with `skip_platforms` (comma-separated list of platform
names). Skipped platforms are printed in the job summary so they are recorded
verbatim in the release notes before publishing.
