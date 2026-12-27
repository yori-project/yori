# Design T10i.4–T10i.6: Microphone pass-through in the app

Gate: [M10i](../gates/M10i.md) · Status: **Reviewed** (2026-12-27)

## Promises

1. **Global follow-active-pane routing:** Toggling the microphone ON once
   opens the local OS microphone and routes live Opus CBR audio only to
   the currently focused eligible remote terminal. Moving focus across
   panes, tabs, or machines switches streams cleanly without re-toggling;
   focusing an ineligible pane (viewer, Changes, Settings, local terminal,
   watching/Viewer pane, or `!mic_ready` terminal) pauses remote streaming
   with zero audio sent anywhere.
2. **Unmistakable live status & privacy:** Every state (`off`, `starting`,
   `live`, `reconnecting`, `paused`, `live_elsewhere`, `other_live`,
   `listening_muted`, `permission_needed`, `failed`, `unavailable`) is
   represented explicitly. The live mic pill never drops in narrow pane
   bars (`DROP_ORDER` skips it while live).
3. **Hard shut-off invariants:** Sleep/suspend, screen lock, app/window
   quit, device permission revocation, or remote machine disconnect
   (`not-answering` / `offline` / `not-trusted`, or `reconnecting` grace
   exceeded) turns the global mic OFF and closes the OS microphone; it
   never silently resumes later.
4. **Human-only initiation & Echo suppression:** Only a direct user
   click, `⌘⇧M` / `Ctrl+Shift+M`, or Jump anywhere `mic.toggle` may enable
   the mic (plus automation in `harness` builds only). Yori's read-aloud
   Echo (`ui/echo.rs`) stops/suppresses while the mic is live.
5. **Cross-platform D11-clean capture & macOS signing:** `cpal` on macOS
   and Windows, pure-Rust MIT `pulseaudio` on Linux (no `libasound` link),
   band-limited resampling to 48 kHz mono 20 ms CBR Opus (24 kbit/s, no
   DTX), `NSMicrophoneUsageDescription` in `launcher.rs`, and
   `com.apple.security.device.audio-input` entitlements in `build-dmg.sh`.

## State

