<div align="center">

<a href="https://yori-project.github.io">
  <img src="crates/app/assets/icons/yori.svg" width="76" height="76" alt="Yori" />
</a>

<h1>Yori</h1>

<p><strong>Native multi-machine terminal workspace for developers and AI coding agents.</strong></p>

<p>
  <a href="https://yori-project.github.io">Website</a> ·
  <a href="https://github.com/yori-project/yori/releases/latest">Download</a> ·
  <a href="docs/README.md">Documentation</a> ·
  <a href="https://github.com/yori-project/yori-daemon">Daemon &amp; CLI</a> ·
  <a href="https://github.com/yori-project/yori-relay">Relay</a>
</p>

<p>
  <a href="https://github.com/yori-project/yori/releases/latest"><img src="https://img.shields.io/github/v/release/yori-project/yori?style=flat-square&color=F2A93B&labelColor=161719" alt="Latest release" /></a>
  <img src="https://img.shields.io/badge/macOS-Apple%20Silicon-161719?style=flat-square&logo=apple&logoColor=F2F2EF" alt="macOS Apple Silicon" />
  <img src="https://img.shields.io/badge/Linux-X11%20%2F%20Wayland-161719?style=flat-square&logo=linux&logoColor=F2F2EF" alt="Linux X11 and Wayland" />
  <img src="https://img.shields.io/badge/Windows-x86__64%20(Linux%20servers)-161719?style=flat-square&logo=windows&logoColor=F2F2EF" alt="Windows x86_64 for Linux servers" />
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20wgpu%20%2B%20libghostty--vt-D7F25A?style=flat-square&labelColor=161719" alt="Built with Rust, wgpu, and libghostty-vt" />
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-4CC38A?style=flat-square&labelColor=161719" alt="MIT or Apache-2.0" /></a>
</p>

</div>

---

Yori runs terminals that keep going on every machine you own and lets people work in them together. Close the app and every shell, server, and coding agent keeps running. Open it on another machine and everything is right where you left it.

