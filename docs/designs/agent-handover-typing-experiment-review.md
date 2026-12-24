# Independent review: isolated native typing experiment

Date: 2026-12-20. Scope: [M10e B6](../gates/M10e.md), DEV TEST ONLY.
Status: **Diagnostic ordering evidence accepted; bounded scheduler implementation
approved; candidate execution held for exact-code review**.
No shipping or UI activation.

## Reviewed checkpoint and baseline disposition

Reviewed the 208-line [typing design](agent-handover-typing-experiment.md),
the current native smoke, its display/IME setup and cleanup, and the pinned
X11 request/event-loop scheduling relevant to the proposed ordering change.
No dependency, app or smoke implementation was edited; no build/runtime was run.

**Approve isolated staging/build and one unchanged pristine X11 baseline plus
one unchanged pristine Wayland baseline**, after the design's input-provenance
and availability checks. These are distinct named runs, not retries. Preserve
the first result of each even if unexpected. A setup failure or unavailable
backend does not establish the typing regression; report it and stop that phase.
An unexpected X11 pass is evidence too, not permission to repeat until failure.

Runtime prerequisites, to be recorded before launching:

- Coherent frozen app/smoke source copy with input/output manifests; no changes
  to review quarantine, reset coordination, input origins, smoke keys/assertions,
  existing warm-up or waits. The current smoke is not a cold-start test.
- Explicit `YORI_BIN` selecting the copied compatible frozen backend, with hash
  and provenance checked. `crates/app/tests/smoke.rs:110` otherwise builds a
  fallback binary; that is not this approved frozen-input experiment.
- Authentic pristine toolkit and immutable package seeds; private Cargo homes,
  consumer locks and targets, no writable cache links or production mutations.
  Verify selected crate resolution, not merely the input archive filename.
- Offline execution and one Cargo job must also apply to Cargo invoked inside
  `scripts/app-smoke.sh`, whose command supplies `--locked` but not `--offline`
  or `-j 1`. Carry the reviewed settings through its environment/configuration.
- Short scratch Yori homes and the existing isolated display/session-bus/IME
  harness. No fallback to a desktop display, live daemon or installed provider.
- Separate run-unique retained evidence directories. Preserve exact command,
  environment controls, logs and image hashes; confirm artifacts survive cleanup.
  Verify exactly the intended ignored smoke actually ran, not zero tests or its
  early return when `YORI_SMOKE_MATRIX` is missing.

The known root-package optional-dependency failure from E1 is neither proof
that this app consumer fails nor permission to remove dependencies/gates.
Record the actual app-consumer preflight result. No installs or downloads.

## What the unchanged smoke establishes

`crates/app/tests/smoke/handover/native_ime.rs:17` warms the native IME before
review. Lines 19–37 test review reopening and focus return using real key input,
exact clipboard equality with `にほん`, and screenshots. Line 40 requires
source PTY bytes to remain exactly `x`. Those assertions must remain unchanged;
byte-count equality alone is not the text oracle. A failure screenshot must be
inspected before attributing a specific `nいほん` result to it.

`Smoke::for_matrix` uses a private X server or the assigned headless Wayland
slot. Its child environment has scratch homes and loopback-only daemon setup;
the Fcitx process uses a cleared environment and a private session bus. Existing
cleanup targets the test's children. This review accepts reuse of that harness,
not a newly authored system-level IME setup. Retained screenshots deliberately
include the unchanged harness's existing timing; no new delay, sacrificial key,
post-review warm-up or fabricated callback is approved to make typing pass.

## Scheduler proposal: specific ordering obligations

The proposed boundary is useful on scheduling merit: servicing both request and
callback queues before the next X event can apply a true request issued by a
Disabled callback before that next key reaches native filtering. Servicing only
requests once does not suffice: an Enabled callback can itself request another
reset. These are source-supported paths, not proof of the observed failure's
cause. No native ordering beyond the stated boundary is inferred.

The phase-preserving Requests/Callbacks design is coherent provided the exact
implementation proves all of these requirements:

1. FIFO within each queue; complete callback phase before requests produced by
   those callbacks; repeat both phases to quiescence. Preserve actual native
   events and requests, including false/true pairs, without coalescing or ACKs.
