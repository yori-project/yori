<div align="center">

<a href="https://yori-project.github.io">
  <img src="crates/app/assets/icons/yori.svg" width="80" height="80" alt="Yori" />
</a>

<h1>Yori</h1>

<p><strong>Terminals that never die — one fast, remote-first workspace for your terminals, AI agents, browser, files, and remote desktops.</strong></p>

<p>
  <a href="https://github.com/yori-project/yori/releases/latest"><strong>Download Latest</strong></a> ·
  <a href="https://yori-project.github.io">Interactive Demo &amp; Website</a> ·
  <a href="docs/README.md">Docs</a> ·
  <a href="https://github.com/yori-project/yori-daemon">Daemon &amp; CLI</a> ·
  <a href="https://github.com/yori-project/yori-relay">Self-Hosted Relay</a>
</p>

<p>
  <a href="https://github.com/yori-project/yori/releases/latest"><img src="https://img.shields.io/github/v/release/yori-project/yori?style=flat-square&color=F2A93B&labelColor=161719" alt="Latest release" /></a>
  <img src="https://img.shields.io/badge/macOS-Apple%20Silicon-161719?style=flat-square&logo=apple&logoColor=F2F2EF" alt="macOS Apple Silicon" />
  <img src="https://img.shields.io/badge/Linux-.deb%20%7C%20.rpm-161719?style=flat-square&logo=linux&logoColor=F2F2EF" alt="Linux .deb and .rpm" />
  <img src="https://img.shields.io/badge/Windows-x86__64-161719?style=flat-square&logo=windows&logoColor=F2F2EF" alt="Windows x86_64" />
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-4CC38A?style=flat-square&labelColor=161719" alt="MIT or Apache-2.0" /></a>
</p>

<br />

<a href="https://yori-project.github.io">
  <img src="https://yori-project.github.io/og-image.png" width="840" alt="Yori workspace showing persistent terminals, AI coding agents, live port previews, and multi-machine sidebar" />
</a>

</div>

---

Close your laptop, switch Wi-Fi, quit the app, or run an update — **every shell, dev server, and AI coding agent keeps running right where you left it.** Open Yori on another machine and pick up mid-sentence.

No `tmux` gymnastics. No fragile SSH tunnels. No cloud account. Free and open source.

---

## Why developers switch to Yori

### ⚡ Terminals that outlive everything
Quit Yori, lose Wi-Fi on a train, or upgrade Yori itself — nothing drops. Your long-running builds, dev servers, and coding sessions keep going quietly in the background until you come back.

### 🌍 Built remote-first — with instant typing predictions
Put local panes right next to your Linux dev boxes and GPU servers. Yori predicts keystrokes locally so remote terminals feel instant even on high-latency hotel or train Wi-Fi (while automatically staying off for passwords). It connects directly at sub-millisecond speed on your LAN, and seamlessly switches to the nearest end-to-end encrypted relay when you travel — no VPN or firewall rules required.

### 🤖 Made for AI coding agents
Running Claude Code, Codex, Gemini CLI, OpenCode, Aider, Copilot CLI, Goose, or Antigravity? Press **Set up** once when Yori opens and your installed agents are wired into Yori's terminals and built-in browser with no Node.js required. Yori watches your agents across every machine and shows you at a glance who is **Working**, **Needs you**, or **Finished** — with desktop/audio alerts when an agent waits for approval, plus conversation resume and handover.

### 🌐 Built-in Chromium browser &amp; one-click port previews
Preview web apps, read docs, and debug UIs without leaving your workspace on macOS, Linux, and Windows. Spin up a dev server on any remote machine and it appears automatically as a clickable chip in your pane bar — one click opens it over an encrypted tunnel right inside Yori's sandboxed Chromium browser (with tabs and agent page inspection) or in your local browser. No more typing `ssh -L`.

