# Handover: Wayland native-origin experiment

Gate: [M10e B5](../gates/M10e.md). Status: **Identity proposal for review;
pending-text semantics unresolved, no code approved** (2026-12-20).
Test-only scope; native UI remains held.

## Scope and recommendation

This independent assessment covers Wayland only. Goodall owns common identity
allocation, X11 and staging. Read-only inspection used the pinned cached
winit 0.30.13, wayland-client 0.31.15, wayland-backend 0.3.17,
wayland-protocols 0.32.13 and smithay-client-toolkit 0.19.2 sources, matching
the app lockfile. No cache edit, external contact, build, test, native launch
or Preview access occurred. Only this design document is added.

**A bounded identity experiment is proposed:** preserve full surface-object
identity at the native boundary and translate it to the common creation-scoped
WindowId. Pending-text attribution across focus changes remains unresolved;
the earlier reset proposal below is held, not an implementation instruction.
No new public event tag, replacement Wayland stack or compositor extension
is required by this proposal. It satisfies the direction of the
[origin contract](agent-handover-native-origin-contract.md) and
[independent review](agent-handover-native-origin-review.md), not their proof
obligations yet. The reported beta.5 raw IDs are not a verified alternative.

All eventual experimental source, fixtures, archives and build outputs belong
under `target/native-toolkit/` in this worktree after parent review. Original
manifests, lockfile, caches and production code stay unchanged. B5 is not D21
shipping approval, installation permission or dedicated-UI activation.

## Inspected producer and queue behavior

The following restates dependency-source findings; these are not runtime results.

- Winit's Wayland `make_wid` converts `surface.id().as_ptr()` to its numerical
  WindowId. Window creation uses that result for window/request maps and the
  returned window ID before its configuration roundtrip. Input producers also
  use it: keyboard Enter/Leave, pointer frames, touch, text input and compositor
  updates. Window-originated events retain the window's stored ID.
- Full `ObjectId` equality is documented to distinguish protocol-object
  lifetimes even when protocol numbers repeat. For Rust-managed objects, the
  inspected system backend compares the shared lifetime-marker allocation;
  projecting to a pointer or protocol number loses that distinction. Foreign
  unmanaged proxies do not establish the same guarantee. Winit's own created
  surfaces use managed proxies; do not extend this claim to imported pointers.
- `ObjectId::as_ptr()` returns null after destruction. A retained old proxy is
  therefore not evidence that a new live object's pointer is returned. The
  risk in queued *numerical* WindowIds is separate: they have already lost
  lifetime information. No raw-pointer reuse leak was reproduced.
- The system backend parses event object arguments with managed identity,
  or yields null/drops events when destruction prevents access. The client
  event queue retains `Message<ObjectId, ...>` and object data before typed
  dispatch. Thus this boundary already preserves useful provenance; no new
  raw-ID lookup is needed to discover a surface's generation after dispatch.
- Text-input dispatch owns one `TextInputDataInner` per text-input object.
  Enter sets `surface`; Leave clears it and sends disable/commit. Neither
  clears pending commit/preedit. Text events update those two buffers. Done
  obtains an ID from the *current* surface, then takes the pending text into
  EventSink. Done with no surface returns without consuming those buffers.
- EventSink stores already-built events with WindowId. The event loop drains
  window-generated events, then protocol events, then processes closed-window
  flags and emits Destroyed. Window Drop only sets the flag and wakes the loop;
  WindowState/SCTK cleanup later destroys the surface. This iteration order is
  not a universal retirement fence, especially with callbacks creating windows.

## What protocol ordering does and does not provide

Winit binds text-input version 1; ignore version-2 additions in the cached XML.
The protocol defines per-seat focus: Leave clears the current surface and
precedes Enter for new focus. Commit/preedit are pending until Done, then reset.
The Enter-state invalidation sentence is in the context of client state and
resending requests; it does not unambiguously authorize clearing pending server
CommitString. Enable explicitly mentions resetting event state, but it is
double-buffered and requires a committed request; sending that request locally
does not establish its order against already-queued server events. Done's serial
counts client commits, not surface generations, and a mismatch still requires
evaluating incoming text normally.

