# Independent review: disposable typing scheduler candidate

Date: 2026-12-20. Scope: [M10e B6](../gates/M10e.md), DEV TEST ONLY.
Status: **Failed-send P1 closed in reviewed correction; ONE diagnostic candidate
X11 run conditionally approved after final native build/link and identity checks**.
No shipping adoption, native UI activation, E2, Preview or fork changes.

## Checkpoint and disposition

The [experiment design](agent-handover-typing-experiment.md),
[prior design/diagnostic review](agent-handover-typing-experiment-review.md) and
[candidate evidence](agent-handover-typing-candidate-evidence.md) define scope.
Reviewed the complete scheduler delta from the previously reviewed diagnostic,
all added dependency modules and the focused test driver/cases. Recomputed both
diffs from the actual staged trees; hashes match the submitted checkpoint:

- Full pristine-to-candidate diff:
  `23020c53264dc69cf8d86eed4a35bc7a0d4aa1c42b5c48e108bbe2c6ea2deb4a`.
- Trace-to-candidate scheduler delta:
  `b18e1086a2187585986dbae8f0330dff75c2cc80233e0afd92957b9387094439`.
- Complete source inventory:
  `aff52b064a3d2736c9e79c565a9c7fdcb3d46aff30b93276d646b83e1ab54128`.

**No blocking source defect found for the bounded experiment. Approve ONE
diagnostic candidate X11 invocation after the successful final build and
pre-runtime checks below.** This is not approval of uninstrumented candidate
runs, proof the candidate fixes typing, or completion of native acceptance.
At review time the consumer build log was still compiling dependencies; no
successful full candidate build or native outcome is claimed here.

## Queue and admission correctness

Source coordinates below are relative to the candidate dependency's
`src/platform_impl/linux/x11/` directory.

- `ime/service.rs:59` returns one real queued item at a time and preserves its
  Requests/Callbacks phase. A callback-generated request cannot overtake older
  callbacks. Both receivers are peekable, retaining the same buffered item for
  subsequent consumption. A successful peek makes the following unwrap valid
  because this service is the receiver's sole consumer.
- Budget is charged before returning every item, including a lifecycle entry
  its handler subsequently ignores. Yield occurs only with buffered work and
  exhausted budget. At exactly 64 consumed items with empty queues, Quiescent
  permits native admission; at 65 pending items the next one is retained and
  native dequeue is deferred. No separate continuation flag is necessary:
  Yield implies an item remains visible to `has_pending`.
- `ime/admission.rs:19` allocates one budget for the entire drain. It services
  before each dequeue, including the final iteration when no native event
  remains. Yield wakes and returns; exit is checked before service and before
  dequeue. The next loop iteration supplies the post-native service without
  resetting budget inside the drain.
- `native_drain.rs:31` binds that actual admission loop to `service_ime`;
  `:38` is the native polling boundary. No X event or GenericEvent cookie is
  fetched on Yield. Dispatch and redraw forwarding retain the original paths.
  Production `process_event` has no second call site bypassing this adapter.
- `typing_events.rs:10` checks exit between serviced items. It holds no IME
  borrow or trace mutex across app callback delivery. Request handling at `:39`
  retains the missing-IME branch and original setters. Lifecycle handling at
  `:57` retains original payloads, composing transitions and guards. No fake ACK,
  coalescing, skipped reset, new timeout or input-isolation exception appears.

The implementation observes local queue quiescence, not atomic ordering with
an unrelated thread sending after the boundary. It does not correct stale raw
input attribution, existing global composition semantics or native lifetimes.

## Wake/pending and trace behavior

`channel.rs:18` preserves successful-send-then-ping behavior and returns a failed
send's value without waking. `mod.rs:130` wires the request sender and lifecycle
sender to the same existing loop ping before IME construction. The extracted
`polling.rs:6` registers the X source/ping without dispatching either; locale
initialization still precedes creating the IME. Error behavior and connection
ownership remain the existing mechanisms.

