# Gate M9e: Windows app for Linux servers

Status: **Locked** (2026-12-14)
Owner sign-off: Owner, 2026-12-14 (locked)

See [../stage-gates.md](../stage-gates.md) for how gates work.

## Goal

A developer on Windows (`x86_64`) downloads and launches `Yori` (`yori-app.exe`), pairs it with their Linux servers (via mDNS nearby, `y1:` pairing code, pasted device key, invite code, or a copyable/launchable PowerShell SSH bootstrap command), and works in every Linux terminal, split pane, agent status view, file tree, git diff/stage/discard view, port forward, and encrypted session chat natively on Windows — with no local Windows daemon or WSL setup required.

This milestone builds on the daemon repository's M9e published client crates (Windows-portable `yori-vt`, `yori-proto`, `yori-net`, `yori-client`, and `yori-client`'s daemonless home, which owns `device.key`, `trust.json`, pairing, and local loopback port forwards in-process using the same on-disk format as `yori daemon`).

## In scope

- Roadmap tasks (to be added to `docs/roadmap.md` on lock):
  - **T9e.4 Remote-only workspace mode in `yori-app`**: support running against `yori-client`'s daemonless home (no local daemon, no "This machine" local-terminal row in the sidebar, Add a machine flow working directly against the daemonless home, local-only actions cleanly hidden/adapted, plus copyable/external PowerShell SSH server-bootstrap flow).
  - **T9e.5 Windows platform backends in `yori-app`**: native Windows implementations for each isolated platform module — clipboard, Caps/Num Lock state, link opener, config file watcher, window chrome, paths, bell sound, desktop notifications (or staged per Q4), and gating Unix-only automation/install helpers cleanly.
  - **T9e.6 Windows CI build and release packaging**: `windows-latest` (`x86_64-pc-windows-msvc`) build job, executable icon/subsystem metadata (`windows_subsystem = "windows"`), and packaged artifact in `.github/workflows/release.yml` (and release-checksum integration per Q6).

## Explicitly out

- **Local Windows terminals / local Windows `yori daemon`** (ConPTY, Job Objects, local Windows file/git views): deferred to a later Windows daemon milestone. When that milestone ships, the app switches to talking to the local Windows daemon over the exact same `YORI_HOME` (`device.key` and `trust.json`), keeping every paired Linux server.
- **Full Windows input-matrix QA (IME edge cases, every international keyboard layout)** and **Echo (system speech synthesis on Windows)**: Windows uses the shared `Ctrl+Shift` keymap (`linux.toml`) and winit's standard keyboard/IME events in M9e; the full Windows input-matrix test suite remains tracked under M9.
- **Windows ARM64 (`aarch64-pc-windows-msvc`)**: focus on `x86_64-pc-windows-msvc` first; ARM64 follows once x86_64 is verified.
- **In-app self-update on Windows**: deferred until Windows installer/update flow is settled (or scoped in Q6).

## Questions

Number every question. Don't delete answered ones.

### Q1. How does Windows `yori-app` run without a local daemon?

- **Proposal:** on Windows (and in tests/scenarios exercising remote-only mode on Linux), `yori-app` opens `yori-client`'s **daemonless home** directly instead of spawning/connecting to a local `yori daemon`. The sidebar omits the "This machine" row and shows the person's paired Linux servers (and shared sessions), with "Add a machine" always reachable — including an empty-state welcome prompt when no Linux servers are paired yet. Everything on remote Linux servers (terminals, splits, agents, files, git diff/stage/discard, port forwards, live sharing, session chat, remote server updates) works identically to macOS and Linux.
- **Alternatives:** A) Keep a greyed-out "This machine (unavailable on Windows)" row in the sidebar (adds clutter and dead actions for something intentionally unsupported in M9e).
- **Owner's answer:** as proposed: daemonless home in `yori-client`, hide "This machine", show empty-state Add a machine prompt when no servers are paired (2026-12-14).
- **Proven by:** S-165 (app launched in remote-only mode with no local daemon shows empty-state Add a machine prompt, pairs with a Linux daemon, opens terminals, views files/git, and forwards a port).

### Q2. Adding a Linux server on Windows (SSH bootstrap without a local PTY)

- **Proposal:** all native in-app pairing flows work directly inside Add a machine: **mDNS nearby**, **`y1:` pairing code**, **paste device key + address**, and **join by invite code**. For **SSH bootstrap** (`user@your-server`), because interactive SSH often prompts for host keys, passphrases, or 2FA and Windows M9e has no local PTY pane yet:
  - Show the one-line bootstrap command (using Windows' built-in OpenSSH `ssh.exe` and this device's public key from `YORI_HOME/device.key`) with **Copy command** and **Open in PowerShell / Windows Terminal** buttons; once the Linux server is installed and trusts this device's key (or prints its `y1:` address), the user completes pairing in one click.
