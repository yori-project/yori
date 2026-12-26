# Handover native origin: macOS and Windows experiment

Gate: [M10e B5](../gates/M10e.md). Status: **Concrete investigation proposal;
independent review required before code**. Date: 2026-12-20.

## Scope and conclusion

Read-only inspection found concrete producer-owned state and buffering seams
for an isolated toolkit experiment. It did **not** establish complete native
input attribution across destruction and raw-handle reuse on either platform.
The feasible first experiment proves preservation after a known producer has
been selected; it must expose, not conceal, the remaining earlier boundary.
No native reproduction, build, execution, cache edit or dependency change ran.
Mac workers remain paused. Preview was not accessed.

This complements the [origin contract](agent-handover-native-origin-contract.md)
and its [independent review](agent-handover-native-origin-review.md). Common/X11
and Wayland designs have separate owners. No duplicate allocator or platform
implementation is proposed here. Normal ordinary/review window availability
is mandatory: no historical-ID cap, reuse refusal, hidden retained windows,
delay, retry loop or composition-reset acknowledgement is an alternative.

Inspection used the cached **winit 0.30.13** source selected by this repository's
`Cargo.lock`, whose archive checksum is
`a6755fa58a9f8350bd1e472d4c3fcc25f824ec358933bba33306d0b63df5978d`.
The package-relative locations below are reproducibility coordinates, not
vendored code or a claim of independent OS documentation verification.
Only this design record is added; production manifests and lockfiles stay put.

## macOS: actual producer and queue path

Inspected locations under the package's `src/platform_impl/macos/`:

- `window.rs`, `Window::drop` and `WinitWindow::id`: close runs on the main
  thread; the ID is the native window object's address.
- `view.rs`, `WinitView::new`, `set_marked_text`, `insert_text`, `key_down`
  and `queue_event`: text callbacks execute on the view instance. Its state
  stores a weak reference to its original window, not a global current-window
  lookup. Queueing upgrades that reference and derives the address-based ID.
  Keyboard text, modifiers and pointer events also use this view path.
- `window_delegate.rs`, `WindowDelegate::new`, `queue_event` and
  `window_will_close`: the delegate supplies focus/lifecycle events. Close
  detaches the native delegate, then emits Destroyed. Scale-change closures
  retain the particular delegate across a run-loop turn.
- `app_state.rs`, `maybe_queue_event` and `queue_redraw`: reentrant events
  become run-loop closures containing the already-built event; redraws have
  a separate ID list. `observer.rs`, `RunLoop::queue_closure`, uses the native
  run loop. No drain-before-address-reuse contract was established.
- `app.rs`, `send_event`: the Command-key-release workaround forwards to
  `app.keyWindow()`. This is an earlier current-focus association, outside
  view queue tagging, and must be included in the native attribution audit.

**Concrete candidate:** allocate the common creation origin before native
window/view/delegate initialization can register callbacks. Install that same
origin in their instance-owned state before notification observers, content
view attachment, delegate registration or making the window key. View and
delegate emission copy that origin directly; they do not rediscover it from
an address, current window or current application receiver. All delayed
events, redraw records and scale-change work preserve the origin.

The view's origin must remain readable even if its weak window no longer
upgrades. Retired callbacks cannot panic merely while identifying their
recipient, nor access native resources that have already gone away. They may
produce an old-origin record for discard, never fresh-window input. This
requires distinguishing origin-record lifetime from native-resource lifetime.

**Reentrancy/reclamation:** retire the live recipient when the native lifetime
ends, while allowing the final lifecycle notification for that exact origin.
Existing delegate unregistration is useful evidence, not proof that view,
input-context, notification and run-loop callbacks have all drained. Queued
records own only the small origin record where possible; existing native
object retention must be accounted for and released with its pending work.
Require a demonstrated last-reference/callback-unregistration rule; retaining
every NSWindow until process exit is disallowed.

**Unproved earlier boundary:** AppKit selects the view/responder before these
callbacks run. Inspection did not prove NSEvent/window-number reuse behavior,
late text-service delivery after close, or the Command-key-release workaround's
intended receiver across focus changes. A generation stored on the newly
selected view cannot correct a native event already misattributed to it.
Any replacement for the workaround needs an evidenced native receiver rule,
not a guessed event-window/current-window preference. Native ordering and
valid focus semantics remain review and platform-test obligations.

## Windows: actual producer and queue path

Inspected locations under `src/platform_impl/windows/`:

- `window.rs`, `InitData::on_nccreate` and `create_window_data`: creation
  constructs per-window `WindowData`. `event_loop.rs`,
  `public_window_callback`, installs its pointer in `GWL_USERDATA` during
  WM_NCCREATE. Subsequent callbacks retrieve it through the incoming HWND.
  WindowId and event IDs currently derive from that HWND.
- `WindowData` owns `KeyEventBuilder`. `keyboard.rs` keeps partial UTF-16/key
  state and a `PendingEventQueue` before WindowEvents exist. Its
  `next_kbd_msg` uses PeekMessage and explicitly accounts for reentrant
  callbacks. Tagging only the final event misses this earlier assembly seam.
- `event_loop/runner.rs`, `send_event` and `dispatch_buffered_events`: a
  borrowed application handler causes already-built events to be buffered.
  The separate `BufferedEvent::ScaleFactorChanged` path later converts its
  ID back to HWND, fetches user data and may resize after calling app code.
  Changing only event IDs would leave this native-operation path incorrect.