2. No next X event dequeue or XFilterEvent before quiescence. Post-event service
   and all repeated rounds share the same per-drain budget. Exhaustion retains
   phase and next native event; it does not drop/requeue input or manufacture
   empty-state observations. Test exhaustion at phase transitions explicitly.
3. Pending detection covers remaining callbacks, requests and yielded work,
   including the no-X-event case. Wakeup alone is insufficient: the inspected
   X11 loop has a second pending check that can otherwise suppress an iteration.
   A callback-only remainder after exhausting the budget must not sleep forever.
4. Invoke app callbacks without holding a context borrow/lock they can reenter.
   Recheck queues afterward. Requests issued by user/redraw/AboutToWait callbacks
   participate before the following native event, without claiming atomicity
   against unrelated concurrent sends arriving after the service boundary.
5. Yield returns to other loop work/exit; it must not restart an unlimited fresh
   budget within the same drain. Infinite app reset feedback may defer input,
   but no finite reset is silently discarded to force progress.

Quiescence means these local queues are empty at the boundary. It is not proof
that an old raw key belongs to the current review, that callbacks are native
permission acknowledgements on other platforms, or that native XIC/window
lifetimes are safe. E1 remains separate; its patch must not be silently combined
with this baseline/candidate comparison. Wayland code remains unchanged.

## Subsequent gates and evidence labels

This checkpoint does not approve diagnostic instrumentation or candidate native
execution sight unseen. Review their exact diffs before those runs. Diagnostic
records must remain bounded/content-free and must observe the real request,
callback and filtering functions without altering queue consumption. Missing,
overflowed or failed trace output is inconclusive. Trace-only reproduction must
support the hypothesis before the candidate's native execution, as designed.

Focused tests must exercise actual queue-service and pending/wake integration,
not only a model asserting the desired order. Candidate success requires the
unchanged native smoke's exact text and source-isolation assertions, then the
separately named uninstrumented X11 and Wayland runs in the finite plan.
No diagnostic/candidate success has been observed or claimed by this reviewer.

Report separately: pristine reproduction, instrumented causal evidence,
disposable candidate result, unavailable checks and shipping prerequisites.
Cold IME, full input attribution, other desktop platforms, E2, native UI
activation and shipping remain unapproved. Fork stays held; Preview stays paused.

## Actual pristine baseline: independently inspected

Read both complete runtime logs and exit records under
`target/native-toolkit/typing/evidence/baseline-{x11,wayland}/`, the recorded
commands/isolation settings, source/manifest verification records and cleanup
record. Visually inspected `baseline-x11/shots/failed.png`; its editor displays
`nいほん` with ten bytes. Independently hashed that PNG and the copied backend,
built app, frozen smoke and source inventory; hashes match the design's record.
Before/after source manifests compare equal. Full per-file source verification
and owned-process cleanup are builder-recorded checks, not rerun by this reviewer.

- **X11 reproduced the reported failure:** one test failed in 12.86s, exit 1,
  after waiting ten seconds for the first native Japanese commit. This was not
  a setup failure or merely a byte-count inference. The later focus-return and
  final source-isolation assertions were not reached and are not passing evidence.
- **Wayland passed this regression:** one test passed in 3.43s, exit 0. Reading
  the unchanged smoke establishes that its two exact clipboard checks and final
  source bytes exactly `x` were exercised. This is one Linux regression result,
  not cold startup, arbitrary lifecycle safety or platform completion.

Both logs show one selected test and 83 filtered out, with one invocation each.
The recorded app/backend hashes match across the runs. The smoke's current and
frozen-consumer hashes match. The failed PNG remains present after cleanup:
`6e4855a56df2b3c30faed7e9acd2e6ff43c47d889a301b2054a59267492d46d9`.
The metadata/source-drift records report pristine toolkit selection; the drift
log is empty. No baseline retry or diagnostic correction is claimed.

**Evidence disposition: accept the reproduced X11 failure and the separate
Wayland regression pass. The late-enable explanation remains a hypothesis.**
Two planned native invocations are consumed. No new run was executed by this
reviewer and no baseline rerun is requested.