- **Alternatives:** A) Skip SSH bootstrap in Windows v1 and offer only `y1:` / mDNS / paste key / invite. B) Run non-interactive `ssh.exe` inside the app (breaks whenever SSH prompts for a password, passphrase, or unknown host key).
- **Owner's answer:** Native in-app flows plus copyable/external PowerShell SSH command for server bootstrap, as proposed (2026-12-14).
- **Proven by:** Unit tests for the generated PowerShell/OpenSSH command escaping (safe against shell metacharacters in host/user/key) and manual Windows demo against a Linux server.

### Q3. Default Windows paths (`YORI_HOME`, `YORI_APP_HOME`, `YORI_CONFIG_HOME`)

- **Proposal:**
  - `YORI_HOME`: `%LOCALAPPDATA%\Yori\home` (fallback `%USERPROFILE%\.yori` if `LOCALAPPDATA` unset) — keeps private key (`device.key`) and `trust.json` in the user's non-roaming local app-data folder with per-user NTFS ACLs.
  - `YORI_APP_HOME`: `%LOCALAPPDATA%\Yori\state` (`layout.json`, caches).
  - `YORI_CONFIG_HOME`: `%APPDATA%\Yori` (`settings.toml`, `keys.toml`, `themes\`), so user config lives in the standard Windows roaming config folder (and can be overridden by env vars just like Linux/macOS).
- **Alternatives:** A) Put `YORI_HOME` at `%USERPROFILE%\.yori` to mirror `~/.yori` on Linux/macOS (familiar to CLI users, easier to find when a future `yori.exe` CLI ships, and `%USERPROFILE%` also has per-user NTFS ACLs). B) Put all three under `%LOCALAPPDATA%\Yori`.
- **Owner's answer:** as proposed (`%LOCALAPPDATA%\Yori\home`, `%LOCALAPPDATA%\Yori\state`, `%APPDATA%\Yori`) (2026-12-14).
- **Proven by:** Unit tests in `paths.rs` verifying defaults and env-var overrides on Windows.

### Q4. Windows platform backends (minimal vs full native set in M9e)

- **Proposal:** implement clean native Win32 backends for every user-facing feature that matters daily, using `windows-sys` (MIT/Apache-2.0, pinned exactly per D11):
  - **Clipboard** (`ui/clipboard.rs`): Win32 `OpenClipboard` / `GetClipboardData(CF_UNICODETEXT)` / `SetClipboardData` on a dedicated worker thread, enforcing `MAX_PASTE` and `READ_TIMEOUT`.
  - **Locks** (`ui/locks.rs`): `GetKeyState(VK_CAPITAL)` and `GetKeyState(VK_NUMLOCK)`.
  - **Link opener** (`ui/link_opener.rs`): `ShellExecuteW` (`open`) directly — no `cmd.exe` shell invocation, safe against URL metacharacters.
  - **Config watcher** (`ui/config/watch.rs`): `ReadDirectoryChangesW` on `YORI_CONFIG_HOME` with an event handle for clean shutdown (mirrors the `inotify`/`kqueue` + wake-pipe design).
  - **Window chrome** (`ui/platform.rs`): native Win32 title bar / decorations (standard Windows UX; dark-mode title bar attribute `DWMWA_USE_IMMERSIVE_DARK_MODE` when using dark theme).
  - **Bell sound** (`ui/sound.rs`): `MessageBeep(MB_OK)` (non-blocking, zero extra dependencies).
  - **Desktop notifications** (`ui/notify.rs`): clean no-op with single log line in M9e (pane rings, sidebar badges, and bell sound still alert on agent state), OR native Windows Toast notifications via `windows` WinRT crate (adds WinRT build overhead and requires Start Menu shortcut/AUMID for reliable clicks). **Recommended for M9e:** no-op notification backend initially (or WinRT Toast once installer/AUMID exists).
  - **Echo (speech)**: unavailable (`echo_available = false`), same as Linux.
- **Alternatives:** A) Include WinRT Toast notifications in M9e (requires MSI/Start Menu shortcut with AppUserModelID for click-to-focus to work reliably on Windows). B) Use `arboard` / `notify` third-party crates instead of `windows-sys` (brings larger transitive dependency trees; direct `windows-sys` matches how Linux/macOS backends use `x11rb`/`objc2` directly).
- **Owner's answer:** as proposed: native Win32 backends via `windows-sys` with no-op desktop notifications in M9e (2026-12-14).
- **Proven by:** `cargo test --locked` on `windows-latest` + manual smoke check on Windows (copy/paste, Caps/Num Lock, clicking a forwarded port link, editing `settings.toml` live, bell sound).

### Q5. Windows build target, subsystem, and binary metadata

- **Proposal:**
  - Target: `x86_64-pc-windows-msvc` (standard Windows ABI; links `ghostty-vt.lib` statically and uses system UCRT/DirectX 12/Vulkan with no extra runtime DLLs needed).
  - Subsystem: `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]` so launching `Yori.exe` in release mode doesn't pop up an empty console window (while debug builds keep console stderr logs; `--version` attaches to parent console if present, or release check verifies version cleanly).
  - Embed app icon (`.ico` generated from `crates/app/assets/icons/yori.svg`) and version resource via a Windows resource in `build.rs`.
- **Alternatives:** A) Always keep console subsystem (ugly black terminal window behind the GUI app). B) Target `x86_64-pc-windows-gnu` (avoids MSVC, but worse native Windows debugging/DX12 ecosystem).
- **Owner's answer:** as proposed (2026-12-14).
- **Proven by:** `windows-latest` release build produces `Yori.exe` that launches cleanly with its icon and no stray console window, and `Yori.exe --version` outputs `yori-app <version> (<commit>)`.

### Q6. Packaging, signing, and release pipeline integration

- **Proposal:** two-step rollout (or straight into `release.yml` — choose):
  - **Artifact format:** `Yori-windows-x86_64.zip` (portable `Yori.exe` + licence notices, zero installer friction for early testing) AND/OR a WiX `.msi` installer (`Yori-windows-x86_64.msi`) installing into `%LOCALAPPDATA%\Programs\Yori` with a Start Menu shortcut.
  - **Signing:** signed in `SHA256SUMS.minisig` with Yori's minisign release key immediately. Windows Authenticode signing optional via `release` environment secrets (mirroring how Apple notarization secrets work today: sign when configured, warn and continue unsigned when unset).
  - **Pipeline rollout:**
    - **Option 1 (Recommended):** add the `windows` build job to `.github/workflows/release.yml` right away so every `v*` release produces `Yori-windows-x86_64.zip` (included in `SHA256SUMS` / `SHA256SUMS.minisig`, updating the draft check from 9 files to 10; `yori-release::JOINT` stays unchanged so older `yori update` clients keep working seamlessly).
    - **Option 2:** start with a standalone `windows-build.yml` workflow uploading CI artifacts until tested on a real Windows machine, then fold into `release.yml`.
- **Alternatives:** See Option 1 vs Option 2 above, and `.zip` vs `.msi` vs both.
- **Owner's answer:** Option 1 as proposed: `Yori-windows-x86_64.zip` built on `windows-latest` in `release.yml`, signed in `SHA256SUMS.minisig` (Authenticode optional via secrets) (2026-12-14).
- **Proven by:** Successful `windows-latest` workflow run producing the packaged artifact and verifying `Yori.exe --version` and `SHA256SUMS` check.

### Q7. Remote-only mode testability on Linux (`just check` / `just scenarios`)

- **Proposal:** keep the remote-only workspace mode (daemonless home, hidden "This machine", empty-state prompt, pairing & forwards) selectable via an option/env hook in tests so **Linux `just scenarios` tests the exact same remote-only code path** against real Linux daemons on every PR — not just Windows CI. Only the thin Win32 OS shims are Windows-only.
- **Alternatives:** A) Compile remote-only mode only under `#[cfg(windows)]` (impossible to run end-to-end scenarios against real Linux daemons on Linux dev machines).
- **Owner's answer:** as proposed (2026-12-14).
- **Proven by:** S-165 passing in `just scenarios` on Linux (and `cargo test` on `windows-latest`).