`mod.rs:355` includes both IME receivers before the original X/user/redraw
pending checks. Thus the loop's initial and post-poll checks can see callback-only
work, rather than relying on a ping alone. Yield returns to the existing other
loop work and exit handling; it does not spin on a new budget inside one drain.
Infinite externally generated work is not promised to terminate.

The recorder remains bounded and content-free; request enqueue, application,
callback and key-filter record meanings are retained. Its sender now pings on
successful enqueue as required by the candidate. Phase spans describe service
rather than the old post-X drains; they are not byte-identical trace layout.
No Yield/Quiescent record was added, so interpreting a missing span as proof of
budget state would be invalid. Budget correctness instead has code/test evidence.
Existing pending-file publication and completeness rules remain unchanged.

## Tests inspected and limits

Read both the focused and selected-package test records: **17 pass**, including
11 scheduler/wake cases and six recorder cases. The retained first invocation
has 16 passes/one recorder output-directory setup failure; it was not discarded
or represented as a failing scheduler assertion. The recorded setup-only
correction does not weaken a test. No unit test or native run was executed by
this reviewer.

The driver includes the actual `Service`, admission loop, channel and recorder
source, not copied scheduling logic. Its native dequeue and callback side
effects are adapters. Cases cover reset feedback before admission, exact 64,
callback-only exhaustion, persisted FIFO across yield, callback-generated
requests, shared pre/post budget, exit, and real calloop ping dispatch with no
native event. The reset sequence uses typed fixture values rather than a real
XIC. The native adapter and full event-loop pending integration were source
reviewed; their execution is not established by the fixture tests.

### Explicit nonblocking coverage gap for this diagnostic run

Missing/destroyed native context handling has **not** been executed. This was a
required candidate check in the design and remains incomplete, not silently
passed. Source comparison shows the missing-object branch, setter calls and
underlying destroyed-context guards are retained; the scheduler does not add
native operations for those cases. That supports permitting this one isolated
typing experiment without claiming comprehensive failure-path acceptance.
It does not waive the gap for later integration/shipping or establish native
creation/destruction safety. No fabricated native fixture is requested merely
to label this coverage complete.

Focused Clippy is for the verification tool/test targets, which include the
new queue modules; it is not a full upstream toolkit/app Clippy result. Recorded
focused formatting and complexity checks have no finding. Existing vendor
oversized files shrink. No separate broad upstream gate is inferred from these
scoped checks.

## Archive identity and runtime conditions

Independently hashed the actual candidate archive:
`14d496991876cd62512890f9f5ab226a5082a09130cbd38f1337cbe0e7ffc973`.
Independently checked every reviewed source-inventory entry against the actual
private Cargo-selected extraction; all match. The complete-tree drift record
is empty. The retained consumer lock delta changes only the toolkit checksum.
These establish the reviewed selected source, not a successful final linked app.

Before the one named `candidate-diagnostic-x11` run (or the builder's equivalent
unique evidence name), the coordinator/builder must record:

1. Successful final workspace smoke compile and exit status, linked app hash,
   unchanged settled source/selected archive and matching private consumer lock.
   No execution from a partial build or an older diagnostic app.
2. Frozen app/smoke/backend/recipe verification against the accepted inputs;
   original smoke remains byte-identical with exact clipboard and source-byte
   assertions. Preserve offline jobs=1, private caches/targets and scratch homes.
3. Fresh run-unique screenshot/trace directory, correct compile-time trace
   destination, no recorder-unit-test output mixed in, and one selected native
   smoke on the owned X11 display/session bus/IME only.

Preserve the first result, PNGs, complete trace, identities and cleanup record.
Require consistent sequence/footer with no overflow or trace errors to interpret
diagnostics. Compare actual enable/reset servicing with the next observed key;
key/window identity remains omitted, so literal attribution limitations persist.
Unexpected outcome or incomplete evidence stops for review, not retry-to-pass.
The separate uninstrumented X11/Wayland runs still require their own checkpoint.

This reviewer changed only this review artifact. No implementation, manifests,
caches, production services, Preview or fork files were edited or executed.

## Lifetime-bound correction: approval carried forward

