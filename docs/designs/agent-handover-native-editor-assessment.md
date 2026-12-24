# Dedicated native handover editor: technical assessment

Date: 2026-12-20. Status: **Draft assessment only; no implementation approval**.
This assesses the coordinator's alternative to the unresolved native boundary
in [the reset record](agent-handover-ime-reset.md). It does not change M10e's
owner decisions or authorize a different review-window experience.

Subsequent owner decision, 2026-12-20: the dedicated-window UX is approved
conditionally as recorded in M10e B3. The [concrete implementation design](agent-handover-native-editor.md)
holds the native UI pending lifetime-safe support. Owner B4 requires normal
window availability and rejects bounded-history/cap/reuse creation refusals.
The independently approved model-only ownership slice may continue. The
original assessment and bounded investigation below remain historical
evidence, not platform acceptance or permission to implement a native fallback.

## Merit

A native editor surface with one immutable draft identity is a stronger
isolation boundary than interpreting composition callbacks as permission
acknowledgements. Native input names its receiving window. That window would
have no terminal-input route, no terminal tabs, and no operation that replaces
its editor with a different draft. Closing it removes its input destination;
showing the source or destination does not turn it into either terminal.

The benefit is correctness, not reuse of existing implementation. Permission
can use the documented initial disallowed state and be enabled for an editor;
Enabled/Disabled then describe composition lifecycle rather than acknowledge
an invented reset protocol. Focus changes need not retarget the editor or
cancel the first fresh composition to obtain a fictitious acknowledgement.
Ordinary source/destination windows retain their normal input behavior.

This removes the requirement to drain old editor text before routing future
events in that same native context to a PTY. It does not, by itself, prove
native identity retirement or first-composition availability on all backends.

## Lifetime issue that must be resolved

The existing app routes a native WindowId through `App::window_for`, then
selects the model window. Unknown IDs are dropped. `sync_windows` removes the
mapping before dropping its surface. That is a useful starting point, but an
app-generated draft generation cannot distinguish old native events if their
native WindowId is later reused.

Pinned winit source uses an NSWindow object address on macOS and an HWND on
Windows. Windows destruction is posted asynchronously by Window::drop;
Wayland also queues its close request. The public identifier documentation
says it identifies a window, but the inspected API provides no per-event
creation generation or explicit app-level queue-drain guarantee. Destruction
alone must not be claimed to prove lifetime-wide uniqueness.

Before approval, review each backend's destruction and buffered-event path:
can an event for a destroyed editor be delivered after a new window receives
the same identifier? This includes a newly created ordinary terminal window,
not just another review. A registration generation assigned after receipt
would not solve that ambiguity. A retired-ID rejection policy would fail
closed, but might repeatedly refuse new windows on pointer/handle reuse;
that availability cost needs assessment, not concealment. Keeping hidden
native windows forever would avoid some reuse but is not the proposed
destroy-on-close design and is not recommended as an unbounded resource fix.

## Proposed invariants for independent review

- One native editor context owns one persistent draft; its source IDs remain
  fixed. Reinspection refreshes daemon authority, not the draft identity.
- Hiding, focusing the target, and returning retain that same editor context.
  A fresh handover uses a fresh context; closing never repurposes the old one.
- Native event dispatch selects an editor-only receiver before any generic
  app key/IME path. No editor handler can fall through to `type_bytes`.
- Async clipboard, daemon answers and prompt confirmations retain exact draft
  and destination identities. Current foreground window is not authority.
- The chosen agent still opens as a tab in the initiating ordinary window,
  on the exact same host/folder. That source remains open and running.
- Launch/paste snapshots and uncertain outcomes keep current semantics.
  Closing cannot retract dispatched work; disappearance is not cancellation.
- A pending composition is visibly distinct from committed reviewed text.
  Delivery must not silently consume/cancel a first composition or claim
  uncommitted preedit was included in the explicit reviewed snapshot.
- Native editor state, draft text and geometry are not ordinary saved window
  layout. Logs/automation expose no brief. Copy remains explicitly requested.

## UX and implementation costs

This adds a real native review window, focus switching, taskbar/window-list
behavior and accessibility expectations. The user must be able to see the
intended target prompt and return to the pinned brief without a tab/window
selection silently changing its destination. Close, minimize, source-window
closure and app quit need clear behavior; creation failure preserves the
draft and original source rather than launching or delivering anything.

Current ordinary windows belong to Layout, can hold terminal tabs, are saved,
and have an eight-window limit. Reusing one as an editor without a distinct
role would not establish the invariants. A dedicated editor receiver needs
explicit ownership and lifecycle outside terminal-window persistence, plus
an agreed resource limit. These are meaningful changes, not a cosmetic
replacement of the overlay.

## Evidence required before acceptance