**Cross-focus attribution is not yet established.** Within an uninterrupted
focus interval the entered surface provides a candidate origin, but the reviewed
evidence does not settle an unfinished batch crossing Leave/Enter. The earlier
claim that protocol reset ordering suffices is withdrawn pending independent
review. No blanket Enter/Leave clear or serial-based rejection is justified.

Controlled robustness/characterization trace, not an established valid trace:

1. Enter surface A, enable/commit it; receive CommitString("old") without Done.
2. Receive Leave(A), then Enter(B); enable/commit B. Receive
   PreeditString("fresh", valid cursors), then Done. Do not assume that these
   local requests have invalidated the pending server commit.
3. Source inspection predicts the current handler emits the old commit with
   B's ID: PreeditString
   replaces pending preedit but does not overwrite pending commit.

Neither compositor production of this trace nor its protocol validity has been
demonstrated. More importantly, its correct outcome cannot yet be specified as
discarding the old commit: doing so could lose valid text. A characterization
result would show handler behavior for controlled input, not prove a native
leak or a correct fix. Keep Commit(A), Done, Leave(A), Enter(B) as the ordinary
positive control: A's completed commit must survive queuing unchanged.

Do not invent a stale serial rejection, drop a completed A event merely because
focus later becomes B, or apply an A batch to B. Local enable/disable requests
can race already-queued server events: this experiment does not introduce a
blanket buffer flush on every local permission setter or change serial policy.

## Smallest proposed dependency changes

### 1. Generation-safe surface registration

Add one event-loop-owned map from full managed `ObjectId` to the common
creation-scoped WindowId. Allocate through Goodall's independently reviewed
common identity facility; its non-aliasing/overflow contract is a prerequisite,
not reimplemented here. Keep public WindowId unchanged in shape.

Register immediately after creating the top-level surface, before any
roundtrip, dispatch or input registration can observe it. Store the allocated
ID in Window, window/request maps and compositor update records. Change
surface-to-window lookup to return an optional ID from full `ObjectId`, never
from `as_ptr`, `protocol_id` or a pointer-derived hash. A removed old ObjectId
cannot match B even if B reuses both native number and address.

Route each producer through that lookup *before* constructing queued events.
Keyboard focus/repeat state retains the resolved ID; pointer-frame surfaces
and touch points retain their exact managed surfaces until resolution. Text
focus retains both full surface identity and its resolved creation ID. Existing
window-originated events use the stored ID. Do not re-resolve numerical IDs at
EventSink drain. Unknown or destroyed surfaces never select the focused window.

Keep SCTK SurfaceData unchanged: pointer decorations already find their parent
surface through it, while cursor surfaces have separate identity/scale handling.
Resolve only the resulting top-level surface. A failed top-level lookup in the
compositor scale callback must still allow its existing cursor-surface branch;
do not break it with an unconditional early return. This avoids a second
custom surface-data type and changing toolkit decoration/cursor machinery.

Remove the exact full-object registration before dropping WindowState at the
closed-flag transition, and on every failed creation after registration.
Use scoped cleanup for the initial roundtrip/configuration failure paths.
Already-queued events keep A's creation ID; later producers for A resolve to
no live receiver, never B. No retired-history set or retained hidden window.
The map contains only active/in-construction surfaces. Full ObjectId values
retain identity bookkeeping, not a reason to retain native windows indefinitely.

### 2. Pending text: reset proposal held

The original proposal put pending commit/preedit inside an optional focused
context, replacing it on Enter and retiring it on Leave. That would discard
unfinished text. Parent review identified that the protocol justification was
insufficient; this mechanism is **not approved or recommended for implementation
without resolving that finding**. Full ObjectId alone does not repair it.

