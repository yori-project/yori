# Design T8g.1–T8g.3: Embedded Browser Panel & Agent CDP Control

Gate: [M8g](../gates/M8g.md) · Status: **Implemented** (2026-12-27)

## Promises

1. **Zero bloat when unused.** `yori-app` links no browser engine. Its
   Cargo graph stays strictly permissive (`deny.toml`). No browser
   process starts until the user opens a Browser or Preview pane.
2. **First-class layout without breaking sessions or older releases.**
   Browser panes live in tabs or splits beside terminals via a
   device-local placement overlay in `rebuild()`. Daemon `Structure` and
   solo `CNode` are untouched; `layout.json` writes a top-level
   `"browsers"` array with `required: []` so older builds preserve it and
   keep every terminal visible.
3. **True `wgpu` compositing.** Each Browser pane renders its frame as an
   `Item::Surface` texture inside its rounded pane card. Menus, `⌘K`,
   popovers, tooltips and dialogs draw cleanly on top, and `shot` captures
   browser panes identically.
4. **Origin-faithful, host-isolated previews.** Preview panes route
   through an app-local HTTP + WebSocket proxy so `http://localhost:<p>`
   keeps its original `Host` and `Origin` even when `yori forward` remaps
   to another local port, while blocking unrelated host loopback, RFC1918
   LAN, Tailscale CGNAT, link-local and cloud metadata IPs post-DNS.
5. **Strict containment.** Only `http`, `https` and `about:blank` are
   navigable (`file:`, `chrome:`, `devtools:` and external schemes are
   refused). Preview uses ephemeral per-machine storage; Browser uses a
   separate Yori-only profile under `YORI_APP_HOME/browser-profile/`.
   No Yori JavaScript bridge is exposed.

## State and messages

### Protocol (`crates/app/src/model/browser/protocol.rs`)

Line-delimited UTF-8 JSON over stdin/stdout between `yori-app` and
`YoriBrowser`, plus BGRA8888 frame transfer over POSIX shared memory:

- **Host → Helper (`HostMsg`):** `Create { id, url, width, height, scale, profile }`,
  `Navigate { id, url }`, `Reload { id }`, `Back { id }`, `Forward { id }`,
  `Resize { id, width, height, scale }`, `Focus { id, focused }`,
  `MouseMove`, `MouseButton`, `MouseWheel`, `Key`, `Edit { id, command }`,
  `ImeCommit { id, text }`, `Close { id }`, `Quit`.
- **Helper → Host (`HelperMsg`):** `Ready { version }`,
  `Frame { id, width, height, shm, seq }`,
  `State { id, url, title, loading, back, forward }`,
  `Closed { id }`, `Error { id, message }`.

`FakeEngine` implements the same contract in-process so unit tests run
offline with zero CEF download.

### Agent CDP bridge (`yori-daemon` + `crates/app/src/bridge/cdp.rs`)

- **Dual-helper isolation:** `BrowserHost` spawns two separate
  `YoriBrowser` OS processes: the persistent personal `Browse` helper
  (`remote_debugging_port = 0` always) and an on-demand `Agent`/`Preview`
  helper (`agent-profile`, wiped before launch, `--yori-cdp-port=<ephemeral>`).
- **Authenticated tunnel:** `yori browser open | status | cdp | mcp`
  routes through `yori-daemon`'s per-session loopback CDP listener
  (`127.0.0.1:<port>`) over Yori's QUIC/`yori-relay` connection to the
  attached Owner `yori-app`, gated by inline **Allow / Deny** consent
  and instant **`Stop`** teardown.
- **Pre-configured agent MCP:** `yori setup-agents` (and the app's setup
  screen) wires `yori-browser` (`yori browser mcp`, backed by the pinned,
  signed `yori-browser-tools` package — zero system Node.js or `npx` required)
  into installed agents' settings.
