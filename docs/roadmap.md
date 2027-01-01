# Roadmap: the app

What is still to be built in the app, milestone by milestone. The
milestones already done stay in the project's history.
A task that changes more than one repository is in the roadmap of each:
the relay and the daemon keep their own.

## M5: The native app

### M5q: Sharing, changes and pins ([gate](gates/M5q.md), locked 2026-12-11)

The daemon's part (T5q.1 to T5q.3: the checked end and who ended or
removed a terminal, the client crate's git writes, a folder's "not there"
reason) is in its own roadmap; these tasks take it from its published
crates.

- **T5q.4 Closing a watched pane asks**: ⌘W, a tab's close and End
  terminal name who else is on it (your own other devices too) and end it
  for everyone only on confirm, through the daemon's checked end; the
  watchers are told who ended it. A window's close stays as it is.
- **T5q.5 The person card**: a click on an avatar shows the person's name,
  role and whether they're here; an owner changes a member's role or
  removes them from it.
- **T5q.6 The chat from the first join**: owner apps open a session's chat
  once its machine says it is shared; a member has the chat button from
  their join, saying "no chat yet" until it opens.
- **T5q.7 Stage all, Unstage all and Discard**: icon buttons on the
  changes view's list headings, file rows and hunks, and in the git menu;
  a discard asks first every time.
- **T5q.8 A pin's click shows its files**: under the pin, drawn as the
  folder tree; a second click hides them; pins in Jump anywhere; "missing"
  from the daemon's reason.

### M5s: Worktree cleanup ([gate](gates/M5s.md), locked 2026-12-19)

- **T5s.1 Worktree cleanup** Group compact rows by repository and let an
  owner review and remove multiple ready worktrees in one batch.
- **T5s.2 Worktree selection and order** Keep size order stable
  and let owners select any combination for review.

## M5t — Languages ([gate](gates/M5t.md), locked 2026-12-23)

- **T5t.1 Messages and the English pack**: the language pack format, the
  `language` setting, and a check that finds text no pack holds.
- **T5t.2 Every text from the pack**: the app's words move out of the code,
  one area at a time, and the English is tightened as it goes.
