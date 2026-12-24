# Independent review: isolated native-origin experiments

Date: 2026-12-20. Status: **Bounded XIM channel experiment approved;
Wayland pending-text reset held; broader native attribution unproven**.
Scope: [M10e B5](../gates/M10e.md), isolated development only. Execution approval
below covers the headless XIM experiment, not production adoption, UI activation,
native display tests or platform acceptance.
The [desktop assessment review](agent-handover-native-desktop-experiment-review.md)
is separate and does not block a bounded non-shipping Linux queue experiment.

## Wayland draft reviewed

Reviewed the 208-line [Wayland proposal](agent-handover-native-wayland-experiment.md)
and its actual pinned local dependency evidence: winit 0.30.13 text-input
dispatch, wayland-client 0.31.15 queue storage, wayland-backend 0.3.17 managed
object equality/argument parsing, and wayland-protocols 0.32.13 text-input XML.
Versions match this repository's Cargo.lock. The text-input manager binds
interface version 1; version-2 additions are not used to justify these results.
Dependency behavior is restated here; no external citations or copied source
are added. No cache files were changed and no build or runtime test was run.

## P2: Pending Commit reset is not yet justified by the protocol

`agent-handover-native-wayland-experiment.md:66` treats Enter invalidation as
resetting incoming pending text, and line 79 labels the proposed interleaving
protocol-permitted. Lines 140–150 then replace/retire the complete pending
context on Enter/Leave. The inspected protocol wording does not establish that
these operations may discard every pending Commit.

The declaration about resending state after Enter/disable describes client
state requests. Enable explicitly resets state associated with text events,
but it is double-buffered and applied through a client commit at the compositor.
Local request issuance is not proof that already-queued incoming events have
been invalidated. Leave clears the current surface and resets preedit; it does
not explicitly grant permission to discard committed text awaiting Done.
CommitString is pending until Done, and a mismatched Done serial still requires
normal evaluation of incoming changes. These are separate contracts.

Therefore the trace Commit(A, no Done), Leave(A), Enter(B), fresh Preedit(B),
Done is **synthetic robustness evidence with unresolved protocol classification**,
not an established protocol-permitted failure or native leak. The existing
handler does retain pending commit/preedit while replacing its surface, and
Done uses the current surface; source inspection supports that mechanism under
the supplied trace, not its real-compositor reachability or the fix's safety.

### Required design correction before changing reset behavior

Separate producer identity preservation from transaction reset policy. Either
establish the precise server/client ordering that invalidates A's unfinished
batch, or keep the reset correction unapproved and scope the experiment to
observing the synthetic trace and proving managed identity/queue preservation.
Do not fabricate a serial fence or flush on every local enable/disable.

Account explicitly for A remaining live while losing focus: pending Commit(A)
followed by Leave and a delayed Done must be classified using evidence, not
assumed impossible or harmless to drop. Distinguish this from A being destroyed.
No implementation may silently discard a legitimate still-owned commit just
to stop it reaching B. This review does not assert that this alternate ordering
is protocol-valid either; that unresolved distinction is the design obligation.

Retain positive controls for Commit/Done(A) before Leave, direct Commit without
Preedit, fresh B text after Enter, valid mismatched-serial Done, multiple seats
and completed A events already queued before focus changes. State exactly how
nil or inconsistent Leave surfaces affect the current context; do not let an
old numerical lookup select or erase a different context. Label adversarial
protocol-invalid orders separately rather than treating them as native evidence.

**Disposition:** pending-text clearing/replacement is not approved as a fix.
This does not block a separately reviewed baseline-only robustness test or the
full-ObjectId experiment, nor Goodall's independent common/X11 queue slice.

## Managed ObjectId and queue identity

The mechanism at `agent-handover-native-wayland-experiment.md:104` uses a real
dependency identity, not a generation invented at the app callback. The pinned
managed ObjectId equality distinguishes its shared lifetime marker, and the
client queue stores object-bearing messages and producer data before typed
dispatch. Managed object arguments are retained with that marker, or become
unavailable/null rather than being substituted by a new focused surface.
Foreign unmanaged proxies are not covered by the same premise.

Registration before the configuration roundtrip/input dispatch, lookup by full
ObjectId, capture before EventSink enqueue, and exact cleanup on failed creation
and retirement are sound experimental requirements. Keep the original origin
in queued events and focus/repeat state; never re-resolve its numerical raw ID
at drain. Cursor/decorative surfaces and the cursor fallback need the explicit
handling already identified by the proposal. Common allocation/reclamation
still requires Goodall's concrete reviewed design.

The held parsed-message test at line 178 is **after managed-object association**.
It proves preservation from that boundary, not wire/libwayland attribution
before object association. State that boundary explicitly in results. Full
ObjectId can solve this downstream loss without proving every earlier native
boundary; the earlier protocol/native obligation remains separate, not a reason
to replace the Wayland stack for this bounded experiment.

## Baseline and result labels

The extraction proposed at `agent-handover-native-wayland-experiment.md:156`
is acceptable in principle only if the uncorrected transitions remain used by
the actual dispatcher and tests exercise those methods plus the real EventSink.
Record the mechanical extraction; do not call it execution of untouched
upstream. Use the same test before and after correction. An independently
implemented queue model or an app-side alias map is insufficient.

