# Yori patches on `winit` 0.30.13

This vendored copy of `winit` 0.30.13 (Apache-2.0) carries four surgical,
upstreamable fixes required by Gate M10e (B3/B4/B6):

1. **Creation-lifetime `WindowId` on all four desktop backends** (`src/window.rs`,
   `platform_impl/linux/x11/`, `platform_impl/linux/wayland/`,
   `platform_impl/macos/`, `platform_impl/windows/`):
   - Allocates a monotonic, non-wrapping `u64` creation ID (`next_window_id()`,
     starting at 1) per window instance instead of exposing raw OS handles
     (XID, `wl_surface` pointer, `NSWindow*`, `HWND`).
   - Attaches the creation `WindowId` at the native producer boundary (X11
     window table + XIM client data, Wayland `surface_windows` + `TextInputDataInner`,
     macOS `WinitWindow` ivar, Windows `WindowData` + `FileDropHandler`), so
     raw handle reuse after window close can never alias a closed window's
     queued events onto a new window.
2. **X11 XIM stale-callback origin validation (E1)** (`x11/ime/origin.rs`,
   `contexts.rs`, `client_data.rs`, `context.rs`, `callbacks.rs`,
   `typing_events.rs`):
   - Tags each `ImeContextClientData` and `ImeEventRecord` with both the
     window's creation `WindowId` and an `Arc`-backed `ContextOrigin`, plus
     fixes XIC constructor error cleanup.
   - Drops callbacks from destroyed or replaced input contexts before mutating
     composition state or emitting `WindowEvent::Ime`.
3. **X11 pre-input IME queue draining (B6)** (`x11/channel.rs`, `polling.rs`,
   `native_drain.rs`, `typing_events.rs`, `x11/ime/admission.rs`, `sender.rs`,
   `service.rs`):
   - Services pending `ImeRequest`s and XIM callbacks with bounded fairness
     before filtering/dispatching the next native X11 key event, fixing the
     X11 first-commit IME corruption (`nいほん` vs `にほん`).
4. **Construction-time `WindowAttributes::with_ime_allowed(bool)`** (`src/window.rs`
   and all four desktop backends):
   - Lets a dedicated review window enable IME during construction before its
     first native keystroke or focus-enter without cancelling composition.