- **T5t.3 Japanese text**: font choice by language, line breaking (the
  Share dialog's footer breaks its own lines, for its link), and widths
  measured rather than counted.
- **T5t.4 The Japanese pack**: glossary, translation and a second pass
  that checks its meaning.
- **T5t.5 Adding and editing languages**
  ([design](designs/edit-language-file.md)): files in the config folder add a
  language or change a shipped one, with a guide.
- **T5t.6 Refusals in the app's words**: the daemon's reasons as values,
  worded by the app. Its part needs a gate in the daemon's repository.
## M5u — Snippets ([gate](gates/M5u.md), locked 2026-12-24; amended 2026-12-25)

- **T5u.1 Snippets** ([design](designs/snippets.md)) Keep a command under a
  name in `snippets.toml`, made from a pane's selection or in Settings, and
  run it in the focused terminal by picking it in Jump anywhere.
- **T5u.2 Snippet execution targets** ([design](designs/snippet-targets.md))
  Optional machine pin, target (`Focused pane`, `Shell`, or a catalog agent),
  and "Always open a new tab" switch, with honest Jump anywhere previews,
  interactive Shell tab starts, and verified CLI agent prompt starts.

## M5v — Customisable quick actions ([gate](gates/M5v.md), locked 2026-12-24)

- **T5v.1 Quick action model, `actions.toml` and icon loader** Define reusable
  quick actions once in `actions.toml` (snippets, agents, built-in panels,
  installed extensions and built-in commands), pre-bundled snippet glyphs and
  tints, and custom user SVG/PNG icons under `<config>/icons/actions/` using
  `model::icon` bounds.
- **T5v.2 Left-hand sidebar hover and Tabs `+` dropdown** Render Pin, Folder
  and File hover buttons from resolved surface lists with an inline cap and
  `···` overflow popover; add a grouped `QUICK ACTIONS` section, continuous
  `1–9` keys, unavailable dimming and `Customise quick actions…` to the `+`
  new-tab menu.
- **T5v.3 Pane bar action track** Place custom quick actions left of a 1 px
  hairline divider on the pane bar's action track, integrate into
  `model::panebar::DROP_ORDER` with a single `⚡` narrow-pane overflow
  trigger, active toggle state and D26 watching dimming.
- **T5v.4 Settings → Quick actions and Jump anywhere** Add the Quick actions
  section in Settings (surface switcher, live preview in a slice of a window,
  drag and drop, edits saved at once with undo, a panel with a snippet-only
  icon picker and automatic icons for agents, panels and extensions) and expose user quick actions in Jump anywhere (`⌘K`).
- **T5v.5 Quick action groups** Add flat 1-level quick action groups
  (`kind = "group"`), immediate hover-to-open vertical dropdowns with hover
  bridge and click-to-pin on pane bars and sidebar rows, hover/`→` flyout
  submenus inside `+` / `⚡` / `···`, groups open and dragged into in Settings, and member
  delete cleanup.

## M5w — Sidebar file context menu, drag-and-drop, rich viewer, and TUI file links ([gate](gates/M5w.md), locked 2026-12-27)

- **T5w.4 Sidebar right-click context menu & hidden-files relocation**
  ([design](designs/sidebar-and-rich-viewer.md)): move hidden-files toggle off
  the machine header row into the sidebar context menu, add row-tailored menus
  for machine/pin/folder/file rows, inline New file / New folder / Rename
  fields, and confirmed Delete backed by `"file-ops"`.
- **T5w.5 Raster image & SVG file viewer**: off-thread magic-byte image
  decoding (PNG, JPEG, WebP, GIF, BMP, ICO) and bounded `resvg` SVG rendering
  with GPU texture display, checkerboard transparency, Fit/zoom/pan, and
  SVG Preview/Source toggle.
- **T5w.6 Markdown preview in the file viewer**: CommonMark + GFM (`pulldown-cmark`)
  native GPU rendering with syntax-highlighted code blocks, tables, task
  lists, clickable links, and Preview/Source toggle synced with edits.
- **T5w.7 Sidebar drag-and-drop move & OS file drop**: drag files/folders
  within a machine's sidebar tree to move them via `RenamePath`; drag OS
  files onto the app area to view or onto the sidebar to copy/upload.
- **T5w.8 Clickable file paths in terminal panes (TUI)**: ⌘/Ctrl-click
  plain-text file paths (`:line[:col]`) and OSC 8 `file://` hyperlinks in
  terminals to open them in Yori's file editor beside the terminal.

## M5x — Layouts ([gate](gates/M5x.md), locked 2026-12-28)

The panel API follows, in a gate of its own: a layout says where things go
and how they look, and an extension is the only way to add a new thing (D40).

- **T5x.1 Blocks, with no visible change** ([design](designs/window-blocks.md), built 2026-12-28):
  one place works out every block's rectangle from a tree, and drawing,
  clicks, scrolling, drags and `state` all use it.
- **T5x.2 Layout files** ([design](designs/layout-files.md); **a**, **b** and the first slice of **c** built 2026-12-29), in four
  parts, each merged alone: **a** the saved state moves to `window-state.json`
  ([design](designs/layout-state.md), built 2026-12-28);
  **b** the solver, the focus and the blocks take any tree, with Yori unchanged;
  **c** the format and its schema, applying a file as it is saved, switching for
  each window, the card for what has no place or is wrong, and the reset key;
  **d** more than one `panes`, the `terminal` block, and the shipped layouts.
- **T5x.3 The look**: images, gradients, fonts, borders, shadows and
  see-through terminals and windows, for the window or one block
  ([design](designs/layout-look.md)): **a1** the window's background and
  colours; **a2** the same on any block; **b** borders,
  corners, shadows and blur; **c** fonts, and Scene ships; **d** the window itself;
  **e** animated images.
- **T5x.4 Inside the blocks**: which pieces the pane bar, the sidebar and the
  tab strip show, and in what order ([design](designs/layout-pieces.md)).
- **T5x.5 Settings → Layouts**: pick, duplicate, edit and reset a layout,
  writing the same file.

## M8: Anywhere, and the cloud tier (optional for users)

Reshaped by the owner on 2026-11-17. The base app keeps working with no
account and no cloud, through the person's own network. The hosted parts
are an optional tier, built into the app (no separate download), and none
of them is trusted with content: **the cloud stores and delivers; it never
vouches for a key.** Whatever grants trust is signed by a device the
person already trusts, or confirmed by a code on both screens.

### M8c: The cloud tier (gate to come)

Accounts (sign-in, the plan), a relay without limits for an account, a
person's devices listed and signed by their own devices (never by the
service), invite links, and which of your machines are online. Replaces
the earlier plan's device certificates signed by the service, which would
let a compromised service vouch for a key.

