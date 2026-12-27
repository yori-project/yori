# M8g-0 Spike Report: Out-of-process CEF off-screen browser helper

Gate: [M8g-0](../gates/M8g-0.md) · Date: 2026-12-27 · Host: Ubuntu 26.04.1 LTS (`x86_64`, QEMU bochs-drm software GPU, Sway Wayland + Xvfb X11)

## Verdict

**Both Linux (Ubuntu 26.04 x86_64) and macOS (Apple Silicon) passed every core technical and security check.** Out-of-process CEF 156.0.35 (`chromium-156.0.8078.149`, Extended Stable) runs **fully sandboxed (`no_sandbox = 0`)** on both OSes, renders 2560×1600 at **53–60 fps** (including **59.5 fps** via Apple Silicon `IOSurface` + verified Mach-port handoff), supports Japanese IME + `<select>` popups + in-process `CefDevToolsMessageObserver` with zero open debugging ports, passes the app-side HTTP+WebSocket proxy isolation checks, and strips to **104 MiB `.tar.xz`** (`307 MiB` unpacked) on Linux.

**Remaining platform checks before shipping all targets:**
1. **#3 Windows x64 helper runtime execution** — no Windows host was available in this session.
2. **Real Apple Developer ID signing + notarization** of the nested `.app` helper bundles (spike used ad-hoc signing) and **Fedora / hardware Linux GPU DMA-BUF** import.

## Measured Results

| # | Area | Status | Evidence |
|---|---|---|---|
| 1 | **Linux sandbox** (Ubuntu 26.04, Wayland + X11) | **Passed (Ubuntu); Fedora unverified** | Unlisted path `/tmp/…/spike_linux` with `no_sandbox = 0` aborted (exit 133: AppArmor userns denied, SUID `chrome-sandbox` not root `4755`). Installed under `/opt/yori-browser-spike/` with root-owned `/etc/apparmor.d/yori-browser-spike` (`userns,`), it ran sandboxed on **Wayland (Sway)**, **X11 (Xvfb)**, and **headless Ozone** with `no_sandbox = 0`. |
| 2 | **macOS helper** (Apple Silicon, IOSurface) | **Passed (sandbox + IOSurface + Mach handoff); notarized Developer ID sign pending** | Cross-compiled `54 KiB` arm64 Mach-O helper (`aarch64-apple-darwin-cxx` + `MacOSX15.4.sdk`), packaged with APFS CoW framework clone + 5 nested Helper `.app` bundles initializing `libcef_sandbox.dylib`. Ran sandboxed (`no_sandbox = 0`) on Apple Silicon: **Test 2A (`shared_texture_enabled = 1`)** painted `165` `IOSurface` frames (`2560×1600`, `fmt=1` BGRA) in `2.78 s` after first paint (**`59.5 fps`**), **`5/5` `IOSurfaceCreateMachPort` → `IOSurfaceLookupFromMachPort` handoffs succeeded**, Japanese IME (`日本語テスト`), wheel (`scrollY = 120`), `<select>` popup (`260×74`, `2` `PET_POPUP` paints), and `CefDevToolsMessageObserver` (`Runtime.evaluate`, `DOM.getDocument`, `Page.captureScreenshot` `25,927 B` PNG) all passed with clean orderly exit. **Test 2B (CPU fallback)** painted `187` `2560×1600` frames in `3.13 s` (**`59.7 fps`**). Caught two packaging rules: helpers need `Contents/Resources/` dir, and ad-hoc signing logs `NSOSStatusErrorDomain -67030` (needs Developer ID + notarization in release). |
| 3 | **Windows helper** (sandbox + frames) | **Unverified (no Windows host)** | Confirmed `cef_binary_156.0.35…_windows64_minimal.tar.xz` (`136.3 MiB`) in upstream index and `HANDLE` shared texture in `cef_render_handler_capi.h`. Needs execution on a real Windows machine. |
| 4 | **Frame speed, SHM & codecs** (`2560×1600`) | **Passed (SHM); GPU import unverified on hardware GPU** | Animated 2560×1600 canvas (CPU-only VM, `windowless_frame_rate = 60`, sandbox ON): **53.0–54.9 fps** on Wayland/headless (`183` frames in `3.33–3.45 s`), **~60 fps** on X11 Xvfb (`214` frames), first paint `128.5–345.6 ms`. POSIX SHM `memcpy` of `2560×1600×4` (`16 MiB`): **`2.81–2.85 ms`** mean (~5.6 GB/s). Static idle page: **2 paints** over `3.5 s`. CEF 156 Linux `cef_types_linux.h` includes DMA-BUF `planes[]` + `modifier` in `cef_accelerated_paint_info_t`. WebRTC `RTCRtpReceiver.getCapabilities('video')`: **VP8, VP9, AV1** (no H.264/HEVC in stock CEF). |
| 5 | **Input, IME & `<select>` popups** | **Passed (Linux OSR)** | `ime_set_composition("にほんご", underline, sel=1..3)` + `ime_commit_text("日本語テスト")` verified in DOM (`"日本語テスト"`). Wheel event verified (`scrollY = 120`). Clicking `<select>` fired `on_popup_show(1)`, `on_popup_size(260×74 @ 40,150)`, `on_paint(PET_POPUP)` (`2` paints), `on_popup_show(0)`. Real trackpad/dead-key/clipboard checks on macOS & Windows remain. |
| 6 | **App-side HTTP + WebSocket proxy** | **Passed** | Standalone Rust proxy (`yori-proxy-spike`) passed all checks: routed `http://localhost:3000/` to a remapped ephemeral backend (`127.0.0.1:44019`) preserving `Host: localhost:3000`; passed `101 Switching Protocols` WebSocket HMR upgrade + bidirectional echo preserving `Host: localhost:3000`; returned `403 Forbidden` for unrelated host loopback, RFC1918 LAN (`192.168.1.1`), Tailscale CGNAT (`100.107.71.26`), cloud metadata (`169.254.169.254`), `[::1]`, `[::ffff:127.0.0.1]`, and post-DNS `localhost:9999`. |
| 7 | **Per-pane DevTools, no open port** | **Passed** | `CefDevToolsMessageObserver` attached to one `CefBrowser` delivered `Runtime.executionContextCreated`, `Runtime.consoleAPICalled`, `Runtime.evaluate`, `DOM.getDocument` (`1009 B`), `Accessibility.getFullAXTree` (`3662 B`), and `Page.captureScreenshot` (`25371 B` valid PNG). Live `ss -tlnp` check during execution confirmed **zero listening TCP ports** owned by `spike_linux`. |
| 8 | **Extended Stable packaging & minisign drill** | **Passed** | CEF 156.0.35 (`linux64`) stripped via `strip --strip-unneeded` shrank from `1.5 GiB` unpacked (`250.3 MiB` upstream minimal) to **`307 MiB` unpacked** (`libcef.so`: `266 MiB`) and **`104 MiB` `.tar.xz`** (`en-US` locale). `CREDITS.html` lists **492** third-party components including LGPL (FFmpeg) and MPL notices. Signed an expiry-bearing JSON manifest with `minisign -S` (`yori-browser 156.0.35 extended-stable`), verified valid signature with `minisign -Vm`, and verified a 1-byte version tamper was rejected. |