The original full consumer compile failed with exit 101. Read the retained
E0310 diagnostics: both point to lifecycle forwarding in `typing_events.rs:81`,
not `native_drain`. The focused adapter tests did not compile this native-facing
handler, consistent with their documented coverage limit. No native invocation
was consumed, and the failed source/package/log remain preserved.

Reviewed and recomputed the complete old-to-corrected source delta:
`7518a23e8e7da26836a42c0a6afac40988a3aca960443b91ae4c3fc348257a90`.
It adds only `Message: 'static` to `deliver_ime_callback` and its `service_ime`
caller, with line wrapping. These bounds express the existing event dispatch
lifetime requirement; they add no queue, filtering, callback or scheduling change.
No additional production source differs between these candidate snapshots.

Independently verified the corrected archive and lock hashes and every reviewed
source-inventory entry in the new private selected extraction:

- Archive: `48ef35f8bf52c5252c1000dcfa9879e999e4a68d731f05b0419566562d907d3c`.
- Inventory: `ef44fe9c1d83e40a8db673350f69c14720455987dbc8c6e001f617bec96b77d9`.
- Lock: `ed0ce8944cda7fc5d442e878307ceb8813a972e80ee12f3f389d5da07ae97d91`.

Read the corrected selected-package focused result: 17 pass. The replacement
full build was still compiling at this review. **Carry conditional approval for
the ONE diagnostic X11 run to `candidate-trace-final` only**, with all existing
final-build, frozen-input, linked-app and evidence conditions unchanged. The
failed earlier consumer is ineligible. No successful replacement build or native
candidate outcome is claimed by this checkpoint.

## Uninstrumented removal preparation: source approved, runtime held

Also reviewed the separately prepared corrected-trace-to-plain delta. Recomputed
diff SHA-256 matches
`ea3d7a6a7e845e428e3ecd0f98473a4ba7d9037c63cc93e64b62229e0ba063e0`;
source inventory hash matches
`90eb076fb1ef47047de54387264604e7edeb1dd594c19efb8c22c2e39ebf1752`.

The delta removes recorder code/tests, logging wrappers and trace-only phase
reads. It restores direct callback delivery and the same single native filter
expression. The request sender is the same WakeSender without its trace wrapper;
the replacement constructor uses the same mpsc channel and ping. The service
accessor becomes test-only, but state, phase transitions, budget and pending
checks do not change. The corrected Message bounds remain present.

Independently compared `channel.rs`, `native_drain.rs`, `polling.rs` and
`ime/admission.rs`: byte-identical to the corrected traced candidate. The
service delta is only the accessor attribute. Read the eleven passing scheduler
tests and focused tool/test Clippy result. Omitting six recorder-only tests from
the plain target is explicit removal of instrumentation coverage, not weakening
the eleven scheduler assertions; the tool's default retains recorder coverage.

**Approve this removal-only source for separate packaging/build verification.**
No plain native run is approved yet. Its own actual archive, selected extraction,
full native build and frozen-input identities must be verified, and the planned
diagnostic candidate result must first return for review. Existing native-context
coverage gaps remain. Do not replace the frozen traced candidate or baseline.

## P1: failed lifecycle send can expose preedit in panic diagnostics

The builder's self-review identified a real regression missed by this review's
earlier approval. **Suspend all candidate native execution, including the
corrected-bound archive, until this error-contract fix receives exact review.**
No native attempt has occurred. Preserve existing source/packages/build results.

Evidence in the corrected candidate, relative to the dependency root:

- `src/platform_impl/linux/x11/ime/mod.rs:36` aliases ImeEventSender to
  WakeSender, changing the original mpsc SendError result to EventLoopClosed.
- `src/platform_impl/linux/x11/channel.rs:18` returns EventLoopClosed<Value>.
  `src/event_loop.rs:584` derives Debug for it, including its contained value.
- `src/platform_impl/linux/x11/ime/context.rs:119` sends the window and
  ImeEvent::Update containing preedit text, then calls expect at `:123`.
  The caret path at `:141` has the same exposure. Expect formats the error's
  Debug representation; failed-send diagnostics can therefore include input
  contents rather than retaining the original payload-omitting error contract.