## Acceptance

The stage is done when all of these hold:

- [x] Gate locked by owner; roadmap updated in `docs/roadmap.md`
- [ ] Daemon repository's M9e crates published on crates.io and adopted in `Cargo.toml`
- [ ] `just check` passes on Linux (including `cargo deny` for `windows-sys` / any Windows-target crates)
- [ ] `cargo build --release --locked` and unit tests pass on `windows-latest` (`x86_64-pc-windows-msvc`)
- [ ] Scenario S-165 (remote-only mode against a real Linux daemon) passes (`--json` report attached)
- [ ] Docs updated: `docs/roadmap.md`, `docs/engineering/releases.md`, `README.md`
- [ ] Owner demo on Windows: launch `Yori.exe`, pair with a Linux server (direct and/or via relay), open split terminal panes, copy/paste, inspect git diff, and click a port chip to open a forwarded Linux dev server in the Windows browser

## Open during build

Questions found while building. Each one blocks the work that depends on it.
The recommendation is the right option, never the built one
([../stage-gates.md](../stage-gates.md), "What a good recommendation
looks like"); what was built while waiting goes in its own column.

| # | Question | Options and recommendation | Built meanwhile | Raised by / date | Owner's answer |
|---|---|---|---|---|---|

## Changes to locked answers

| Q | Was | Now | Date | Why |
|---|---|---|---|---|