Distinct managed ObjectIds with a test-only equal raw projection can demonstrate
the actual dependency's identity loss and correction. They do not demonstrate
native address reuse. No fabricated wl_proxy pointer may enter an OS call.
The socket-pair fixture must prove its object-identity premise and exercise
actual registration/retirement, including initialization failures and bounded
live/pending bookkeeping. Fixture/package changes stay in approved target staging.

Cold IME acceptance is separate and remains unproven. No native leak, successful
experiment or all-platform result is claimed. This review changed only its own
record; no implementation fixes, production/cache edits, Cargo, native windows,
external contact or Preview access occurred.

## Wayland correction disposition

Reviewed the corrected proposal's protocol section and held-reset section.
The previous P2 design claim is resolved by withdrawing the protocol-permitted
label and holding the Enter/Leave discard mechanism, not by proving a fix.
Controlled characterization remains distinct from a protocol-valid failing
trace. No valid committed text may be lost. The unresolved transaction contract
does not block the separately bounded XIM experiment below.

## XIM E1: approved bounded design and headless experiment

Reviewed the broader [X11 proposal](agent-handover-x11-origin-experiment.md),
then the newly available 148-line
[XIM channel design](agent-handover-xim-channel-experiment.md), which supersedes
its public-envelope request. **Approve staging, actual-producer baseline,
private context-origin correction and packaged headless tests under B5**,
subject to the implementation obligations below. This is technical design
approval, not a passing implementation review. No baseline has been executed
by this reviewer and no dependency patch has been reviewed yet.

### Why a public CreationId envelope is unnecessary for this slice

Pinned winit 0.30.13 source inspection establishes these local boundaries
(coordinates are package-relative observations, not external citations):

- `src/platform_impl/linux/x11/ime/context.rs:32` and `:49` are actual
  preedit Start/End callbacks; they enqueue raw window IDs with payloads.
  Draw at `:71` and caret use the same context-owned sender.
- `src/platform_impl/linux/x11/ime/mod.rs:33` defines that real channel;
  `:134` also emits context creation's Enabled/Disabled through it.
- `src/platform_impl/linux/x11/event_processor.rs:104` drains one record,
  mutates global composing state, then immediately calls back at `:127`.
- `src/platform_impl/linux/x11/mod.rs:585` forwards these IME events directly;
  only RedrawRequested is redirected into another queue there.
  `src/event_loop.rs:642` directly invokes the application's window callback.

Consequently, a private origin captured by the actual XIC producer and retained
through this channel can reject a retired context before state mutation and
immediate emission. No downstream IME queue was found on this inspected path.
The public callback need not receive that origin to establish **discard of old
channel records before delivery**. Requiring every WindowEvent producer and
ApplicationHandler to change would expand the assertion to unrelated event
paths without establishing their earlier native provenance. The narrower choice
is justified by the demonstrated boundary, not implementation convenience.

The new design deliberately uses a fresh **context** origin on XIC replacement,
not a lifetime-safe public window identity. It can reject a retired XIC even
when its replacement belongs to the same window. This does not establish
correctness of all permission/focus transitions or ownership of native input
before the callback. A future deferred output queue must retain origin through
its final check; this approval does not justify stripping it at an earlier stage.

### Implementation and test obligations

1. Check the current context's exact allocation identity for **each** drained
   record, before mutation or emission. Do not snapshot accepted origins for
   the whole drain: an application callback can replace a context before the
   next record. Do not hold a RefCell borrow or native-context lock across the
   application callback. Add a replacement-during-output regression.
2. Use real callbacks, real channel records and the helper actually called by
   EventProcessor. Exercise the production live-context comparison; a fixture
   predicate that independently supplies the expected answer proves too little.
   Keep callback data valid. Deliberate record ordering/forced raw equality is
   a controlled queue trace, not evidence that an OS recycled an XID or invoked
   callbacks on freed data. Neither baseline nor fixed fixture may filter text.
3. Preserve the same behavioral oracle: no old A text, exactly one fresh B
   update, and A End cannot suppress B. Capture the expected baseline failure
   at that oracle, not merely a compile error or a missing new API. Distinct
   sentinel payloads suffice; no public origin envelope is needed for the oracle.
4. Cover every channel producer including Enabled/Disabled, construction and
   input-method reconstruction. A new origin must exist before callbacks, and
   failed creation must not leave an accepting context. Confirm constructor
   events are checked after the successful context is registered, not discarded
   merely because construction-time enqueue precedes insertion.
5. Preserve ordinary live-context event ordering and fresh input. Test absent
   context, failed replacement, repeated successful replacement and stale
   Start/Update/End/Enabled/Disabled without a history cap or creation refusal.
   Context retirement and state reset must not be confused with resetting a
   still-live context on an invented IME acknowledgement.