- **Cross-platform delivery & trust (Gate M10h):**
  - **macOS & Windows:** downloaded on demand when a browser pane opens or an
    agent request is allowed (never on **Deny**), verified against a
    release-signed `browser-manifest.toml` (minisign + monotonic `sequence` +
    exact size + SHA-256). Windows runs `YoriBrowser.dll` via CEF's
    `bootstrap.exe` inside a kill-on-close Job Object with user-only named
    shared-memory frame sections ([T10h.7](browser-windows.md),
    [T10h.8](browser-signed.md)).
  - **Linux:** helper, Chromium, `/opt/yori-browser/expires_at`, and the
    AppArmor profile ship inside the `.deb` and `.rpm` packages
    ([T10h.6](browser-linux.md)).
  - **Uniform expiry:** all three platforms warn at `expires_at` and block
    public hosts 14 days later while keeping `localhost` previews working.

### App model (`crates/app/src/model/browser/`)

- `BrowserId(u64)`: stable per browser placement (`#00000000000000f1` in
  `layout.json`), mapped to an app-local `PaneId` in `rebuild()`.
- `BrowserMode`: `Browse` (editable URL bar, saved Yori profile),
  `Preview { machine, remote_port, local_port, path }` (origin pill,
  ephemeral per-machine profile, locked to `http://localhost:<remote_port>`),
  `Agent { machine, session }` (isolated ephemeral profile for consented
  agent CDP sessions), or `RemoteDesktop { machine, status }` (frameless
  viewer for an owned remote machine's installed
  [TailRemote](https://github.com/LewisOrton/tailremote) host — zero AGPL
  code linked or bundled; discovered/started via Yori `Exec`, allowlisted
  per-`(host, port)` in `BrowserProxy` while open, never persisted or
  exposed to agents).
- `BrowserPlacement`: `Tab { place: Option<Place> }` or
  `Beside { anchor: PaneId, axis: Axis, ratio: f32 }`.
- `BrowserPane`: mode, current/draft URL, address-bar editing state,
  title, loading, navigation history flags, runtime state (`NotInstalled`,
  `Installing`, `Starting`, `Ready`, `Error`), proxy port, latest frame
  size/seq.

### Persistence (`layout.json`)

Top-level optional `browsers: Vec<SavedBrowser>` (`skip_serializing_if = "Vec::is_empty"`).
Preview saves `machine`, `port`, and `path`; Browser saves `url` with its
query string and fragment stripped.

## Transitions and failure

- **Open new Browser tab (`⌘B` or `+` menu → Browser):** allocates a `BrowserId`
  with `Placement::Tab` in the active session group (or loose at strip
  end), starts helper if installed else shows the Install Runtime card.
- **Split Browser into session (pane bar globe icon next to Split):**
  allocates a `BrowserId` with `Placement::Beside { anchor: pane, axis: Right, ratio: 0.5 }`.
- **Preview detected port:** local machine opens `Preview` directly;
  remote owned machine requests `ForwardsEffect::Open` and opens `Preview`
  through the app-side proxy once answered (ignoring stale replies if the
  pane closed or another preview replaced it).
- **Anchor terminal closes:** `BrowserPlacement::Beside` re-anchors to
  its sibling pane, or promotes to `Placement::Tab` if the tab had no
  other panes.
- **Divider drag:** dividers owned by a Browser split carry their
  `BrowserId` and update that placement's `ratio` directly without
  mutating the terminal session tree.
- **Helper crash / missing runtime:** terminals are unaffected; the
  Browser pane transitions to `RuntimeState::Error` / `NotInstalled` with
  a one-click Retry or Install action.
- **Overlay / focus:** clicking the address bar edits the URL (`Enter`
  navigates, `Esc` cancels); clicking the viewport focuses the page and
  forwards mouse/wheel/keys/IME while Yori shortcuts (`⌘K`, `⌘B`, `⌘W`,
  `⌘[`, `⌘]`, `⌘D`) remain handled by Yori.

## Verification

- Unit tests for `overlay_browsers`, anchor removal promotion, browser
  divider ratio updates, `layout.json` round-trip and `0.1.1` golden
  compatibility, URL scheme filter, app-side HTTP+WebSocket proxy, and
  `yori-browser-protocol` fake engine.
- `just check` green across the workspace (including `cargo deny` and
  `app-reaches-its-allowlist`).
- Live Apple Silicon verification via `yori-mac-publish` + `yori-bump`.