## Important Findings for Phase 1 Design

1. **Direct C-API / build-time bindgen over third-party `cef` crate lag:**
   The latest crates.io `cef` crate for Extended Stable 156 (`156.7.0+156.0.31`) lagged upstream `156.0.35` by 4 patch releases. Because CEF enforces exact build hashes via `cef_api_hash()`, our automated security-update pipeline should generate thin bindings directly from the pinned CEF tarball's `include/capi/` headers (rather than waiting for a third-party crate release).
2. **Linux distribution must be a system package:**
   Ubuntu 24.04+/26.04 AppArmor blocks unprivileged user namespaces outside registered system paths. Linux should ship a separate `yori-browser` `.deb`/`.rpm` installing under `/opt/yori-browser` with a root-owned AppArmor profile, never `--no-sandbox`.
3. **Clean shutdown note:**
   In headless mode, two subprocesses logged `*** stack smashing detected ***` during abrupt teardown after `cef_quit_message_loop()` without closing the browser host first (`close_browser(true)` + waiting for `on_before_close`). Production `yori-browser` must follow CEF's orderly close handshake before `cef_shutdown()`.
4. **Stock CEF codecs:**
   Stock CEF 156 exposes VP8, VP9, and AV1 in WebRTC and omits proprietary H.264/HEVC/AAC. Fine for M8g Browser Panel (stated clearly in UI); if future WebRTC H.264/HEVC video is needed, codec build options must be evaluated separately.

## Remaining Verification Before Full Release

- [ ] Run Spike #3 on Windows x64 (CEF sandbox bootstrap + DXGI/SHM frame handoff).
- [ ] Verify Developer ID signing & Apple notarization of the nested macOS helper `.app` bundles (with `Contents/Resources/` present) and end-to-end Mach port `IOSurface` import into `wgpu` Metal across two separate processes.
- [ ] Verify Linux AppArmor/SELinux sandbox on Fedora and DMA-BUF zero-copy import on a real Linux hardware GPU.