## Diagnostic implementation approval and next gate

The bounded content-free design at
`agent-handover-typing-experiment.md:125` is appropriate to implement in the
separate disposable dependency copy. **Approve diagnostic implementation and
preparation for exact-diff review, not native execution yet.** Keep production,
frozen app/smoke, E1 and the uninstrumented baseline unchanged. No scheduler
correction belongs in this trace-only patch.

The exact instrumentation review must establish:

1. At most 4096 fixed-size records per event-loop/processor-owned recorder,
   explicit overflow, no global mutable recorder or unbounded per-window history.
   Log only declared structural fields; never text, keys/keycodes, clipboard,
   paths from input, native IDs or arbitrary event Debug output.
2. Request **enqueue**, request handling/application, lifecycle delivery and
   native key-filter observations must be distinguished if claiming the exact
   pending-true ordering. Seeing true applied after a key alone does not prove
   it was queued before that key. Observe the actual send/callback boundary or
   explicitly limit the conclusion; do not infer enqueue timing from a later
   drain. A bounded per-loop recorder shared with its request producer is
   permissible without inventing public identities or mutable global state.
3. Respect observation timing: successful send observation is not application
   or an atomic ordering guarantee across unrelated concurrent threads. Label
   send attempts/failures honestly. Distinguish requested permission from the
   actual current-context state used by filtering; an absent context or failed
   recreation cannot be labeled successful native enable solely from intent.
4. Trace-only hooks must not consume/peek extra queue entries, dispatch callbacks,
   wake the loop differently, filter again, add requests or change key handling.
   Observe existing branches/results. No recorder borrow/lock spans a native or
   app callback that can reenter it. Allocation/recording overhead remains an
   observer effect, not proof of behavior identical to an uninstrumented run.
5. Create-new output stays in a fresh approved evidence directory; no clobbering
   from PID reuse. Teardown/write failure, missing output or overflow is explicit
   inconclusive evidence, not permission to rerun until the desired trace appears.
   Keep the planned single diagnostic X11 run and preserve any divergence.

Before runtime: review the complete trace-only diff, tests and archive-to-consumer
source match, then authorize that named run separately. Candidate implementation
and execution retain their own review gates. The first-commit failure alone does
not justify declaring the proposed scheduler correct or weakening input isolation.

## Exact diagnostic checkpoint: conditional runtime approval

Reviewed the complete 526-line trace-only diff and all added recorder/tests/
forwarding code. Recomputed the diff from the actual pristine and staged trees;
it matches the settled patch SHA-256:
`48e7e27110dba68463899a19808884a2003824adc7d4a6ccda3e0369d4407f12`.
The source inventory file hash matches:
`253ec8b45b05608b0c179a7f33e18afd91e0f9f96315d83387611e90c8c5dc0d`.
See [trace preparation](agent-handover-typing-trace-evidence.md) for the builder's
separate instrumentation, package and verification record.

**No blocking source finding. Approve the one named diagnostic X11 native run
after the final settled-source archive identity and successful consumer build
are proven.** This approval does not permit using the preliminary archive,
which predates the completed-file publication correction. No diagnostic runtime
has been observed by this reviewer and no candidate scheduler is approved here.

Source evidence, relative to
`target/native-toolkit/typing/sources/trace/winit-0.30.13/src/platform_impl/linux/x11/`:

- `event_processor.rs:82` retains X-event processing, then request drain, then
  callback drain. `typing_events.rs:8` and `:36` preserve the original request
  switch, FIFO receivers, callback mapping and composing guards. No scheduler
  fix, request coalescing or extra queue read is hidden in the extraction.
- `typing_events.rs:68` evaluates the same allowed-and-filter expression once.
  `forward` at `:77` logs around the actual callback and forwards it once.
  Recorder locks are released before filter/send/app callbacks; forwarding
  retains only an Arc, not a context borrow spanning reentrant app code.
- `ime/typing_trace.rs:18` calls the original mpsc sender with the unchanged
  payload/result between SendAttempt and Sent/SendFailed observations. Receiver
  type and channel semantics remain unchanged. No wakeup is introduced.