This is a candidate-induced failure-path regression, not a claim that the
original ordinary user-event WakeSender behavior belongs in this task. A
content-free explicit trace does not make a separate panic diagnostic harmless.

### Narrow correction design approved

**Approve an IME-only sender wrapper for both IME queues**, delegating the one
enqueue/ping operation to the unchanged WakeSender and mapping its failed value
back to `std::sync::mpsc::SendError<Value>`. The request recorder must expose that
same original error contract. Convert without formatting/logging the intermediate
payload-bearing error. Do not swallow failure, discard its value, change callback
expect behavior, or change the generic ordinary user/redraw sender API.

Keep the approved scheduler, native admission, queue order, callbacks, lifetime
bounds and failed/successful-send wake rules unchanged. Clone must retain the
existing channel/ping and must not introduce unnecessary payload Clone/Debug
bounds. The plain candidate must use the same IME error wrapper, not a separate
correction. This approval is to implement/tests only, not native execution.

Required regressions before exact-delta review:

1. Exercise the actual new wrapper on a disconnected receiver with an invented
   payload whose Debug visibly contains a distinctive text/ID sentinel. Check
   the returned value is unchanged and actual Debug/alternate Debug omit it;
   Display must remain payload-free too. Do not substitute a fake redacted
   error type or merely inspect the content-free recorder.
2. Verify the declared returned type is the real mpsc SendError; demonstrate
   the old lifecycle error exposes the sentinel in a retained focused test or
   explicit before/after assertion. Do not invoke an extern-C preedit callback
   expecting its panic to be catchable across FFI; error-formatting tests suffice.
3. With the real calloop ping, failed send preserves its payload and causes no
   wake. Successful send/clone still delivers FIFO and wakes for both request
   and callback-only work without an X event. Avoid masking an extra wake with
   an already-pending ping from unrelated fixture setup.
4. Verify production aliases/construction wire both queues through the wrapper;
   traced failure records remain structural only. Preserve all scheduler tests.

Then submit a new frozen source delta/archive, selected-package identity and
full native adapter build. The earlier 17 tests did not assert this privacy
contract and do not close the finding. No broader scope or shipping approval
is implied by correcting it.

## P1 resolution: actual IME error contract restored

Reviewed the complete corrected-bound-to-private-sender source delta and the
new sender tests, plus strengthened request-recorder tests. Recomputed the
actual-tree delta; its SHA-256 matches:
`87e67220c1cc6428c6a1907e21b9b9b8d029c206bef28421ee2503cdd559d860`.
**Close P1 for this reviewed source/test checkpoint.** Earlier candidates that
return EventLoopClosed for IME sends remain ineligible, irrespective of their
successful builds. This resolution does not claim any candidate native result.

`src/platform_impl/linux/x11/ime/sender.rs:24` delegates once to the unchanged
generic WakeSender and maps only the owned failed value into real mpsc SendError.
No intermediate error is formatted or logged, no failure is swallowed, and
the manual Clone adds no payload trait bounds. That file defines both actual
IME sender aliases. The event-loop constructor uses the lifecycle alias's
constructor; the traced request constructor uses the request alias, and its
outer send signature now also returns standard SendError. Ordinary user/redraw
WakeSender semantics and all scheduler/admission logic remain unchanged.
Other changes in this delta are local import/module ordering and line wrapping.

### Regression proof and remaining test boundary

Inspected `tooling/sender_cases.rs`: tests use the actual included sender aliases
and wrapper, actual calloop ping and public winit EventLoopClosed, not a mocked
redaction implementation. They exercise clone/FIFO, consume the successful wake,
then verify failed sends add no wake and return the intact original payload.
Debug, alternate Debug and Display are compared to actual SendError formatting.
The old generic sender is explicitly shown to expose the invented preedit
sentinel in Debug/alternate Debug. A non-Clone/non-Debug payload still supports
sender cloning, redacted error formatting and intact value recovery.

