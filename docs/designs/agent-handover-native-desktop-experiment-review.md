# Independent review: desktop native-origin experiment assessment

Date: 2026-12-20. Status: **Accepted as a read-only seam/gap assessment;
desktop implementation and platform acceptance not approved**.

Reviewed [Mendel's proposal](agent-handover-native-desktop-experiment.md)
against [M10e B5](../gates/M10e.md), the
[native-origin contract](agent-handover-native-origin-contract.md) and its
[independent review](agent-handover-native-origin-review.md). This is document
review only: no dependency source was independently re-inspected, no native
ordering reproduced, and no source, manifest, lockfile, cache or package edited.

## Disposition and nonblocking boundary

The assessment correctly separates an experiment preserving identity after a
known producer has been selected from the unresolved earlier native attribution
boundary. It does not claim an observed OS reuse defect or a complete fix.
Those qualifications are necessary and sufficient to keep this desktop record
useful without expanding the bounded Linux experiment into a platform project.

**Unresolved desktop provenance and cold IME do not block an independently
reviewed, explicitly non-shipping common/X11 queue experiment.** Its result must
remain limited to the actual exercised producer/buffer boundary. Neither this
review nor a Linux pass authorizes desktop code, UI activation or shipment.

## What the proposal gets right

- At `agent-handover-native-desktop-experiment.md:53`, creation origin belongs
  to the particular Mac window/view/delegate before callbacks can register.
  Retaining that origin separately from native resources avoids deriving it
  from a replacement window or dereferencing an expired weak window solely
  to identify an event. Reentrant queues and redraw/scale work are included.
- The Mac earlier boundary at line 76 remains explicit: view attribution and
  current-key-window forwarding need native evidence. An origin attached to
  the wrong newly selected view cannot repair that mistake. The review accepts
  this distinction, not an unverified AppKit ordering guarantee.
- At line 113, Windows creation input, WindowData, partial keyboard assembly,
  COM producers and specialized/reentrant queues share one creation origin.
  Deferred native operations additionally need the original lifetime witness
  and a liveness recheck after application callbacks; changing an event ID
  alone cannot make a later HWND operation safe.
- The raw MSG boundary at line 130 remains unresolved. Callback-recursion
  reclamation is not presented as proof that native queued messages cannot
  reach a reused handle. A message hook after dequeue is not initial provenance.
- Cold first composition at line 151 is independent of identity preservation.
  Composition-start Enabled is not a permission acknowledgement. No sacrificial
  input, hidden retained window, history cap or reuse-driven creation refusal
  is proposed. Bookkeeping must be proportional to live/pending work.

## P2 design clarification before any desktop producer implementation

The forced-trace list at `agent-handover-native-desktop-experiment.md:164`
specifies the desired corrected result but not the **pre-correction failing
baseline** or the exact alias-injection mechanism. This is not a discovered
implementation defect; no desktop implementation is presented for approval.

For a future desktop code request, identify the actual producer/context and
dependency-owned buffer used by the test, where it pauses, and how equal raw
identity is introduced while retaining distinct producer lifetimes. Run the
same regression against the pinned unmodified path and corrected path, with
failure at the former's actual attribution/queue handling. Do not manufacture
the baseline with an app-side map or pre-stamped hypothetical event type.
If common experiment machinery already supplies this, reference that reviewed
design instead of implementing a second allocator or harness.

Keep the outcome labelled forced reuse unless real OS allocation/reuse is
actually observed. Never pass a fabricated native pointer/HWND into real OS
operations to simulate reuse. Specify the safe test seam and identify which
native callback/queue code actually executes. A dependency-level deterministic
test can be useful without claiming a native OS reproduction.

Pre-association raw events remain a separate unsatisfied obligation, not a
mandatory expansion of a correctly scoped queue experiment. Likewise desktop
first-input testing, callback reentrancy, creation failure and bounded
reclamation require their own concrete implementation/test review before
desktop code or shipping acceptance. Do not invent drainage or callback-order
guarantees to turn these gaps into passes.

## Verification and next step

Only the gate, contract and this desktop proposal were reviewed. The proposal's
package/source coordinates are the author's inspection evidence, not a second
independent dependency audit by this reviewer. No code, Cargo, platform test,
experiment, native window, external contact or Preview access occurred.

The desktop assessment may remain as the shipping-gap record. Goodall's
concrete common/X11 design can be reviewed independently when ready, requiring
its own real dependency-buffer baseline and narrow staged-target provenance.
No further desktop investigation is requested to unblock that review.
