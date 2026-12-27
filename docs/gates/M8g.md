# Gate M8g: Browser panel

Status: **Locked** (2026-12-27)
Owner sign-off: owner, 2026-12-27

See [../stage-gates.md](../stage-gates.md) for how gates work and
[M8g-0](M8g-0.md) for the preceding spike report.

## Goal

Open an optional, built-in Chromium browser as a first-class tab or split
pane beside terminals in `yori-app` (on macOS, Linux X11/Wayland and
Windows), preview local or forwarded remote dev servers through an
app-side proxy with isolated storage, and prepare a clean, non-raw-CDP
typed DevTools path for Phase 4 cross-machine agent access.

## In scope

- **T8g.1** Browser wire protocol (`crates/app/src/model/browser/protocol.rs`)
  with a deterministic fake engine for tests/smoke checks and an
  out-of-process CEF 156 Extended Stable helper (`tools/yori-browser/`)
  painting BGRA frames into `wgpu::Texture` surfaces via POSIX SHM.
- **T8g.2** Human Browser Panel in `yori-app`:
  - First-class Browser pane overlaid into tabs and splits without
    changing daemon `Structure` or solo `CNode` (`"browsers"` at the top
    level of `layout.json`, `required: []`).
  - Entrypoints: tab strip `+` dropdown (`Browser`, opens a new tab),
    pane bar browser icon beside Split (splits a Browser pane into the
    active session), and explicit `Preview` beside detected ports (port
    chip click keeps opening the system browser).
  - Chrome: Back, Forward, Reload, URL bar (or Preview/Agent origin pill),
    Open in browser, Close; `Item::Surface` rendered inside the pane
    card below menus and overlays; full pointer drag selection,
    multi-click, native frame edit shortcuts (`⌘A/C/X/V/Z`), and IME.
  - App-side HTTP + WebSocket proxy preserving `localhost:<remote_port>`
    for remapped `yori forward` ports and blocking unrelated host
    loopback/LAN/CGNAT/link-local addresses post-DNS.
  - Profiles: ephemeral per-machine Preview profile; separate saved
    Yori-only Browser profile; schemes limited to `http`/`https`/`about:blank`;
    no Yori JS bridge.
- **T8g.3** *(Phase 4, paired daemon branch)* Cross-machine agent browser
  control (`yori browser open | status | cdp | mcp`) over the existing
  QUIC/`yori-relay` connection:
  - Dual-helper OS-process isolation: personal `Browse` helper always
    runs with `remote_debugging_port = 0`; a dedicated `Agent/Preview`
    helper spawns on demand with a wiped `agent-profile` and loopback
    `--yori-cdp-port=<ephemeral>`.
  - Solo sessions only, per-pane inline **Allow / Deny** consent, live
    `● Agent driving` badge + instant **`Stop`** teardown.
  - Per-session loopback CDP HTTP+WebSocket bridge (`127.0.0.1:<port>`)
    plugging directly into `chrome-devtools-mcp` (and Playwright/CDP),
    pre-configured per session for Claude Code and Codex in `catalog.toml`.

## Explicitly out

- Linking CEF into `yori-app` or exposing CDP on the personal `Browse` helper.
- `--no-sandbox` in any shipped path.
- Proprietary MP4 H.264/AAC codec bundling (stock CEF codecs only,
  stated in UI).
- TailRemote integration (deferred until Browser Panel is stable).

## Questions

### Q1. Browser engine and runtime distribution

- **Proposal:** Out-of-process CEF Extended Stable helper (`yori-browser`)
  rendering off-screen into a `wgpu::Texture`, downloaded and verified on
  demand (minisign + SHA-256) on macOS/Windows and via system `.deb`/`.rpm`
  under `/opt` with an AppArmor profile on Linux.
- **Owner's answer:** Locked (2026-12-27); D11 exception (`D37`) approved
  for this separate helper and automated Extended Stable security updates
  approved (warn at expiry, block public sites 14 days later, keep local
  previews working).

### Q2. Modes and placement

- **Proposal:** First-class Browser pane that can live as its own tab or
  split inside an existing session, opened from `+` tab dropdown (new
  tab), pane bar browser icon beside Split (split into session), and
  explicit `Preview` beside detected ports.
- **Owner's answer:** Locked (2026-12-27).

### Q3. Persistence and shared sessions

- **Proposal:** Keep Browser panes device-local at the top level of
  `layout.json` (`"browsers"`, `required: []`) and overlay them in
  `rebuild()` so older releases keep terminals intact and shared sessions
  never leak URLs. Preview restores port + path; Browser restores URL
  without query string.
- **Owner's answer:** Locked (2026-12-27).

### Q4. Security, proxy and future agent boundaries

- **Proposal:** App-side HTTP + WebSocket proxy for origin fidelity and
  post-DNS host/LAN isolation; zero Yori JS bridge; Preview ephemeral per
  machine; Browser profile isolated from system browsers. In Phase 4,
  agents use typed actions only (never raw CDP), solo sessions only,
  never the signed-in profile, and `app.sock` cannot grant or inspect
  browser panes in release builds.
- **Owner's answer:** Locked (2026-12-27); `D38` records device-owned
  browser authority.

## Acceptance

- [x] Design reviewed in [../designs/browser-panel.md](../designs/browser-panel.md)
- [x] Workspace lint, tests, `cargo deny`, and crate allowlist pass cleanly
- [x] Unit tests cover overlay placement, divider resize, `layout.json` round-trip/back-compat, proxy origin rewrite + SSRF blocking, URL scheme filtering, fake engine, agent consent/isolation, CDP tunneling, and browser input/shortcuts
- [x] macOS Apple Silicon build verified live (human browsing, drag selection, `⌘A/C/X/V/Z`, and cross-machine Claude Code browsing via `yori-browser` MCP)

## Open during build

| # | Question | Options and recommendation | Built meanwhile | Raised by / date | Owner's answer |
|---|---|---|---|---|---|

## Changes to locked answers

| Q | Was | Now | Date | Why |
|---|---|---|---|---|
| Q4 | Custom 12-tool typed agent MCP without CDP | Process-isolated loopback CDP tunnel (`Agent` helper only; personal `Browse` helper always `remote_debugging_port = 0`) driving official `chrome-devtools-mcp` | 2026-12-27 | Owner requested full Chrome DevTools MCP surface without maintaining a custom subset while preserving full OS-process isolation from the signed-in profile |
| Q4 | Proxy blocks all loopback, LAN, and Tailscale/CGNAT addresses | Proxy allows localhost, LAN, and Tailscale addresses for collaborative agent/human dev while still remapping Preview ports and blocking link-local/cloud metadata (`169.254/16`, `fe80::/10`) and Yori's own internal loopback ports (proxy port and Agent CDP port) | 2026-12-27 | Owner noted collaborative agent/local dev is the primary purpose of the browser panel, so blocking localhost/LAN/Tailnet breaks core workflows |
