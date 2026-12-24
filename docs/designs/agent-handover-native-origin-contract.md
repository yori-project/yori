# Handover native event-origin contract

Gate: [M10e B3/B4](../gates/M10e.md) · Status: **Draft for independent review**
Date: 2026-12-20. Read-only dependency assessment; no native implementation,
dependency edit, alternative UI activation or platform acceptance.

## Finding and next step

The pinned winit 0.30.13 API does not expose a portable producer-side hook or
creation-lifetime identity that Yori can attach to every native input event
before native association and backend buffering. An app wrapper around
`ApplicationHandler::window_event` cannot recover that missing provenance.
The existing app path therefore needs a changed native event dependency
contract, not another receiver-side map, IME reset state or retirement set.

This does not prove that writing an independent native window/input backend
using lower-level APIs is impossible. That would replace the relevant winit
ownership and input machinery, not use an existing winit extension to fix it.
It is a substantially different implementation/scope requiring its own review.
The narrower proposed path is to strengthen the window/event identity contract
inside the dependency already owning those native producers and queues.

No suitable newer published version was identified or searched for here.
There is no claim that all available releases lack this contract.

## New API-boundary evidence

The earlier [bounded lifetime assessment](agent-handover-native-editor-assessment.md)
retains destruction/reuse findings. This pass instead inspected the public
extension boundary and the points where an immutable origin would have to
enter existing buffers. It found:

- Public `Window::id()` and `ApplicationHandler::window_event` share WindowId;
  the callback has no separate producer identity. WindowId is documented as
  unique to a window, but the inspected raw-ID implementations do not establish
  the required cross-lifetime guarantee. No observed reuse exploit is asserted.
- `EventLoopProxy::send_event` preserves an application's own payload only.
  Putting a ReviewId there after receiving a native callback is too late;
  winit does not expose a portable native-input producer callback for it.
- X11's public hook handles Xlib errors, not native text emission. Its
  WindowExtX11 has no input hook. Wayland's public window extension exposes an
  xdg_toplevel pointer, not ownership of winit's seat/text-input dispatch.
- Windows has `with_msg_hook` before Win32 message dispatch. This neither
  adds origin to winit's portable callback nor supplies a cross-platform
  lifetime contract. Taking over native message handling would be a backend
  implementation, not evidence that an app-side generation fixes all inputs.
- XIM callback client data stores a raw window ID; the IME channel carries
  that ID and payload. Origin must accompany the producer context and channel,
  not be looked up against the current window when the channel is drained.
- Wayland buffers pending Commit/Preedit and selects its current surface at
  Done. A token attached only when emitting the final WindowEvent does not
  establish the origin of already-pending text across focus changes. Native
  protocol attribution must be established before using a lifetime token.
- Windows' event-loop runner buffers already-built window events during
  reentrancy. macOS queues events from its native view through app state.
  Their origin must survive those queues unchanged. The existing native
  lifetime findings remain those of the independent review; this pass did
  not reproduce native reuse or expand into another platform investigation.
- WindowAttributes has no initial IME-permission option in this pinned API.
  `set_ime_allowed` returns no completion proof. Neither observation establishes
  that the first input of a fresh dedicated editor is ready for composition.

Yori currently receives the event at `ui/window_events.rs`, resolves its ID
through `ui/windows.rs`, and installs IDs after creation in `ui/surface.rs`.
None of these application points precedes the dependency's native attribution
or buffering. Existing raw-handle access is not an input provenance contract.

## Smallest required dependency contract

1. **Creation lifetime:** every native window instance has one opaque event
   identity installed before its producers can emit. `Window::id()` and all
   WindowEvents refer to that instance, independently of raw handle reuse.
   An identity cannot alias another instance while an old producer, pending
   native input or queued event can still name the first instance.
2. **Origin preservation:** attribution is established at the native producer
   or protocol boundary, before buffering; queues retain it immutably. Old
   raw events may not acquire a new instance's identity through a current
   raw-handle lookup. This covers keyboard text as well as IME, pointer,
   focus and lifecycle events that can change a review receiver's state.
3. **Retirement without availability loss:** dropping a receiver never
   retargets its pending events. Ordinary/review creation continues despite
   raw-ID reuse and repeated close/open. No lifetime-history cap, retained
   hidden windows, guessed delay, fake ACK or creation retry loop is allowed.
   Origin records/queue references must have a demonstrated reclamation rule;
   an ever-growing retired set is not an implementation of this contract.

The smallest public surface can be a documented strengthening of the existing
WindowId/Window::id/window_event semantics, with raw native handles retained
separately internally. A new public token type is not inherently necessary.
If a dependency requires one for compatibility, both window creation and each
event must expose it; an optional app-assigned tag on receipt is insufficient.
Token allocation/reuse must be reviewed, including wraparound: a counter alone
does not prove native association, and silently wrapping cannot be accepted.