- `ime/typing_trace.rs:56` caps records at 4096 and marks overflow while retaining
  the prefix. Only fixed structural enums/booleans enter the recorder; request
  coordinates/IDs and text/keycodes never enter its formatting surface.
- `ime/typing_trace.rs:70` writes a create-new pending file, flushes and syncs,
  then publishes via a no-clobber hard link. Publication cannot precede a
  successful complete write. Failed pending-name cleanup is still an explicit
  error. This proves neither crash-proof directory durability nor recovery from
  a killed app; both are outside the retained-trace contract.

Read `trace-build/recorder-final-tests.log`: six isolated tests pass in 0.01s.
The adapter includes the actual recorder source and supplies only the request
type/channel signature. These tests exercise bounded formatting, sender FIFO
and failure, writer failure and no-clobber/missing-directory behavior. They do
not execute the full native adapter, callback extraction or native typing.
The packaging-tool Clippy log is a packaging-tool result, not toolkit/app lint
evidence. Final consumer compile remains a separate prerequisite.

### Mandatory identity/build checks before the named run

1. Repackage the settled source, retain its new archive checksum and verify its
   complete extraction against the reviewed source inventory. Verify the
   consumer's actually selected Cargo extraction against that same inventory,
   including the corrected pending-to-complete publication code. A hash of the
   inventory file alone does not prove the selected source matches its entries.
2. Build/check the trace consumer from that final package with the recorded
   compile-time output directory and isolated offline jobs=1 environment.
   Record selected package, consumer lock and resulting app identities; the
   earlier archive/build cannot stand in for this final verification.
3. Reconfirm unchanged frozen app/smoke/backend, run-unique output directory
   without recorder-test artifacts, and exact smoke selection. Then run only
   the planned diagnostic X11 invocation, preserving outcome and all trace files.

Successful Sent(true) before KeyBegin, without intervening request consumption,
can support pending-enable ordering. Sent after KeyBegin does not establish
late enqueue: another thread could have sent earlier but logged later. The
trace lacks request/window identities, so ambiguous repeated requests or review
versus warm-up intervals must remain ambiguous. ApplyEnd is handler return, not
proof of native enable; the recorded allowed sample is the filtering decision.

Require complete sequence/count/footer agreement, no overflow and no teardown
error before interpreting a trace as complete. Missing output, a changed smoke
outcome or an unsupported ordering stops this phase for review, not retry.
This reviewer ran no builds/tests or native process; only this review was edited.

## Actual diagnostic evidence and scheduler implementation disposition

Independently inspected `evidence/diagnostic-x11/` under the typing subtree:
the complete runtime log, retained trace and its excerpt, failure PNG, command
record, identities and cleanup record. The one diagnostic smoke failed in
12.73s, exit 1, with one test executed and 83 filtered out. The image again
shows `nいほん` and ten bytes; the first commit wait failed, so subsequent
focus-return/source-byte assertions were not reached. No repeat is requested.

The completed trace has the expected header, 718 records, contiguous indices
0 through 717 independently compared against that sequence, and matching footer
with overflow=false. Exactly one completed file and no pending file remain.
No trace-teardown error appears in the runtime log. This is complete diagnostic
output for the recorded process, not evidence that arbitrary killed processes
would flush successfully. Owned-process cleanup is recorded by the builder;
this reviewer did not run a process census or signal anything.

### Package/build identity accepted

The final build log reports successful workspace smoke compilation in 5m27s,
with exit record 0. Independently hashed the final archive and actual app binary:

- Archive: `a9a592975c84ddfd09216b2f905eaa64d85176c9d774205356bce0796132beff`.
- App: `f65561d5e7706a2fb9a748a7dec6a1db0f780816d38694c2bc8736c879776d3a`.

They match runtime identities, not the ineligible preliminary package. The
consumer metadata selects the final private Cargo extraction. Independently
ran the reviewed complete source inventory check against that selected
extraction: every entry matches. The retained lock delta changes only winit's
checksum, and archive/source drift log is empty. Frozen app/smoke/backend
verification records remain separate from toolkit verification. This closes
the diagnostic's final-source/build prerequisites; no scheduler patch was used.