6. Demonstrate token reclamation after callback data, live contexts and queued
   records release references, including failed initialization. The pinned
   `ime/context.rs:201` transfers a Box to a raw pointer before fallible calls
   at `:227` and `:229`, recovering ownership at `:235`; those early-return
   paths cannot be assumed to reclaim a newly added token. Record or correct
   the scoped ownership path rather than claiming success from a happy-path
   Weak-reference test alone. Do not free data still reachable by native XIC.

These are required properties of the approved experiment, not a request for
broader public API work. If achieving one requires crossing the stated source
boundary, bring that concrete change back for review rather than weakening it.
The private packaged extraction, unchanged production manifests/cache, scratch
homes, offline capped checks and preserved red/green logs remain as designed.
Use **one Cargo job**, as the narrow design requires; any inherited staging
text permitting two jobs must be corrected, not treated as an override.

Fixture-created live contexts may test the real lookup/comparison and its
production drain wiring without constructing an actual XIC. Report that limit
explicitly: such tests do not verify XCreateIC registration, native destruction,
or real input-method reconstruction. Separate source wiring evidence from
executed fixture lifecycle coverage. A fixture-supplied current origin alone
does not establish that EventProcessor consults the live production context.

### Explicit exclusions and remaining acceptance

The context map still resolves raw IDs. `event_processor.rs:164` filters raw
key events before this queue drain, while `:835` removes window/context state
by raw DestroyNotify identity. A token assigned after a wrong native association
cannot repair it. **E2 code remains held** pending evidence for the complete
ordering/sequence premise; no synthetic serial comparison is that evidence.

Window Allow/Position requests, raw-key Commit emission, redraw/activation,
composition across different still-live contexts and all-platform window
lifetime safety are outside this E1 approval. The original global composing
flag also feeds the raw key path (`event_processor.rs:969`); passing this
retired-context regression is not proof of its general availability/correctness.
Normal replacement and reclamation tests prove only the bounded mechanism's
availability, not normal native window availability across every backend.

Cold first-input acceptance remains separate and unproven. The corrected
dependency diff and retained evidence require independent review before any
stronger conclusion. No native display runtime, shipping adoption, dedicated
review UI activation, E2 implementation or Preview work is approved here.

## Exact E1 baseline checkpoint: approved before execution

Reviewed the settled five-file baseline instrumentation recorded in
[experiment evidence](agent-handover-xim-experiment-evidence.md). Patch SHA-256:
`491c637ad5bc0d5a69fbb6c6bde261a7787545bb330dbe0a9f7720d04c2707a9`.
Compared pristine and staged trees: differences are confined to EventProcessor,
IME module/test registration, the new drain helper and callback tests. Input
archive and production manifest/lock hashes match the recorded provenance.

**Disposition: approve packaging, compiling and executing this exact baseline's
two focused tests through the isolated archive consumer. No blocking finding.**
Retain the expected failing regression and passing positive control; a compile
failure is not reproduction. Before execution, verify the archive extraction
contains these reviewed source bytes and the selected binary includes these
test names. The candidate correction still requires its own diff review before
green execution; this disposition does not approve unreviewed candidate code.

Source evidence, relative to `target/native-toolkit/sources/x11-baseline/`:

- `src/platform_impl/linux/x11/event_processor.rs:103` invokes the extracted
  `ime/events.rs:4` drain. Its FIFO receive, composing transitions, guards and
  emitted values match the original drain; raw-ID conversion and immediate
  application callback stay at the production call site. This is extraction
  of real dependency behavior, not a standalone queue model.
- `src/platform_impl/linux/x11/ime/context/tests.rs:12` invokes actual
  Start/Draw/Done functions for A, drops A's fixture context, then queues B
  Start/Draw at the same raw value before draining. The old-text assertion and
  exact B-only output oracle can fail under the unchanged drain. The positive
  control at `:49` preserves live Start/Draw/Done output order and final state.
- Fixture client data is Box-owned through every invocation. Draw at `:95`
  keeps its CString, XIMText and payload alive through the synchronous callback.
  The callbacks use the supplied valid client data; their null XIM argument is
  unused. The fixture's null XIC is never used in a native call; ImeContext has
  no native-destroying Drop implementation. No callback is invoked after A's
  client data is dropped, and no test-only sender replaces the real producer.

Coverage is deliberately limited. The HashMap owns fixture ImeContexts in the
same shape as production, but is not ImeInner or native registration. Baseline
drain does not consult it; it only establishes controlled retirement/replacement
for the oracle. The candidate must wire its check to the actual current-context
lookup and test that production comparison where feasible, not merely supply a
fixture-only boolean. Source wiring and executed fixture coverage must remain
separate claims. This trace queues A End **before** B Start; it does not prove
the separate late-A-End-after-B-Start suppression regression. That obligation
and revalidation during output remain for candidate coverage.

The builder's retained pristine test-binary compile log reports success in
2.00s; this reviewer read that log, not executed the command. It establishes
the consumer compilation route, not compilation or execution of the modified
baseline tests. The route retains authentic X11/rwh_06 package dependencies and
does not adapt the upstream manifest. Missing standalone-root optional package
resolution and unverified dev/example/all-platform gates remain explicit.
No red/green result, native XID reuse, native XIC lifecycle or first-IME success
is claimed. Only this review record was edited; no builds or tests were run.