Use the existing realistic native IME fixture, not just injected callbacks:
fresh first composition, focus away/back, inspect the target and return,
close/reopen, reinspection preserving edits, and source-window closure.
Assert exact committed/copy text and raw source/target bytes. Exercise queued
direct Commit without Preedit after destruction and native identifier reuse
or the documented policy that prevents ambiguous rebinding. Model routing
tests supplement, but cannot replace, backend lifecycle evidence.

Run X11, Wayland, macOS and Windows native cases. No remote Mac/Windows
execution is currently available in this worker. Linux availability does
not establish the missing native-platform guarantees.

## Recommendation to the coordinator and reviewer

Prefer investigating this identity-bound editor over adding more generic
reset phases: it addresses the wrong-recipient risk at the receiver boundary
and separates permission from composition. Conditional technical support is
not a safety sign-off: resolve native identity retirement and review the
editor-only dispatch before presenting it as technically sound. If supported,
obtain the owner's approval for the separate-window UX before implementation.
No alternate UI or native adapter code has been implemented for this proposal.

## Bounded Linux lifetime investigation

Scope assigned by the coordinator: Linux X11/Wayland only; Volta owns
macOS/Windows. Read-only inspection of pinned winit 0.30.13 and its packaged
dependencies, 2026-12-20. No new runtime experiment, library patch or alternate
UI implementation. B3 was pending when this inspection ran; the later B3/B4
decisions are recorded above and in [M10e](../gates/M10e.md).

### X11

- Window creation obtains an XID through x11rb's `generate_id`; the pinned
  x11rb 0.13.2 XCB adapter delegates to `xcb_generate_id`. Winit's WindowId is
  that XID, not an app-created lifetime generation. This inspected boundary
  supplies no permanent nonreuse guarantee; libxcb allocation internals were
  not investigated further.
- Winit's Window::drop issues `destroy_window` and ignores its reply error.
  Later `EventProcessor::destroy_notify` removes the window registration and
  its XIM context, then emits Destroyed. Drop itself is not that callback or
  proof that all previously queued IME events have reached the app.
- IME callbacks are queued with their X window identifier. The event processor
  drains this queue after processing the current X event and IME requests;
  it emits the queued identifiers without checking a creation generation.
  Yori can reject unknown IDs, but an eventual reused registered XID would
  need a separately established retirement policy. No reuse exploit was run.
- Creation explicitly calls `create_context(..., false)`, consistent with
  winit's documented initially disallowed permission. A first true request
  enters the same request queue as later changes. X events are processed
  before that queue is drained. Thus merely replacing the initial Unknown
  state with known false does not prove that the first key is composed after
  the app requests true. The observed inline failure concerns a later reset;
  fresh dedicated-window initial input has not been tested.

### Wayland

- Winit's `make_wid` converts `WlSurface::id().as_ptr()` to an integer. The
  pinned wayland-backend 0.3.17 documents generation-safe equality for its
  full `ObjectId`, including protocol-ID reuse, but winit does not retain
  that full identity in WindowId. The stronger ObjectId guarantee must not
  be attributed to the raw pointer value.
- Window::drop sets a closed flag and wakes the event loop. The loop drains
  window-generated and protocol event sinks before handling close flags;
  it then removes window state and emits Destroyed. This establishes the
  inspected iteration's order, not a cross-lifetime raw-pointer nonreuse
  guarantee or proof concerning callbacks generated after that drain.
- Window state starts with `ime_allowed: false`. Setting true updates local
  permission. If text-input objects have entered the surface, it issues
  enable/commit and queues Enabled; otherwise the later text-input Enter
  sees the permission, enables input and queues Enabled. These are local
  protocol actions, not a compositor cancellation acknowledgement.
- The text-input receiver is per seat: Enter sets its current surface,
  Leave clears it, and Done labels pending Commit/Preedit with the surface
  current at Done. Pending text is not itself stored with a surface ID in
  that adapter. Dedicated-window isolation therefore also relies on the
  native protocol's focus/event ordering before winit assigns WindowId.
  This is an inspection obligation, not a reproduced cross-surface leak.
- The packaged text-input-v3 protocol requires Leave before Enter for new
  focus and describes Done's double-buffered text. Its serial is the count
  of client commit requests; even a mismatching serial requires applying
  incoming text normally, with restrictions on updating protocol state.
  It is not a substitute editor generation or a justification for dropping
  fresh text on serial mismatch. No exhaustive compositor-order proof was
  established by this bounded inspection.

### Conclusion of this bounded pass

Known initial permission is legitimate on both Linux backends. Unknown-ID
rejection and fixed editor routing are useful, but the inspected API does
not yet establish the proposed destroy/recreate isolation for every native
lifetime or first-input behavior. Source-level facts above narrow what an
independent design must prove; they do not authorize a hidden retained-window
scheme, guessed delay, invented acknowledgement, or acceptance of input loss.
This bounded investigation stopped here. Subsequent B3/B4 decisions retain
the native UI hold and require lifetime-safe support with normal availability.