### 🖥️ Frameless remote desktop viewer
Need a GUI on a remote machine? Open a frameless, low-latency remote desktop right inside a Yori pane alongside your terminals via optional [TailRemote](https://github.com/LewisOrton/tailremote) integration over Tailscale — everything in one window.

### 📁 Edit files, review Git diffs &amp; clean up worktrees
Browse project trees, edit code with multi-cursor, preview Markdown, inspect unified or side-by-side Git diffs, stage hunks, and manage Git worktrees — on your local machine or a remote server, without switching windows.

### 👥 Pair in the same terminal, live
Share any session in seconds with a 6-digit confirmation code. Everyone sees the live terminal at native speed, one person drives at a time with one-click handover, and built-in end-to-end encrypted chat sits right beside your panes.

### 🎙️ Microphone pass-through to any machine
Route your local microphone straight to any paired machine in one click. Dictate prompts or talk directly to voice-enabled coding agents and tools running anywhere — as if they were on the machine in front of you.

### 🚀 Native speed, built for focus
Written in Rust with GPU rendering — instant launch, sharp text, smooth scrolling, and zero Electron bloat. Jump anywhere with `⌘K`, save reusable Snippets and Quick Actions, and work in **English** or **Japanese**.

### 🧩 Panel extensions — *coming very soon*
Native, sandboxed productivity panels — like private **Notes &amp; Kanban** and **Checklists** — living right beside your terminals with permissions off by default. Follow progress or plan your own plugin in [`yori-project/plugins`](https://github.com/yori-project/plugins).

---

## Get Yori

Download a signed release from **[GitHub Releases](https://github.com/yori-project/yori/releases/latest)** or try the **[interactive demo](https://yori-project.github.io)** first:

| Platform | Download | How to install |
| :--- | :--- | :--- |
| **macOS** *(Apple Silicon)* | `Yori-macos-aarch64.dmg` | Open the DMG and drag **Yori** to Applications |
| **Debian / Ubuntu** *(x86_64 &amp; ARM64)* | `Yori-linux-amd64.deb` / `arm64.deb` | `sudo apt install ./Yori-linux-*.deb` |
| **Fedora / RHEL / openSUSE** | `Yori-linux-x86_64.rpm` / `aarch64.rpm` | `sudo dnf install ./Yori-linux-*.rpm` |
| **Windows** *(x86_64, for Linux servers)* | `Yori-windows-x86_64.zip` | Unzip and launch `Yori.exe` — connects directly to your Linux servers |

### Pair a remote Linux machine in 10 seconds

Already have SSH access to a server? Install and pair it in one command:

```sh
yori connect user@your-server
```

No SSH or VPN? Run `yori pair --anywhere` on the remote machine and confirm the 6-digit code on both screens. Update all of your paired machines anytime from **Settings → Machines** with zero downtime.

---

## Private &amp; zero-trust by design

- **No accounts, ever.** Machines trust each other directly using device keys.
- **End-to-end encrypted.** Even when traffic goes through a relay, the relay only sees encrypted packets — it can never read terminal output, inject keystrokes, or grant access. You can also [self-host your own relay](https://github.com/yori-project/yori-relay) in two Docker commands.
- **Transparent privacy.** Released builds send one anonymous daily count (random install/machine IDs, session count, OS, and Yori version — never terminal contents, filenames, or commands). You can turn it off in one click under **Settings → General → Anonymous usage reports**. Read the full [privacy policy](docs/PRIVACY.md).

---

## The Yori project

| Repository | What it is |
| :--- | :--- |
| **`yori`** *(this repo)* | The native desktop app for macOS, Linux, and Windows |
| [**`yori-daemon`**](https://github.com/yori-project/yori-daemon) | The lightweight per-machine daemon, CLI (`yori`), and Rust crates |
| [**`yori-relay`**](https://github.com/yori-project/yori-relay) | Zero-knowledge relay server (public or self-hosted) |
| [**`plugins`**](https://github.com/yori-project/plugins) | Extension directory and review catalogue for Yori panels |

---

<details>
<summary><strong>Build from source &amp; developer guide</strong></summary>

### Prerequisites

The Rust toolchain is pinned in [`rust-toolchain.toml`](rust-toolchain.toml) (fetched automatically by `rustup`). `yori-vt` fetches Ghostty's source and the pinned Zig compiler automatically during build.

On Linux, `yori-app` needs a display (X11 or Wayland) and Vulkan (or Mesa's software Vulkan, `mesa-vulkan-drivers`). Fonts (JetBrains Mono, Manrope, and IBM Plex Sans) are bundled; CJK and colour emoji fall back to system fonts (e.g. `fonts-noto-cjk`, `fonts-noto-color-emoji`).

Install the pinned developer tools:

```sh
cargo install --locked cargo-deny@0.20.2 cargo-nextest@0.9.151 just@1.45.0
# Optional (faster rebuilds and cache cleanup):
cargo install --locked sccache cargo-sweep@0.8.0
```

### Run an isolated local build

`yori-app` uses `YORI_HOME`, `YORI_APP_HOME`, and `YORI_CONFIG_HOME` for daemon, app state, and settings. Test locally without touching your real terminals:

```sh
s=$(mktemp -d /tmp/yori-XXXX)
YORI_HOME=$s/home YORI_APP_HOME=$s/app YORI_CONFIG_HOME=$s/cfg cargo run --bin yori-app
```

`just install` installs a release build (`~/Applications/Yori.app` on macOS, `~/.local/bin/yori-app` on Linux) and restarts the daemon in place without dropping running terminals.

### Common recipes (`just` lists all)

```sh
just build          # debug build
just test           # unit and integration tests
just quick          # fmt, clippy and tests for crates changed since main
just check          # full PR gate: fmt, clippy, tests, cargo-deny, crate reachability
just scenarios      # end-to-end app scenarios in scratch homes
just app-smoke      # GUI smoke checks on an isolated X11/Wayland display (`just app-smoke both`)
```

Start with [docs/README.md](docs/README.md) for product specs, architecture, [testing](docs/engineering/testing.md), [app testing](docs/engineering/app-testing.md), [scenarios](docs/engineering/scenarios.md), and [releases](docs/engineering/releases.md). Automated coding agents should start with [AGENTS.md](AGENTS.md).

</details>

---

## Community, Security &amp; Licence

- **Contribute:** See our [contributing guide](https://github.com/yori-project/.github/blob/main/CONTRIBUTING.md) or open an issue/discussion.
- **Security:** Please report vulnerabilities privately per our [security policy](https://github.com/yori-project/.github/blob/main/SECURITY.md) — never in a public issue.
- **Licence:** Dual-licensed under `MIT OR Apache-2.0` ([LICENSE-MIT](LICENSE-MIT) / [LICENSE-APACHE](LICENSE-APACHE)). Third-party notices are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