### M8d: Chat beyond sessions (gate to come)

M8b's private and group chats outside any session, delivered through the
hosted service while machines are off. Public chats are dropped for now
(owner, 2026-11-17).

### M8e: Cloud machines (gate to come)

A machine people rent from us: a persistent cloud machine running Yori,
set up and paired for them, at a small premium. Its gate settles what we,
running the host, could see; staying up versus sleeping when idle; and
limits against abuse.

### M8f: Forwards ([gate](gates/M8f.md), locked 2026-12-11)

A machine's port opened in the person's own browser, from anywhere,
through the path that reaches the machine, without slowing any terminal.
The daemon's part and the relay's are in their own roadmaps.

- **T8f.4:** forwards in the app: the port chip in the pane bar, the
  machine card's forwards, links to another machine's loopback opened
  through a forward.

## M9: Release

- **Install from a release**: pulled forward as M9a, releases by version,
  built (the owner, 2026-11-10, after `yori connect` sent a server a
  stale static build whose protocol the app couldn't speak).
- Signed auto-update, packaging for macOS, Linux, Windows.
- The Windows input matrix (Linux's and macOS's come in M5).
- Performance budgets enforced in the coordinator's soak (there is no CI
  since 2026-11-13, when the owner removed it).

### M9e: Windows app for Linux servers ([gate](gates/M9e.md), locked 2026-12-14)

Native Windows `yori-app.exe` connecting directly to Linux servers using
`yori-client`'s daemonless home, with no local Windows daemon required.

- **T9e.4 Remote-only workspace mode in `yori-app`**: daemonless home
  integration, hidden "This machine" row, empty-state Add a machine prompt,
  and copyable/external PowerShell SSH bootstrap command.
- **T9e.5 Windows platform backends in `yori-app`**: native Win32 clipboard,
  Caps/Num Lock, link opener, config watcher, window chrome, paths, bell
  sound, no-op notifications, and `cfg(unix)` gating for Unix automation.
- **T9e.6 Windows CI build and release packaging**: `windows-latest`
  `x86_64-pc-windows-msvc` build, icon/subsystem metadata, and
  `Yori-windows-x86_64.zip` in `.github/workflows/release.yml`.

### M9f: Anonymous usage counts ([gate](gates/M9f.md), locked 2026-12-23)

- **T9f.1 The daily report** (built): the setting, and one report on each
  day of use with random usage IDs and sessions for each owned machine.
  Needs each machine's usage ID from its daemon.
- **T9f.2 The counter service**: matches reports by usage ID, keeps
  them 90 days and the totals for good.
- **T9f.4 Systems and releases** ([design](designs/usage-system.md)): the
  report also says the system and Yori release of the app and of each machine
  reached, sent to the collector's `/v2/report`, and the totals count them.
  Needs each machine's system from its daemon.

## M10: Extensibility (last, D15)

Apart from the M10f experiment, people add their own at the end:

- **Agents:** catalog entries for agents Yori doesn't ship (detection,
  start command, status support, icon).
- **Views and viewports:** panels, panes beside terminals, overlays.

Mechanism, permissions and shared-session behaviour are settled at this
milestone’s gate. S-090 covers the private panel. S-091…094 still
need reload on edit, broken views, permissions, shared-session behaviour
and a user-added agent. *Done when* all five pass.

## M10a — Release throughput ([gate](gates/M10a.md))

- **T10a.1** Run independent release work in parallel and reuse build inputs.
- **T10a.2** Prepare desktop versions and verify the signed draft.
- **T10a.3** Start joint builds together and verify published crate identity before signing.
- **T10a.4** Use one Mac before signing, and warm caches after a release instead of during it.
- **T10a.5** Sign and notarize the Mac app on Linux.

## M10c — Fork conversation ([gate](gates/M10c.md))

- **T10c.1** Start a native fork in a new private tab on the same machine.

## M10e — Agent handover ([gate](gates/M10e.md))

- **T10e.1** Prepare and review an editable brief, then open the chosen agent
  in a new tab on the same machine and in the same folder, keeping the
  source open. Private owner sessions only. Checked launch and explicit
  delivery use the reviewed daemon contract. *Done when:* S-181 passes.