### Demonstrated ordering, with attribution limits

These are **record sequence numbers**, not native IDs:

| Records | Observed behavior |
|---|---|
| 314–318 | Allow(false) handler returns; request phase ends |
| 320–323 | Disabled callback begins, sends Allow(true) successfully, then ends |
| 327–330 | A pressed key samples allowed=false, skips filtering, invokes Keyboard callback |
| 332–337 | Allow(true) handler runs afterward, then Enabled callback is delivered |

There is no intervening request consumption between successful Sent at 322
and the key at 327. Together with the reviewed production wiring, this directly
supports the proposed pending-enable path: a request generated by lifecycle
delivery remains queued while the next native key is processed. It is stronger
than inferring enqueue time from a later Apply record. ApplyEnd itself remains
handler return, not proof of successful native recreation.

The trace intentionally contains no key text or window/request identities.
It cannot independently identify that key as the displayed `n`, uniquely mark
the review interval versus warm-up, or prove this is the only cause. The
concurrent observed corrupted output and this ordering justify testing the
bounded scheduling correction, not declaring causal exclusivity or a fix.

### Implementation approved; native candidate execution held

**Approve implementation of only the already reviewed bounded X11 scheduler
design and its focused tests in the disposable typing dependency.** The five
ordering obligations in this review remain mandatory: FIFO phase preservation,
shared per-drain budget before any next X dequeue/filter, callback-only pending
wakeup, reentrant callback handling and yielding to other loop work/exit.
Tests must exercise actual service and event-loop integration where feasible,
especially Disabled-to-true, Enabled-to-another-reset, budget-edge phase changes,
no-X callback work and the untouched next key. No fabricated lifecycle ACK,
coalescing, dropped input, app/smoke changes or isolation bypass is approved.

No expansion to E1, raw-origin E2, other platforms or shipping dependencies.
Keep frozen app/backend/smoke and the diagnostic observation semantics unchanged.
Exact candidate diff, targeted checks, archive extraction and consumer identity
must return for independent review before the planned candidate native run.
Three distinct native invocations are now recorded; no candidate success exists.

## Concrete scheduler checkpoint: design/code approval

Reviewed `agent-handover-typing-experiment.md:275` through its concrete module,
wake/pending and required-test sections, against the pinned X11 event loop.
**Approve this concrete design for disposable candidate implementation and
focused tests. No design blocker found; native execution remains held for
exact-code/package review.** This explicitly covers the described service
module, early poller/waker setup and both IME channel wake senders.

The typed service returning one request/lifecycle entry or Quiescent/Yield
separates queue decisions from native operations and app callbacks. Persisting
the phase across yields preserves callback FIFO, while completing subsequent
request/callback rounds before native admission addresses the observed defect.
Counting every consumed entry, including ignored lifecycle entries, prevents
guards from bypassing the fairness budget. One shared budget per drain covers
both pre-X and post-X work; creating a fresh budget inside either handler would
violate this approval.

Both receivers need pending visibility and wake signals: request-only wiring
would strand callback-only work. Moving poller/ping registration earlier is
sound provided construction registers sources without dispatching them, and
locale setup still precedes IME initialization. Preserve existing registration
errors and teardown ownership. Peekable receivers may retain a queued item for
pending detection but must return that same item first to the service; they
must not duplicate, discard or consume it outside budgeted service.

Exact-code tests must include exhaustion immediately before a phase transition,
exhaustion with callback-only remainder, and exhaustion at otherwise empty
queues. Completion must clear continuation rather than spin indefinitely or
leave the next key blocked without real work. Exit requested from any service
callback must prevent another native dequeue; returning to the established
outer exit handling is enough, without broad unrelated event-loop changes.

The diagnostic's 718-record outcome supports testing this boundary, not replacing
IME events with permission ACKs. Preserve native handlers, frozen app/smoke and
the content-free instrumentation's observation meanings. Do not combine E1's
separate correction or infer lifecycle safety from its independent test result.
Approval is to implement/check, not a claim that a candidate exists or fixes
typing. Three remaining named native invocations retain their separate gates.