This repository is the **desktop app** (`yori-app`): the GPU-rendered workspace, sidebar, tabs, split panes, file tree, git diff/stage/discard view, port forwarding chips, live sharing UI, and agent catalog. The per-machine daemon &amp; CLI live in [`yori-daemon`](https://github.com/yori-project/yori-daemon) and the zero-knowledge QUIC relay lives in [`yori-relay`](https://github.com/yori-project/yori-relay).

## Highlights

- **Terminals that outlive everything** — Programs run in holders owned by each machine's `yori daemon`. Quit the app, switch Wi-Fi, or upgrade `yori` in place without losing a single running process or scrollback buffer.
- **Built for AI coding agents** — Recognizes Claude Code, Codex, Gemini CLI, Antigravity, OpenCode, Aider, Copilot CLI, Goose, and more out of the box. Tracks *Working*, *Needs you*, and *Finished* states with subtle pane rings, sidebar grouping, audio/desktop alerts, and conversation resume.
- **Every machine in one window** — Work across your Mac and remote Linux dev boxes side by side. Connects directly over QUIC when reachable, or automatically selects the lowest-latency public relay (Tokyo &amp; London) — or your own self-hosted relay.
- **One-click port forwarding** — Dev servers listening inside any remote terminal appear as clickable chips in the pane bar (with internal agent-harness ports filtered out automatically) and open straight in your local browser over an isolated QUIC stream.
- **Live multiplayer &amp; E2E encrypted** — Share any session with a six-digit confirmation code. One person drives each terminal while others watch live, with explicit handover, per-session E2E chat, and end-to-end TLS between device keys. No cloud account required.
- **Files &amp; Git built in** — Inspect project trees, review inline diffs, stage/unstage hunks or files, and discard changes on local or remote machines without leaving your workspace.
- **Native performance** — Written in Rust with `wgpu` GPU rendering and `libghostty-vt` terminal emulation (full 24-bit colour, ligature-ready rendering, wide characters, emoji, and bundled JetBrains Mono, Manrope, and IBM Plex Sans).

## Download &amp; Install

Every release is published with SHA-256 checksums signed by Yori's minisign release key at **[GitHub Releases](https://github.com/yori-project/yori/releases/latest)**:

- **macOS (Apple Silicon):** Download `Yori-macos-aarch64.dmg` from the latest release and drag `Yori.app` into `/Applications` (includes `yori-app` and `yori`; see [releases](docs/engineering/releases.md) for checksum verification).
- **Linux desktop (Debian/Ubuntu &amp; Fedora/RHEL/openSUSE):** Download the `.deb` (`Yori-linux-amd64.deb` / `Yori-linux-arm64.deb`) or `.rpm` (`Yori-linux-x86_64.rpm` / `Yori-linux-aarch64.rpm`) package from the latest release and install it with `sudo apt install ./Yori-linux-*.deb` or `sudo dnf install ./Yori-linux-*.rpm` (installs both `yori-app` and `yori`, plus the desktop launcher and icons).
- **Windows (x86_64, connecting to Linux servers):** Download `Yori-windows-x86_64.zip` from the latest release, unzip it, and launch `Yori.exe`. Connects directly to your remote Linux Yori servers over QUIC or relay (pair via LAN discovery, `y1:` pairing code, pasted device key, or SSH bootstrap command — no local Windows daemon required).
- **Linux servers (paired from your Mac or Linux desktop):** Once `yori` is installed locally, install and pair any SSH-reachable Linux machine (`x86_64` or `aarch64`) in one step:
  ```sh
  yori connect user@your-server
  ```
- **Updates:** Update your Mac and every paired server directly from **Settings → Machines** (with signed verification and zero-downtime in-place daemon hand-over).

## Privacy

On each day you use it, the released app sends one anonymous report: a random ID for the app, one for each machine you own, how many sessions each has and, from 0.1.31, which system (macOS, Linux or Windows) and Yori version the app and each machine run. Turn it off in **Settings → General → Anonymous usage reports**. The [privacy policy](docs/PRIVACY.md) says what is sent, why, and how long it is kept.

## Running from Source

On Linux, `yori-app` needs a display (X11 or Wayland) and Vulkan (on a machine without a GPU, Mesa's software Vulkan, `mesa-vulkan-drivers`). Fonts (JetBrains Mono, Manrope, and IBM Plex Sans) are bundled; fallback glyphs such as CJK and colour emoji come from system fonts (e.g. `fonts-noto-cjk`, `fonts-noto-color-emoji`).

`yori-app` starts the daemon of `YORI_HOME` if none runs, looking for `yori` in `YORI_BIN`, `~/.local/bin`, then your login shell's `PATH`. State lives in `YORI_APP_HOME` and settings in `YORI_CONFIG_HOME`. To test a local build without touching your real terminals, isolate all three in a scratch directory:

```sh
s=$(mktemp -d /tmp/yori-XXXX)
YORI_HOME=$s/home YORI_APP_HOME=$s/app YORI_CONFIG_HOME=$s/cfg cargo run --bin yori-app
```

`just install` installs a release build for real (`~/Applications/Yori.app` on macOS, `~/.local/bin/yori-app` with a desktop launcher on Linux) and restarts the daemon in place without stopping a running app window until you quit and reopen it.

## Building &amp; Checking

The Rust toolchain is pinned in [`rust-toolchain.toml`](rust-toolchain.toml) (fetched automatically by `rustup`). `yori-vt` fetches Ghostty's source and the pinned Zig compiler itself during build.

Install the pinned developer tools:

```sh
cargo install --locked cargo-deny@0.20.2 cargo-nextest@0.9.151 just@1.45.0
# Optional (faster rebuilds and cache cleanup):
cargo install --locked sccache cargo-sweep@0.8.0
```

Common recipes (`just` alone lists them all):

```sh
just build          # debug build
just test           # unit and integration tests
just quick          # fmt, clippy and tests for crates changed since main
just check          # full PR gate: fmt, clippy, tests, cargo-deny, crate reachability
just scenarios      # end-to-end app scenarios in scratch homes
just app-smoke      # GUI smoke checks on an isolated X11/Wayland display (`just app-smoke both`)
```

See [testing](docs/engineering/testing.md), [testing the app](docs/engineering/app-testing.md), and [scenarios](docs/engineering/scenarios.md) for details.

## Architecture &amp; Docs

Yori is split cleanly across three standalone repositories:

| Repo | Responsibility |
| :--- | :--- |
| **`yori`** *(this repo)* | Native desktop app (`yori-app`), built strictly on published daemon crates (`yori-client`, `yori-proto`, `yori-vt`) |
| [**`yori-daemon`**](https://github.com/yori-project/yori-daemon) | Per-machine daemon, terminal holders, `yori` CLI, and published protocol/client/VT crates |
| [**`yori-relay`**](https://github.com/yori-project/yori-relay) | Zero-knowledge QUIC relay server and `yori-relay-protocol` crate |

Start with [docs/README.md](docs/README.md) for product vocabulary, requirements, architecture, agent integration, roadmap, decisions, and engineering standards. Automated coding agents should start with [AGENTS.md](AGENTS.md).

## Security &amp; Contributing

See the project [contributing guide](https://github.com/yori-project/.github/blob/main/CONTRIBUTING.md) and [security policy](https://github.com/yori-project/.github/blob/main/SECURITY.md). Please report security vulnerabilities privately — never in a public issue.

## Licence

Dual-licensed under `MIT OR Apache-2.0`, at your choice: [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE). Third-party notices (`libghostty-vt`, bundled fonts) are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