## M10f — Private panels in the Mac app ([gate](gates/M10f.md))

- **T10f.1** Bring the panel experiment forward independently of general
  M10. Install from the official repository URL, run an isolated native Rust
  panel with native controls and keep edits when switching machines. S-090
  covers this slice. Reload on source edit and user agents remain separate.

- **T10f.2** Implement the approved Apple silicon app experience, native
  editing and board, verified package lifecycle and private offline state.
  No daemon changes. Production acceptance requires native Mac evidence.

- **T10f.3** Use the [generic panel API](designs/reusable-panels.md).
  Prove two independent guests in one daemonless app, then S-090 with
  the unchanged daemon. The initial compiled policy is superseded below.

- **T10f.4** Replace compiled approval with [signed approvals](designs/panel-approval.md)
  and explicit unlisted GitHub installs. Include operator withdrawal.
- **T10f.5** Mediate private storage, project context and explicit text
  selection per release. Keep the framework app-local.
- **T10f.6** Search, autosave, Kanban, custom columns, drag, keyboard
  moves, trash and undo in Notebook. Sync remains deferred.


- **T10f.7** Review release references and stage signed registry artifacts.
- **T10f.8** Browse and report from the native Extensions page.
- **T10f.9** Review replacements and enforce signed blocks. See the
  [locked scope](gates/M10f.md) and [design](designs/registry.md).
- **T10f.10** [Portable panel experiment](designs/portable-panels.md).
  Check catalogue pins, isolated execution and S-090 with a portable guest.
- **T10f.11** [Portable panels beyond the test harness](designs/portable-release.md).
  Install signed portable releases with the built-in runner in `panels` builds.
  Prove catalogue pins, large saves, hostile guests, updates and S-090.
- **T10f.12** [Portable hardening and lifecycle](designs/portable-lifecycle.md).
  Approve only reproduced releases, bound the builder, move from native
  to portable with confirmation, and prove the guide with a second plugin.
- **T10f.13** [First live portable install](designs/portable-install.md).
  Rehearse app signing and a public Notebook install in a scratch home.
- **T10f.14** [Catalogue updates on change](designs/catalogue-on-change.md).
  Keep verified releases usable offline without a weekly signing run.
- **T10f.15** [Extensions in Settings](designs/extensions-tab.md).
  Use the existing section list and narrow menu beside Machines.
- **T10f.16** [Distribute Extensions](designs/extension-distribution.md).
  Verify and embed the desktop runtime on Apple silicon and x86-64 Linux.

## M10g — Agent tools ([gate](gates/M10g.md), locked 2026-12-27)

- **T10g.4** [Viewer splits, line highlights and targeted Changes view](designs/agent-tools.md):
  device-local split viewers keyed by `(machine, terminal)`, orphan
  promotion in `rebuild()`, non-selection line/range highlight, never-steal-focus
  rules, shared-session tab fallback, local divider resize, visible viewer
  refresh and eviction protection, helper-shell ancestor split, and
  file-targeted Changes view.
- **T10g.5** [Bridge consumer and command parity](designs/agent-tools.md): `WatchAppActions` bridge
  subscription forwarding `OpenAsked` events to `Workspace`, and `file.open`
  line/placement parity.

S-219 through S-221 cover the combined app and daemon. See the
[packaged verification](designs/agent-tools-verification.md) before release.

## M10h — Set up by default ([gate](gates/M10h.md), locked 2026-12-28)

- **T10h.5 Setup screen** (built): one screen for what needs setup and on which
  machines, shown again only when a release adds a step, with a **Set up** dot
  mark on machines that need it, Settings → Machines rows (**Set up** /
  **Retry** / **Remove** / **See changes**), Settings → General `command` row,
  footer **Undo** notice for auto-added agents, daemon re-scan when the app
  spots an unlisted agent, and keyboard navigation
  ([design](designs/setup-screen.md)).
- **T10h.6 Browser on Linux** (built): helper, Chromium, expiry stamp, and
  AppArmor profile in `/opt/yori-browser` inside the `.deb` and `.rpm` (x86_64
  and arm64, X11 and Wayland), `libcanberra-gtk3` recommendation for audio
  alerts, and bundled `yori-browser-tools` in `/usr/lib/yori/` and
  `Yori.app/Contents/Resources/` ([design](designs/browser-linux.md)).