Read the 20 passing focused tests and the retained E0308 baseline type-contract
failure. The latter proves the strengthened request test rejects the old error
type; the explicit old/new formatting comparison demonstrates the disclosure
distinction. No extern-C panic or real user text is needed. Request/event payload
definitions remain typed adapters; source wiring, rather than those adapters,
establishes the actual native constructors. Full native compilation is still
required. No tests were executed by this reviewer.

### Corrected package identity and approval

Independently hashed the actual archive and verified every reviewed source
inventory entry against the private Cargo-selected extraction:

- Archive: `7ccd30d0908eeac3cd08ebe874e54a7a8dbd7818f148ebc9860d87bfb58c47be`.
- Inventory: `2493953f49c231e4b547cc735f0f4d6bdf3afe00b118f5f9a166fb801335ddba`.
- Tool inventory: `2c12f494011100b92be6f1989612ae897b1ae0f8080145d464b1e733e0877397`.

The tool inventory's entries were also independently checked against the files.
Selected-source drift is empty. The source/test evidence and package identity
are sufficient to **restore conditional approval for the ONE diagnostic X11
run from `candidate-private-trace`**, not an older consumer. Successful full
native build/link, linked app hash, unchanged frozen inputs and all prior
run/trace conditions remain mandatory. A type check alone is not linked-app
verification. The native check/build outputs were still in progress at review.

The updated plain removal diff recomputes to
`44415cd567eac5b52bb014471083dbb8afffb1e21411c14d41c6708b043ad943`.
Its sender module is byte-identical to the corrected traced source, and its
request alias/constructor uses that same wrapper without tracing. No scheduler
change is introduced by removal. Read 14 passing selected plain tests (the
eleven scheduler cases plus three sender cases). Carry packaging/build approval
forward to this plain correction only; its X11/Wayland native runs still await
the diagnostic outcome and separate runtime checkpoint. All missing/destroyed
native-context and broader attribution limitations remain recorded above.

## Corrected plain checkpoint: conditional native disposition

Independently reviewed the settled removal-only delta named above, recomputed it
from the actual corrected source trees, and verified the actual plain archive:

- Archive: `34a5b8622f2c1a31d3afb3b58896ce1419e298f1eea03227615e946f19567723`.
- Inventory: `cace136f5712f2f2d3670e59dc22f0989e2b2441747408c2a3cd62f21b4949e3`.
- Consumer lock: `95a3bcfcc79bbaab58ed0a82b2b45ce59e3cbbd1338c6a70da2cc7e9392f35b5`.

All inventory entries match the actual plain Cargo-selected extraction. Compared
channel, native admission/drain, polling and IME sender modules: identical to the
corrected traced source. Removal replaces structural recorder wrappers with the
same single callback/send/filter operations; service return values and ordering
remain unchanged. The phase accessor becomes test-only. The restored standard
send-error contract remains on both queues; no second scheduler fix is hidden
in this delta. No new blocking source finding.

**Conditionally approve ONE plain X11 and ONE plain Wayland invocation from
`candidate-private`, after the corrected diagnostic X11 result is accepted by
the parent and the plain full native smoke build/link succeeds.** This is the
separate plain runtime checkpoint; it does not authorize execution while either
prerequisite is pending. An unexpected diagnostic result holds the plain runs
for review, even if their build passes.

Before execution, retain successful build exit, linked app identity and unchanged
frozen app/smoke/backend/package identities. Keep exact clipboard/source-input
assertions, isolated homes/display/session bus and existing failure retention;
no retry-until-pass, extra warm-up, delay or isolation bypass. Record each native
result independently and stop on unexpected failure. No shipping, cold-IME,
full native-lifetime or all-platform acceptance follows from these runs.

Read retained selected-package 20 traced/14 plain tests and scoped Clippy evidence;
this reviewer ran no tests or native processes. At this checkpoint the corrected
traced full-workspace library check reports exit zero, but its linked smoke build
and the plain linked smoke build are still compiling. Thus runtime conditions
are not yet satisfied. Earlier source/build failures remain preserved.