- `drop_handler.rs`, `FileDropHandlerData`: the COM producer retains HWND
  and its send closure independently; it also needs the original origin.
- `window.rs`, `Window::drop`: posts a destroy message. `event_loop.rs`
  handles WM_DESTROY, then WM_NCDESTROY removes user data. The allocation is
  freed only after the tracked callback recursion depth reaches zero.
- `execute_in_thread` can post closures to the event-loop thread; native
  setters capture HWND. `dispatch_peeked_messages` obtains a raw MSG, invokes
  the optional message hook, translates it and dispatches it. Neither those
  closures nor raw MSGs carry a creation origin in the inspected contract.

**Concrete candidate:** allocate origin in creation input before CreateWindowEx
can invoke callbacks. Put it in Window, WindowData, keyboard-builder ownership
and COM callback state during initialization, not on first input. A callback
captures the instance record before any reentrant work. Partial keyboard
records stay with that builder/origin; completing them must not perform a new
HWND lookup. Window events and specialized buffers carry the captured origin.
Raw HWND remains a separate native-operation handle, never public identity.

Delayed native operations additionally retain a lifetime witness and check
that their *original* native instance is still live on the owning thread.
They must not use a fresh HWND-to-userdata lookup as proof. Recheck after app
callbacks that may destroy/create windows, notably scale-factor dispatch.
Retire on native destruction; preserve recursion guards until outer callbacks
finish, then release origin references when partial records, COM callbacks,
posted work and event buffers release them. Handle creation failure and
event-loop shutdown without an abandoned job retaining a window indefinitely.

**Unproved earlier boundary:** the Win32 queue contains HWND-based MSGs before
WindowData is selected. A stale raw message dispatched after HWND reuse would
select B's user data, so adding an origin there alone would incorrectly call
it B. The message hook runs after removal from the queue and is not evidence
of initial attribution; sent/reentrant messages and foreign message pumps
also require coverage. Destroyed and WM_NCDESTROY are not assumed input-drain
fences. The cached source establishes callback-memory reclamation, not the
OS's pending-message disposal/reuse guarantees. Prove those guarantees or
establish an earlier authoritative association; this design does neither yet.

## Minimum dependency contract and first input

Use the common reviewed origin allocation/public-identity design, not another
platform counter. Window creation and every receiver-affecting event expose
the same immutable identity; raw handles remain separate. Allocation must
cover wraparound and identities still reachable from old producers/work.
Reclamation is proportional to live/pending work, not historical creations.
These requirements also cover pointer/focus/close/redraw and deferred native
operations, not only committed text. No daemon protocol or draft persistence
changes. Process exit drops this experimental memory; restart restores none.

Cold IME remains an independent requirement. macOS initializes permission
false, can show/focus before creation returns, and enabling the view does not
emit Enabled as an acknowledgement. Windows initially disassociates IME;
the setter runs through the thread executor, while Enabled follows
WM_IME_STARTCOMPOSITION. A construction-time permission applied before input
registration/focus is a concrete candidate; an independently evidenced
existing ordering is also acceptable. Do not require a sacrificial first
composition, treat Enabled as permission completion, or cancel fresh input.

## Proposed forced traces and limits

After independent concrete review, an isolated consumer could exercise:

1. Real adapter enqueue/dispatch seams with A's captured producer origin;
   delay text, key, pointer, focus, close and redraw, retire A, create B with
   a deliberately equal raw ID, then release A and B events. B must open
   normally, receive fresh input once, and never receive A's payload.
2. macOS view/delegate callbacks nested inside application handling, delayed
   scale/redraw closures and a retired view whose weak window has expired.
3. Windows incomplete keyboard assembly across a nested callback, buffered
   events, COM callbacks, destruction at nested depth and scale-factor app
   callbacks that destroy the old window before native follow-up work.
4. Both before-attribution and after-attribution holds. A raw MSG/NSEvent
   with no authoritative origin must **not** be made to pass by tagging the
   current handle lookup. Without an OS guarantee that trace stays an open
   obligation or a documented protocol-invalid case, not a passing proof.
5. Repeated ordinary/review transitions, initialization failure and shutdown;
   count origin/queue/producer references returning to the live-work baseline.
   The harness's finite test count is not a product window-history limit.

Actual adapter seams prove more than a detached queue model, but these traces
still prove only the exercised dependency behavior under stated attribution
assumptions. Linux simulation cannot execute AppKit/Win32 callbacks or prove
native event ordering. No forced trace or native case has run in this pass.

Shipping still requires independent producer-code review, resolved pre-callback
OS attribution, native reuse/reentrancy and first-composition tests on each
platform, exact copied Unicode and source/target PTY evidence, and D21's
separate compliant published dependency process. B5 authorizes disposable
development archives only; production adoption and dedicated UI activation
remain held. The common experiment owner records staging, archive identity
and isolated consumer provenance before any authorized implementation.

## Review handoff

Request independent review through the coordinator of initialization timing,
native pre-attribution obligations, keyboard/COM and deferred-operation
coverage, and retirement without availability loss. No implementation is
approved by this document. Checks here are documentation whitespace and line
count only; this pass adds no code, tests, native execution or package changes.
