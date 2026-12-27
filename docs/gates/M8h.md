# Gate M8h: Frameless Remote Desktop panel (TailRemote)

Status: **Locked** (2026-12-27)
Owner sign-off: owner, 2026-12-27

See [../stage-gates.md](../stage-gates.md) for how gates work and
[M8g](M8g.md) for the Browser panel foundation this builds on.

## Goal

View and interact with a connected machine's real desktop inside a
frameless, built-in `yori-app` panel (as its own tab or split beside a
terminal), powered by the user's own installed
[TailRemote](https://github.com/LewisOrton/tailremote) host over
Tailscale without linking or bundling any AGPL code.

## In scope

- **T8h.1** Optional TailRemote probe & lifecycle control
  (`crates/app/src/model/browser/tailremote.rs`,
  `crates/app/src/model/workspace/browser/remote_desktop.rs`,
  `crates/app/src/bridge/browser.rs`):
  - Probes owned, reachable machines via `Exec` (`tailremote status`)
    and starts a stopped host on explicit user click (`tailremote start`),
    with generation tracking and bounded timeouts.
  - Strict HTTPS-only viewer URL validation; never synthesises or fakes a
    desktop session (displays whatever desktop TailRemote streams, or
    TailRemote's own "no active display" / setup instructions).
  - Clean teardown on pane close, status regression, machine removal, or
    trust revocation (`Reach::NotTrusted`), plus helper-crash recovery.
- **T8h.2** Frameless Remote Desktop UI & entrypoints
  (`crates/app/src/ui/browser_remote_ui.rs`, `ui/sidebar/machine_row.rs`,
  `ui/panebar/`):
  - Built-in Quick Action (`panel:remote-desktop`) placed by default on
    `Surface::Machine` (opens or focuses a standalone Remote Desktop tab
    on owned online remote machines) and `Surface::PaneBar` (splits
    Remote Desktop beside the active terminal on owned remote machines),
    fully customisable/removable from **Settings → Quick actions**.
  - Slim frameless header (no URL bar or Back/Forward; shows machine
    name, status dot, Reconnect, Open in browser, Close) and clear setup
    cards for Checking / Starting / Not installed (user-confirmed visible
    terminal installer verifying upstream SHA-256 + macOS signature, plus
    direct link to the upstream TailRemote GitHub repo) / Stopped (Start
    button) / Needs setup / Failed.
  - Ephemeral and device-local: never persisted to `layout.json` or
    shared with other session members.
- **T8h.3** Proxy isolation, origin lock, keyboard & pointer fidelity
  (`crates/app/src/model/browser/proxy.rs`, `ui/browser_host.rs`,
  `ui/browser_keycodes.rs`, `ui/browser_keys.rs`, `ui/browser_input.rs`,
  `tools/yori-browser/`):
  - Dedicated `personal_proxy` vs `agent_proxy` isolation so Agent
    browsers can never reach allowlisted Remote Desktop endpoints.
  - Post-DNS Tailscale-only enforcement (`100.64.0.0/10` and
    `fd7a:115c:a1e0::/48`) on HTTPS `CONNECT` only; live tunnels closed
    immediately when the last pane for a host closes.
  - CEF helper enforces `locked_origin` across initial load, navigations,
    and popups.
  - Full physical keycode mapping (`native_key_code` for macOS Carbon
    `kVK_*` and Linux X11 `evdev + 8`, macOS non-printing Cocoa char
    codes, lock flags, focus/blur release of held keys and buttons,
    multi-button pointer drag).
  - `⌘B` / `Ctrl+Shift+B` bound to **New browser tab** (`tab.new-browser`),
    moving `sidebar.toggle` to `⌘⇧B` / `Ctrl+Shift+Alt+B`; removed the
    hover path mark from sidebar machine rows.

## Explicitly out

- Linking, vendoring, or bundling TailRemote (AGPL-3.0) or shipping a
  custom screen-capture / WebRTC server.
- Faking a headless desktop compositor when the machine has no active
  desktop session.
- Tunneling TailRemote media over `yori-relay` (Tailscale-only for now).

## Questions

### Q1. Integration boundary and licensing

- **Proposal:** Keep TailRemote strictly across an external process +
  HTTPS boundary (`Exec` of the user's installed `tailremote` binary,
  displaying its web viewer in Yori's embedded Browser panel) and link to
  upstream `https://github.com/LewisOrton/tailremote`.
- **Owner's answer:** Locked (2026-12-27); `D39` records the decision.

### Q2. Built-in panel vs external plugin

- **Proposal:** Build into `yori-app` as a frameless Remote Desktop mode
  of the embedded Browser panel (own tab from sidebar, split beside a
  terminal from the pane bar).
- **Owner's answer:** Locked (2026-12-27).

### Q3. Headless machines with no active desktop

- **Proposal:** Never fake or spin up a headless desktop session; show
  whatever real desktop session TailRemote streams.
- **Owner's answer:** Locked (2026-12-27).

## Acceptance

- [x] Unit tests cover TailRemote status parsing (Linux + macOS,
      stopped, needs-setup, non-zero exit, truncated stdout, non-HTTPS
      rejection), probe generation ordering, proxy isolation (personal vs
      agent, Tailscale-only post-DNS, revocation), multi-pane allowlist
      ref-counting, helper exit recovery, and keycode/modifier encoding.
- [x] Workspace checks (`cargo fmt`, `cargo test --locked`, `clippy -D warnings`,
      `yori-app-languages --check`, `just app-rules`) pass cleanly.
- [x] Live macOS Apple Silicon verification of TailRemote WebRTC desktop
      streaming, split/tab modes, and keyboard/mouse input.

## Open during build

| # | Question | Options and recommendation | Built meanwhile | Raised by / date | Owner's answer |
|---|---|---|---|---|---|

## Changes to locked answers

| Q | Was | Now | Date | Why |
|---|---|---|---|---|