- **T10h.7 Browser on Windows** (built; physical Windows 11 PC checks pending):
  `YoriBrowser.dll` bundled in `Yori-windows-x86_64.zip`, named user-only SHM
  sections, kill-on-close Job Object, versioned `%LOCALAPPDATA%\Yori\state\browser\`
  installs, and hosted proof workflow ([design](designs/browser-windows.md)).
- **T10h.8 Signed browser downloads and expiry** (built): minisign-verified
  `browser-manifest.toml` with anti-replay `sequence`, exact size + SHA-256
  verification, uniform 14-day grace expiry across macOS/Linux/Windows blocking
  public sites while keeping `localhost` previews working, and on-demand
  auto-download on browser open / Agent **Allow** (downloading nothing on
  **Deny**) ([design](designs/browser-signed.md)).
- **T10h.9 Clean-account release check** (built): parallel 15-minute workflow
  verifying `.dmg`, `.deb` (x86_64/arm64), `.rpm`, and `.zip` on clean accounts
  with `PATH=/usr/bin:/bin`, no Node.js, quarantine unpack check, and stand-in
  MCP client ([design](designs/clean-account-check.md)).

## M10i — Microphone pass-through ([gate](gates/M10i.md), locked 2026-12-27)

- **T10i.4 Cross-platform audio capture and macOS packaging (`ui::mic`)** (built):
  `cpal` on macOS and Windows, pure-Rust MIT `pulseaudio` on Linux,
  band-limited resampling to 48 kHz mono Opus CBR 20 ms frames, RMS level
  metering, OS default-device hot-swap, macOS `AVCaptureDevice` permission
  check, `NSMicrophoneUsageDescription` in `launcher.rs`, and
  `com.apple.security.device.audio-input` entitlements in `build-dmg.sh`.
- **T10i.5 Global follow-active-pane toggle, pane indicators and commands** (built):
  top-bar global mic pill, per-pane indicator/button (never dropped while
  live), automatic routing to the focused eligible remote terminal, pause on
  ineligible panes, Echo suppression while live, watcher presence badge, and
  `mic.toggle` (`⌘⇧M` / `Ctrl+Shift+M`) in Jump anywhere and `keys.toml`.
- **T10i.6 Settings → Microphone, lifecycle safety and harness hooks** (built):
  input device picker (`mic_device`), live test meter, OS permission status,
  automatic shut-off on sleep/lock/disconnect/control loss, 5 s
  `reconnecting` grace when only `yori-mic/1` drops, and synthetic-tone
  harness hooks. Scenarios S-226 through S-230 cover the app and end-to-end
  audio delivery.

## M10j — Sandboxed local machine, macOS first ([gate](gates/M10j.md), locked 2026-12-29)

- **T10j.1 Cross-platform sandbox API & config (`crates/sandbox`)**:
  `SandboxProvider` trait, per-OS recipe registry (`macos`, with `linux` and
  `windows` stubs), validated `sandbox.toml` config, APFS `clonefile`
  disk cloning/reset, base image SHA-256 verification, and Unix control
  socket protocol ([design](designs/sandbox.md)).
- **T10j.2 macOS `Virtualization.framework` helper (`yori-vm`)**:
  detached Swift helper signed with `com.apple.security.virtualization`,
  Linux ARM64 boot + Rosetta 2, VirtioVsock ↔ loopback UDP QUIC tunnel,
  VirtioFS RW project mounts, repo clone-in, and configurable networking
  (`internet` with host-side LAN/RFC1918 filter, `offline`, `full`).
- **T10j.3 Guest Linux ARM64 image & bootstrap**:
  reproducible Debian minimal ARM64 (glibc) base image with kernel,
  initramfs, unmodified static `yori-linux-aarch64` daemon, vsock UDP
  bridge, and one-way device-key trust seeding.
- **T10j.4 App integration, dynamic toggle, visibility & host guardrails**:
  Settings → Machines sandbox card, dynamic on/off toggle, `both` /
  `sandbox_only` visibility modes, project mount & clone-in actions,
  isolated browser profile, and OSC 52 write block on sandbox panes.
- **T10j.5 Packaging & macOS entitlements**:
  bundle `yori-vm` inside `Yori.app/Contents/MacOS/yori-vm` with its own
  virtualization entitlements in `scripts/build-dmg.sh` and app installer.