**Separate first-input requirement:** a fresh review must enable its native
text context before consuming its first input, without cancelling that first
composition. Prefer a construction-time IME-permission option applied before
input/focus processing, or an equally explicit documented ordering guarantee.
This is not an Enabled/Disabled request-ACK protocol, and the window origin
contract alone does not solve it. No such guarantee was established in this
assessment; cold native verification remains mandatory.

## State and transitions to review in the dependency

- Creation installs immutable origin on the native producer/context before
  registration or queued callbacks; it returns that same identity to the app.
- Native decoding associates input with its actual instance before enqueue.
  XIM context data and callback queues need that origin. Native raw-event
  association also needs a demonstrated lifetime boundary; stamping a current
  XID/HWND lookup at dequeue is not enough.
- Wayland pending text needs a proven surface/input-focus association for its
  protocol transaction, not a later foreground lookup. Full object identity
  is useful but cannot on its own prove text attribution. Any proposal to
  clear text on Leave must first prove it cannot discard a valid fresh commit.
- Internal/reentrant queues carry origin unchanged. Retirement removes only
  the app recipient; a later old event is discarded by exact identity, never
  delivered to a new ordinary or review window with the same raw handle.
- Once producers and pending records can no longer name an instance, its
  bookkeeping is reclaimed without keeping native windows alive. The backend
  must prove that condition; Destroyed alone is not an assumed drainage fence.

No daemon/client schema or persisted app state changes. The approved ReviewId,
source pinning and immutable checked-delivery payloads remain app-owned. One
native review receiver owns one review for its lifetime. Only active origins
map to receivers; no retired-history rejection policy is needed in the app.
Normal process exit discards this memory; restart reconstructs no draft or
native identity. Network failures retain the existing checked-operation rules.

## Testable acceptance before app activation

Dependency tests must control the producer/buffering boundary, not inject a
new generation only at the application callback:

1. Queue input for A, destroy A, force its raw handle to be reused by B, then
   dispatch old and new events. Old origin remains A or is suppressed; fresh
   B input is delivered exactly once. Both windows must open successfully.
2. Run ordinary-to-review, review-to-ordinary and review-to-review cases,
   including direct Commit without Preedit, keyboard text, pointer actions,
   reentrant buffers, initialization failure and destruction during callbacks.
3. Hold input before origin assignment as well as after assignment. Test
   native context/protocol attribution, so a new token on a stale raw lookup
   demonstrably fails. For Wayland, exercise valid pending-text/focus/Done
   orders; document protocol-invalid adversarial traces separately.
4. Repeated create/close with forced raw reuse continues opening windows and
   receiving fresh input. Instrument producer/queue bookkeeping to prove it
   returns to its live-work baseline, without hidden windows or growing history.
5. On real X11, Wayland, macOS and Windows, exercise cold first composition,
   dead keys, focus away/back, destination inspection, reopen and source close.
   Assert exact copied Unicode and raw source/target PTY bytes. No warm-up
   after editor creation, sacrificial key, synthetic ACK or retry-to-pass.

Forced-reuse tests prove dependency handling, not native OS behavior. Native
tests remain separate evidence. The existing X11 first-input failure and
unverified Mac/Windows boundary are preserved, not replaced by this design.

## Package and owner boundary

B4 already selects safety with normal availability; no new UX choice or
permission to impose refusals is needed. Independent technical review is
required before any native code. However, B4 is not authorization to bypass
the repository's dependency/worktree rules or the current native UI hold.

D21 requires winit from crates.io, exactly pinned, moved deliberately in a
separate dependency change. A verified published version satisfying this
contract can follow that rule without a new exception. No such version is
established here. Changing caches, adding a cross-repository path dependency,
or silently vendoring/forking native input is not an allowed substitute.

**Question for coordinator/owner before local dependency development:**
authorize an isolated native-dependency development scope and disposable
archive verification, keeping production adoption held until a compliant
published package is available, or retain the native slice on hold awaiting
such a package? Recommend the isolated, independently reviewed contract work
for establishing both safety and normal availability, provided that scope and
verification-package exception are explicitly approved. The earlier approved
daemon/client archive verification is not assumed to cover a toolkit fork.
Record that authorization in the gate before code. No publication, external
contact, installation or new worktree is requested as an automatic action.

## Review and execution

Independent review requested through the coordinator, especially producer-side
association versus mere queue tagging and the package-scope boundary. No code,
cache, manifest, lockfile or archive changed. No build or native runtime was
run for this assessment. The model-only accepted checkpoint remains intact.