Volta's independent review must establish whether a cross-focus unfinished batch
is possible under valid ordering, which surface owns it, and when it may be
applied or invalidated without losing valid commits. Include committed-enable
ordering, in-flight events, stale Done serials and destroyed/nil-surface Leave.
Neither retaining the old origin forever nor assigning current focus at Done
is accepted as a substitute for those semantics. Do not add unbounded batch
history or invent acknowledgements to avoid answering the protocol question.

Completed queued events must retain their creation identity. Preserve existing
Unicode/cursor handling and event ordering; surrounding-text support is outside
this experiment. Common/X11 work can proceed independently of this open slice.

## Typed Rust regressions at the real producer

First mechanically isolate existing buffer transitions from enable/disable
request side effects into private methods used by actual text-input dispatch.
Keep the existing behavior for the baseline, including retained pending state.
The Rust test calls those production methods and the actual EventSink, not an
app callback or a second transition model. Report the extraction in evidence;
it is not a claim that an untouched upstream binary ran the test.

- The reset trace is characterization only until protocol review establishes
  a valid ordering and correct outcome. Do not use clearing the old commit as
  a pass oracle or call it a fail-before/pass-after bug fix. A pending-text
  correction requires a separately justified producer-level regression that
  preserves valid commits. Also test direct Commit without Preedit, Unicode
  boundaries, repeated Enter after Leave for the same surface, multiple seats,
  Done without focus and mismatched serials with valid text (still delivered).
- Queue a completed A commit in EventSink, retire A, register B, then drain.
  The event remains A or is discarded at the missing-recipient boundary; never
  B. B's fresh commit is delivered once. Exercise ordinary/review role pairs in
  the disposable consumer; the toolkit itself has no review-specific behavior.
- For deterministic forced-reuse testing, put raw-ID projection under a narrow
  test-only native-boundary seam in the baseline. Supply distinct managed
  ObjectIds but the same simulated raw value to the actual registration/
  producer path. The corrected path keys full ObjectId and ignores that raw
  value. Do not inject a new ID after enqueue. Label this controlled projection,
  not reproduced native allocator reuse; no unsafe fabricated wl_proxy pointer.
- Obtain managed ObjectIds through a typed in-process Wayland fixture on owned
  socket pairs; never connect to the desktop compositor for these unit tests.
  Hold a parsed event before producer dispatch, remove A, register B, then
  resume it: full-object resolution must not bind B. Validate the fixture's
  distinct-object premise separately, including actual protocol-number reuse
  when available; raw address reuse remains a separate native test obligation.
- Assert map size returns to baseline after repeated close/create and failed
  initialization; retain queued old events during some cycles. Test the real
  creation/retirement calls, not only map insertion/removal in isolation.

Any fixture dependency or shared test seam must be coordinated with Goodall's
staging and common design. No production-only hook or permanent dependency
change is authorized. If fixture setup cannot drive the real producer boundary,
report that gap instead of substituting an app-level relabel test.

## Independent limits and completion labels

**Reproduced:** nothing executed in this assessment. Buffer behavior and identity
loss are source findings; the controlled reset trace and forced-reuse cases are
proposed tests, not passes or reproduced leaks. The reset trace is not established
as protocol-valid, and no correct pending-text failure/pass oracle is established.

**Disposable fix:** not implemented. Parent must review this proposal before
code under B5. Pending-text reset implementation remains held for Volta/parent
review. Passing identity tests would establish only the exercised registration
and queue invariants, not cross-focus text correctness or native platform safety.

**Shipping still needed:** independent implementation review; native Wayland
focus/close/reopen/reuse coverage; other backend proofs; compatible published
dependency adoption through D21; and unchanged app/daemon handover acceptance.
Cold first composition is separate: full ObjectId does not prove
enable-before-first-input. Preserve the first-input/native UI hold and
existing failure evidence. No native app activation follows from this design.
