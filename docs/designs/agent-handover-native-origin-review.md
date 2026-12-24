# Independent review: handover native event origin

Date: 2026-12-20. Status: **Contract direction accepted; native implementation
and activation not approved by this review**.

Reviewed Goodall's [native-origin contract](agent-handover-native-origin-contract.md)
against [M10e B3/B4](../gates/M10e.md), [D21](../decisions.md), the
[lifetime assessment](agent-handover-native-editor-assessment.md), the
[editor design](agent-handover-native-editor.md), and local app dispatch code.
This reviewer did not write the contract. The parent performs its own review.
No Preview inspection, dependency/cache inspection or edit, external contact,
build, test, native launch or production change was performed for this review.

## Verdict and minimum contract

The proposal targets the right boundary. Once two creation lifetimes become
indistinguishable at the app callback, a receiver-side counter cannot recover
which produced the event. The app's `ui/window_events.rs` calls `window_for`
before dispatch; `ui/windows.rs` resolves the current ID mapping, and
`ui/surface.rs` installs that mapping after creation. Removing a mapping on
close protects unknown IDs, not a later alias. Paths are under
`crates/app/src/`. This is a routing argument, not a reproduced native leak.

The minimum is creation-scoped identity established at the producer or native
protocol attribution boundary, before identity can be lost through buffering
or focus retargeting. It must survive internal and reentrant queues unchanged.
At dispatch, the exact live recipient receives the event or a retired
recipient's event is discarded; a current raw-handle lookup cannot invent its
origin. This applies to ordinary-to-review, review-to-ordinary and
review-to-review reuse, not merely editor IDs registered since startup.

Keyboard/IME text alone is insufficient: stale pointer, focus or lifecycle
events can activate controls or change routing. Cover events affecting the
receiver's behavior. The contract appropriately leaves ReviewId, source pins
and immutable delivery snapshots app-owned; no daemon schema is needed.

**No extra public tag is inherently required.** Strengthening existing
WindowId semantics is sufficient if every relevant producer and queue obeys
them. Keep raw native handles separate internally. No global per-keystroke
generation, independent replacement toolkit, retained hidden window, permanent
history or creation-refusal policy follows from this requirement.

## Necessary qualifications, not an impossibility claim

The contract correctly limits its API assessment to the inspected dependency.
An unavailable public hook does not prove lower-level implementation impossible,
nor prove every existing backend needs a code change. Demonstrated native
ordering may already preserve association on a particular path. Require the
contract and evidence, not a predetermined patch to every backend.

The parent reports a bounded public-documentation lookup showing 0.30.13 APIs,
one stale 0.30.12 page and an unavailable registry lookup. This reviewer did
not repeat that lookup. No newer compliant release is established; neither is
its absence. A compliant published release remains an alternative. Do not
justify experimental development by claiming an exhaustive release search.

## Actionable blockers before producer code approval

1. **Specify native attribution, not just queued tokens.** For each affected
   backend, identify creation, producer/context registration, native pending
   records, internal queues, destruction and raw-handle reuse boundaries.
   State the actual association/order rule and where identity is retained.
   A generation stamped after a stale raw lookup fails this requirement.
   Creation-time synchronous callbacks and failed initialization belong in
   this account, not only events after a successful create return.
2. **Separate window identity from text transaction ownership.** For Wayland,
   identify the surface/input-focus association of pending text before Done
   can consult a newer focus. A window token alone does not establish this.
   Classify valid protocol orders separately from impossible adversarial
   traces; do not require preserving invalid events or clear valid fresh text
   on Leave without an evidenced rule. Existing protocol ordering can satisfy
   a requirement without inventing another public protocol or token type.
3. **Show reclamation and reuse safety.** Identify when producers and queues
   can no longer refer to an old identity, including asynchronous callbacks.
   Bound bookkeeping by live/pending work rather than all historical windows.
   Review token reuse/wraparound without converting B4 into a hidden history
   cap. Destroyed alone is not assumed to discharge these obligations.
4. **Keep cold IME acceptance independent.** A fresh editor must accept its
   first composition intact. Construction-time permission is one solution;
   an evidenced enable-before-input ordering is equally acceptable. Neither
   creation identity nor composition-start Enabled is a permission ACK.
   Do not require a new constructor option if an existing ordering suffices.

These are concrete-design obligations, not proof that the proposed contract
is unsatisfiable. The contract's forced-reuse, pre-attribution buffering,
reentrancy and fresh-input tests are appropriate acceptance requirements.
Successful forced traces would prove adapter behavior, not OS ordering.
Native X11/Wayland/macOS/Windows evidence remains a distinct activation gate;
this review preserves the recorded X11 failure and unverified platform cases.

## Owner question and dependency boundary

D21 requires crates.io packages, exact pins, deliberate dependency changes in
their own pull request, and access only from the app UI layer. Repository
instructions also prohibit cross-repository path/link integration. The earlier
daemon/client archive exception does not automatically authorize toolkit work.
B3/B4 decide UX, safety and availability; they do not waive these rules.

**Recommend only a bounded experimental scope:** isolated toolkit source
development and disposable packaged verification inside the existing handover
worktree. This permits investigating the actual producer/queue owner without
weakening the user's safety or normal-availability requirements. No new
worktree, cache patch, external contact, installation or publication is part
of that scope. Identify its staging location, source provenance, archive
identity and disposable consumer; preserve production manifests/lockfiles and
existing evidence. Packaging is a verification exception, not production use.

Record the precise authorization in M10e before experimental implementation.
Require an independently reviewed concrete producer design before its code;
then independently review the producer code and obtain native proofs before
any native UI hold is lifted. Keep cold first-IME proof separately visible.
Production adoption additionally remains subject to D21's compliant published
package and separate dependency-change process, unless the owner explicitly
changes that policy. Experimental permission implies none of these approvals.

No approval of the owner question is asserted here. The scope recommendation
is ready for the parent's review; native implementation remains held. Only
this review document was added, with line-count and whitespace checks.
