# Yori patches on `winit` 0.30.13

This vendored copy of `winit` 0.30.13 (Apache-2.0) carries eight surgical,
upstreamable fixes: 1 to 4 required by Gate M10e (B3/B4/B6), 5 by Gate M5w (Q12), 6 to 8 by Gate M5x (Q6):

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
5. **The pointer's position while files are dragged over a window** (`x11/dnd.rs`,
   `x11/event_processor.rs`, `platform_impl/macos/window_delegate.rs`,
   `platform_impl/windows/definitions.rs`, `drop_handler.rs`):
   - The source of a drag keeps the usual motion events from the window, so
     `HoveredFile` and `DroppedFile` came with no position. Each backend now
     sends `CursorMoved` as the drag enters and moves, and before the drop:
     from `XdndPosition` on X11 (root coordinates, made the window's), the
     dragging info's location on macOS (`draggingUpdated:`), and `IDropTarget`'s
     point on Windows, whose `POINTL` is now passed by value as the ABI has it.
   - Proven on X11 by the app's `os_drop` smoke check. macOS and Windows
     are type-checked only.
   - Not covered: Wayland. Its backend has no file drops at all in 0.30
     (`wl_data_device` isn't bound), so neither the files nor a position
     arrive; that is a feature of its own.
6. **Wayland background blur** (`platform/wayland.rs` and
   `platform_impl/linux/wayland/`). Bind `ext-background-effect-v1` from
   the existing staging protocols (wayland-protocols 0.32.13). The startup
   round trip supplies its capabilities. `WindowExtWayland::blur_supported`
   reads the latest flags and also accepts the existing
   `org_kde_kwin_blur_manager` fallback. Prefer the common protocol for
   `set_blur`, cover the surface even after resize, and destroy the effect
   when disabled or the window closes. Capability changes notify each window.
   Release the previous protocol’s object before changing protocols.
   The caller can check whether an effect was installed.
7. **X11 desktop state** (`x11/event_processor.rs`, `x11/window.rs`).
   Publish the mapped state before the visibility callback so the application
   can request activation. Track minimisation (`_NET_WM_STATE_HIDDEN`),
   maximisation and external fullscreen changes
   on `_NET_WM_STATE` notifications and before delivering changes in
   geometry. Restoring fullscreen in a background
   window must leave focus with the current window.
8. **Windows appearance** (`platform/windows.rs`, `platform_impl/windows/`).
   Return the result of setting a system backdrop and retain the disabled
   style while restoring an inactive window's placement.