### `model::mic` (pure state machine, no audio/UI I/O)
- `MicModel`:
  - `enabled: bool` (whether global mic is toggled ON by the user)
  - `state: MicState`: `Off`, `Starting`, `Live { target, level }`,
    `Reconnecting { target, since }`, `Paused { reason }`,
    `PermissionNeeded`, `Failed { reason }`
  - `active_target: Option<MicTarget>`: `{ machine: MachineId, terminal:
    u64, stream_id: Option<u64> }`
  - `device: Option<String>` (from `settings.mic_device`; `None` =
    `"System default"`)
  - `available_devices: Vec<String>`
  - `alsa_hint_machines: BTreeSet<MachineId>` (machines reporting missing
    ALSA pulse plugin)
  - `shared_editor_machines: BTreeSet<MachineId>` (machines reporting
    another person's Editor access)
  - `recording_terminals: BTreeSet<(MachineId, u64)>` (terminals whose
    daemon reported `mic_recording == true`)
- Emits pure `Effect`s handled by `ui::mic` and `bridge`:
  - `MicCaptureStart { device }`, `MicCaptureStop`
  - `MicStreamStart { machine, terminal }`, `MicStreamStop { machine,
    terminal }`
  - `StopEcho` (suppresses `ui::echo` when transitioning to `Live`)

### `ui::mic` (platform capture + Opus encoder thread)
- Dedicated audio worker thread (never blocks the winit event loop or
  tokio runtime).
- Backends behind `trait CaptureBackend`:
  - `#[cfg(feature = "harness")]`: deterministic 440 Hz sine-wave
    generator producing 20 ms frames (never touches real OS audio).
  - `#[cfg(all(not(feature = "harness"), any(target_os = "macos", target_os = "windows")))]`:
    `cpal` CoreAudio / WASAPI capture, device enumeration, default-device
    change watch, macOS `AVCaptureDevice` authorization check.
  - `#[cfg(all(not(feature = "harness"), target_os = "linux"))]`:
    pure-Rust `pulseaudio` crate connecting to desktop PulseAudio /
    `pipewire-pulse` socket.
- Processing pipeline: mono downmix → band-limited resampler (`rubato`) to
  48 kHz → 960-sample (20 ms) frames → `unsafe-libopus` CBR 24 kbit/s
  encoder (DTX off) → bounded lock-free/mpsc channel (capacity 4, drop
  oldest) to `bridge` + smoothed RMS level (0.0..=1.0) pushed to UI at
  ≤ 15 Hz only while `live` or testing in Settings (zero timers while
  `off`).

### `bridge`
- Handles `MicStreamStart` / `MicStreamStop` against each machine's
  `yori_client::Client`, keeping a warm `yori-mic/1` connection per
  machine while `enabled == true`, and pumps encoded Opus frames from
  `ui::mic` to the active target's `Client::mic_send`.
- Forwards `MicStarted`, `MicStopped`, `MicRecording`, and
  `MicTransportLost` (triggers 5 s `Reconnecting` grace if the session
  connection still answers, else auto-off) back to `Workspace`.

### Persistence & packaging
- `settings.toml`: `mic_device` (optional string; omitted = `"System
  default"`).
- `keymaps/macos.toml` & `keymaps/linux.toml`: `mic.toggle` bound to
  `⌘⇧M` / `Ctrl+Shift+M`.
- `crates/app/src/install/launcher.rs` (`render_plist`): adds
  `NSMicrophoneUsageDescription`.
- `scripts/build-dmg.sh` + `assets/entitlements.plist`: passes
  `--entitlements` granting `com.apple.security.device.audio-input` to
  hardened runtime `codesign`.

## Messages & UI surfaces

- **Top bar:** Global mic pill left of Jump anywhere (visible when any
  connected machine supports `"mic"` or `enabled == true`). Shows state,
  target terminal name when live, pause reason when paused, or click-to-
  toggle.
- **Pane bar (`model::panebar` & `ui::panebar`):**
  - `Piece::Mic` added to `DROP_ORDER` beside `Invite`/`Ports` when not
    live; **never dropped** when `state == Live` on that pane.
  - Draws `live` (lit coral/accent pill + subtle level bar), `other_live`
    (member colour + `"<name> · mic live"`), `live_elsewhere` (`"your mic
    · live elsewhere"`, click takes over), `listening_muted` (quiet mic +
    accent dot), `unavailable` (dimmed with `"started before microphone
    support"` tooltip), or quiet `off` button.
- **Settings (`Section::General` / Microphone group):** Input device
  dropdown, opt-in "Test microphone" meter button, OS permission note.
- **Automation (`state` JSON):**
  - Top-level `mic`: `{ enabled, state, target, device, level }`.
  - Per pane `panes[].bar.mic`: state string.

## Transitions

1. **User invokes `mic.toggle` (top bar, `⌘⇧M`, Jump anywhere, or pane
   button):**
   - If `enabled == false`: set `enabled = true`, emit `MicCaptureStart`;
     evaluate focused pane eligibility → if eligible, emit
     `MicStreamStart` + `StopEcho` and enter `Starting` → `Live` on
     `MicStarted`; if ineligible, enter `Paused { reason }`.
   - If `enabled == true`: set `enabled = false`, emit `MicStreamStop`
     (if active) and `MicCaptureStop`, enter `Off`.
2. **Focus changes while `enabled == true`:**
   - Re-evaluate focused pane:
     - Same target → no-op.
     - New eligible target → emit `MicStreamStop` on old target (if any),
       emit `MicStreamStart` on new target, transition to `Starting` →
       `Live`.
     - Ineligible pane (viewer, Changes, Settings, local terminal,
       watching/Viewer, `!mic_ready`) → emit `MicStreamStop` on old
       target, enter `Paused { reason }`.
   - Note: OS window focus loss (switching to browser) does NOT change
     `active_target`, so streaming stays live with the indicator lit.
3. **Daemon sends `MicStopped { reason }`:**
   - Clear `active_target`. If `ControlMoved` / `RoleChanged` /
     `TerminalEnded`: keep `enabled` paused with explicit notice (or
     re-evaluate if focus moved). If `TakenOver`: show `live_elsewhere`
     notice and turn `enabled = false` + `MicCaptureStop`. If
     `StreamLost` while session answers: enter `Reconnecting` for 5 s,
     redial once, else auto-off + `MicCaptureStop`.
4. **Sleep / screen lock / disconnect / permission revoked / quit:**
   - Immediately set `enabled = false`, emit `MicStreamStop` +
     `MicCaptureStop`, enter `Off` (or `PermissionNeeded` / `Failed`),
     never auto-resuming later.

## How it fails

- **OS mic permission denied:** `ui::mic` reports `PermissionDenied`
  before starting capture; app sets `enabled = false`, `PermissionNeeded`,
  and shows guidance.
- **Pinned input device unplugged:** `ui::mic` reports `DeviceLost`;
  app sets `enabled = false`, `Failed { reason: "microphone disconnected" }`.
  For `"System default"`, `ui::mic` re-opens the new OS default cleanly.
- **Remote machine disconnects (`not-answering` / `offline`):** Auto-off
  immediately so reconnecting 20 minutes later never broadcasts speech.
- **Remote machine lacks ALSA pulse plugin:** Streaming continues; tooltip
  surfaces one-line hint naming `libasound2-plugins`.
- **Pane bar too narrow:** `Piece::Mic` is protected from dropping while
  `live` so a hot mic is never hidden.

## Questions for the owner

None — all questions are locked in [M10i](../gates/M10i.md).

## Review

Reviewed against [M10i](../gates/M10i.md) and the independent Claude Opus
gate review (2026-12-27): incorporates global follow-active-pane routing,
all 10 UI states, Echo suppression, macOS hardened runtime entitlements,
Linux `pulseaudio` capture without `libasound`, and synthetic-tone
harness verification.
