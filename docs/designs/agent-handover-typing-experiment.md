# B6: isolated native first-commit experiment

Gate: [M10e B6](../gates/M10e.md) · Status: **Baseline reviewed; candidate held**
Date: 2026-12-20. DEV TEST ONLY; no production adoption or native UI activation.

## Scope and promises

1. Reproduce the reported X11 `nいほん` rather than `にほん` through the existing
   `handover_native_ime_recovers_after_review_reopen_and_focus_return` smoke.
   Its assertions, input sequence, input isolation and pre-review warm-up remain
   byte-identical. This is first input after context reset, not cold IME startup.
2. Test the late-enable hypothesis against actual native scheduling. A source
   reading or synthetic callback pass is not reproduction or typing evidence.
3. Change only disposable dependency sources/packages/consumers below
   `target/native-toolkit/typing/`, plus this design. Production sources,
   manifests/lock, Goodall's E1 sources and targets remain untouched. Fork is
   held; Preview remains paused. No provider, installation or publication.
4. Preserve the first failure, PNG, exact command, package/source hashes and
   bounded content-free native trace. No retry-until-pass, extra first key,
   post-review warm-up, delay, fabricated lifecycle event or weakened assertion.
5. A successful correction means only this Linux typing regression is fixed in
   the disposable package. It does not establish creation identity, queued old
   event attribution, macOS/Windows safety or approval to ship/activate review UI.

## Observed implementation and hypothesis

Pinned winit is 0.30.13. The authentic archive SHA-256 is
`a6755fa58a9f8350bd1e472d4c3fcc25f824ec358933bba33306d0b63df5978d`.
Its X11 `EventProcessor::process_event` processes the X event, drains requests,
then drains IME callbacks. `Window::set_ime_allowed` sends to a plain channel;
it neither applies the request nor supplies a permission acknowledgement.
The X event filter bypasses XFilterEvent while native permission is false.

The app's Disabled callback can request true after the request drain. On the
next X event the first key can therefore run with native permission false.
Furthermore Enabled can request false if a context changed during enabling.
Applying native true before a key without delivering Enabled and its resulting
requests is insufficient. These are source-confirmed paths, not a proven cause
of the retained typing failure. See [IME reset evidence](agent-handover-ime-reset.md)
and [independent P2 findings](agent-handover-app-independent-review.md).

## Immutable inputs and isolation

Use the existing `final-dmIU` packaged handover inputs only as immutable seeds:
actual public crate archives/index records, private cached dependency archives,
and an explicitly copied, hashed frozen pre-login-capture backend already used
by the native smoke. Do not substitute a newer backend requiring a different
login fixture. Verify that selected backend's provenance before any runtime;
an unavailable compatible binary blocks runtime rather than changing the smoke.

Copy current handover app sources once, recording an all-file manifest before
and after the copy; require a coherent unchanged copy. Keep the packaged
consumer manifest/lock versions from the immutable input. No source edits to
app or smoke are proposed. Record baseline/fixed app-source equality explicitly.

All new outputs are private copies, not writable hardlinks or cache overlays:

| Under `target/native-toolkit/typing/` | Purpose |
|---|---|
| `inputs/` | Authentic toolkit archive, package inputs, frozen backend and hashes |
| `sources/` | Pristine, trace-only and independently reviewed candidate toolkit copies |
| `packages/` | Actual separate local crate archives and checksum/index records |
| `consumers/` | Baseline, diagnostic and candidate app copies, each with its own target |
| `cargo-homes/` | Separate copied offline Cargo homes for each consumer |
| `evidence/` | Named run logs, PNGs, trace records, source/manifest inventories |
| `tooling/` | Typed Rust staging/trace analysis only if existing machinery cannot do it |

No path dependencies. A modified 0.30.13 archive has a new recorded checksum in
only its disposable registry/lock; it is explicitly not an authentic published
replacement. Package through the existing archive/index verification approach,
never publish or invoke release/version preparation on the production branch.
Optional dependency resolution failures remain visible; no guessed dependencies.

Use offline locked Cargo, one job, NEXTEST_TEST_THREADS=4 and the capped recipe.
Each command uses short fresh scratch YORI_HOME/YORI_APP_HOME/YORI_CONFIG_HOME;
unset CARGO_TARGET_DIR. Do not repoint invoking HOME/CODEX_HOME. Existing smoke
children deliberately use cleared environments and child-only scratch homes,
private Xvfb or headless Sway, private Fcitx/Mozc and session bus. Preserve this
existing isolation rather than using a desktop IME or display. No installed
agents run. Artifacts and compiler outputs stay on disk beneath this subtree.

## Candidate scheduling correction for review

Propose an X11-only queue service boundary before dequeuing/filtering each new
X event, not a new app acknowledgement or permission flag. Native XIM remains
on the event-loop thread. Public APIs and Wayland implementation stay unchanged.

Reuse the toolkit's existing `WakeSender` and `PeekableReceiver` primitives for
IME requests. A request wakes the event loop, and `has_pending` includes IME
work. This is scheduling, not evidence that the work completed. IME lifecycle
events retain their existing FIFO channel and meaning.

Extract current request/event handling into focused dependency modules. The
service state is `Requests` or `Callbacks`; it survives yielding. An invocation
processes at most a named work budget of 64 queue entries. The budget is a
fairness bound, not a window-history cap, timeout or input rejection policy.

1. Drain requests FIFO until empty, then callbacks FIFO until empty. Requests
   created by callbacks wait for the end of that callback phase, preserving the
   current requests-before-callbacks ordering and callback FIFO. Do not coalesce
   false/true or position requests and do not fabricate lifecycle events.
2. If callback handling queued more requests, service another requests/callbacks
   round before admitting any X event. Enabled-triggered reset follows this same
   rule; native permission alone never releases this boundary.
3. On budget exhaustion return `Yield`, retaining the phase and pending work.
   Leave the next X event in Xlib's queue: do not dequeue, filter, copy a Generic
   Event cookie, put an event back or drop a key. Finish other event-loop work
   and schedule the next iteration through pending/wakeup state.
4. Return `Quiescent` only after both queues are observed empty. Only then may
   the event loop dequeue and process one X event. Existing post-X IME handling
   uses the same service implementation; never dispatch the next X event while
   it reports Yield. Each `drain_events` call has one shared budget so repeated
   rounds cannot hide an unbounded feedback loop inside a single iteration.
5. Requests from user/redraw/AboutToWait callbacks are included by the next
   iteration's pending check. Cross-thread requests arriving after quiescence
   belong to the next service boundary; no atomic ordering across unrelated
   concurrent send/X arrival is claimed.

An application continuously generating resets can postpone native input, but
cannot monopolize one service call or have its reset silently skipped. Exit
and other loop work still run. This is not a claim that hostile infinite
feedback terminates. Missing IME contexts retain existing request handling.
Destroyed-window handling is not broadened; E1 owns the separate attribution bug.

## Bounded native observation

Use a separate diagnostic archive, with identical instrumentation in diagnostic
baseline/candidate. Per EventProcessor, retain at most 4096 fixed-size records
and a saturation/overflow marker; no mutable global trace. Records contain only
sequence number, request kind/allow boolean, lifecycle variant, phase, yield,
key-event kind, native allowed boolean and whether XFilterEvent filtered it.
No character, keycode, text, argv, UUID, clipboard or raw window identifier.

Record queue handling and native filtering from the real functions, not a
replayed model. Trace-only code must not dequeue extra entries or add requests.
Flush at final per-loop recorder teardown to a create-new PID-named file beneath a compile-
time diagnostic output directory in this subtree. No per-event disk I/O, sleep
or external contact. Overflow/missing flush/write failure makes the trace
inconclusive, not success; preserve stderr and available evidence. Graceful
smoke cleanup normally runs teardown, but killed-process trace recovery is not
guaranteed. Record the observer effect: diagnostics do not replace an unchanged
uninstrumented baseline or candidate run.

## Execution gates and finite run plan

No builds, native launches or baseline execution occurred during this inspection.
Design approval precedes staging/code; exact instrumentation/candidate diff and
input provenance receive independent review before their native execution.

1. Build/check availability in the private baseline consumer; no installs. Once
   setup is approved, run the unchanged native smoke once on pristine X11 and
   once on pristine Wayland, separately named. Preserve both outcomes. A failure
   before typing is a setup failure, not the `nいほん` reproduction.
2. If X11 actually reproduces, run trace-only X11 baseline once to test the
   hypothesized Apply(false) → Disabled → pending true → unfiltered key ordering.
   If it passes, reports a different failure or lacks the trace, report that
   divergence; do not repeat until the desired failure appears.
3. Implement/review the scheduler candidate and focused package tests: callback
   queues true; Enabled queues another false/true cycle; FIFO request/event
   preservation; work-budget yield with next key untouched; no-X wakeup; exit
   while feedback remains; absent/destroyed context. Tests use actual queue
   service helpers, and remain secondary to native typing evidence.
4. If diagnostic baseline supports the hypothesis, execute diagnostic candidate
   X11 once. Require lifecycle/reset completion before the first native key,
   unchanged smoke assertions and no trace overflow. Unexpected outcomes stop
   this candidate for diagnosis/re-review, not a broader retry.
5. With reviewed code and successful diagnosis, run uninstrumented candidate
   X11 once and Wayland once, unchanged smoke and frozen app/backend inputs.
   Maximum planned native invocations: six, each purpose separately named.
   No unnecessary run if an earlier gate fails; no pass by repetition.

Exact per-consumer recipe after approval, with its private environment:

```sh
YORI_SMOKE_MATRIX=ime YORI_SMOKE_SHOTS=<unique-evidence-directory> \
  scripts/capped.sh scripts/app-smoke.sh x11 1 \
  handover_native_ime_recovers_after_review_reopen_and_focus_return
```

Use `wayland` only for the two separately approved regression runs. The existing
smoke retains composition PNGs via YORI_SMOKE_SHOTS and failure captures through
its panic cleanup. Verify files survive cleanup, record hashes/sizes and inspect
the image rather than infer literal text from byte count alone. Baseline
failures remain first-class evidence. Candidate success requires exact clipboard
`にほん` after reopen/focus return and raw source bytes exactly `x`.

## Preflight observations and limits

Read-only discovery finds Xvfb, Sway, Fcitx5, dbus-run-session, xdotool, xprop,
xclip, Cargo/Rust and just available. The installed fcitx5-mozc package lists
`fcitx5-mozc.so`; runtime initialization remains untested. Disk has approximately
399 GiB free; /tmp has approximately 7 GiB, so build outputs must stay on disk.
No new system package is requested. Existing E1 optional-adwaita resolution
failure is not treated as this full-app consumer's result; check its actual
offline availability before large compilation.

Process death, disk/write errors and missing packages fail their named phase;
they never cause fallback to a live service/cache/provider. Only this run's
recorded children are cleaned up. No network behavior or persisted protocol
changes are introduced. No platform completion, cold initialization, lifetime
isolation or E1 success is implied by this test.

## Review

Volta and the coordinator approve pristine setup/build and one unchanged X11
plus one unchanged Wayland baseline, subject to recorded provenance/isolation.
See [independent review](agent-handover-typing-experiment-review.md). Diagnostic
implementation is now approved; diagnostic native execution and scheduler code
remain held for exact-diff review. Actual
baseline and diagnostic evidence must justify the candidate before adoption.
Pending checks must include callback-only pending work and wakeups, not only
request-channel notifications, and preserve phase/FIFO across budget yields.

Staging is confined to the new typing subtree. Offline locked metadata passes;
resolution selects authentic registry winit 0.30.13, and its extracted source
matches the retained archive. The copied backend SHA-256 is
`ea1cb308944bebe5d5bb65131ec308a373532260b378f1927d24000dcdd192b3`.
The unchanged native smoke SHA-256 is
`d69534d66c17910ec50653aa2d13ae943e75f59cab447adaa7b2385679bdeb9e`.
Current app-source before/after manifests match the consumer. Pristine workspace
smoke compilation passed offline in 5m45s, using separate copied native caches
and sccache disabled. No dependency was removed or downloaded.

## Pristine baseline evidence

Both independently approved invocations ran exactly one ignored native smoke,
with 83 other tests filtered out. The unchanged consumer/app/backend were used
for both; no diagnostic instrumentation or scheduler patch was present.

- X11: **failed once, 12.86s**, exit 1, timing out after 10s at the first native
  Japanese commit. The retained failure PNG was visually inspected and shows
  `nいほん` and ten bytes. This reproduces the reported first-commit failure,
  rather than merely an unrelated setup failure. Subsequent reopen/focus and
  final source-byte assertions were not reached; do not claim those passed.
- Wayland: **passed once, 3.43s**, exit 0. Both exact clipboard `にほん` checks,
  reopen/focus return and final raw source bytes exactly `x` passed. Its existing
  screenshots are precommit composition captures, not the final clipboard oracle.
  They show composition within the selected initial brief; text equality is
  established by the unchanged smoke assertions, not inferred from those images.

Evidence lives beneath `target/native-toolkit/typing/evidence/`:

| Artifact | Size / SHA-256 |
|---|---|
| `baseline-x11/runtime.log` | Original complete failed run |
| `baseline-x11/shots/failed.png` | 42136 bytes; `6e4855a56df2b3c30faed7e9acd2e6ff43c47d889a301b2054a59267492d46d9` |
| `baseline-x11/shots/smoke-handover_native_ime-native-composition.png` | 42165 bytes; `60666f2ac2fbd14e464441ae87bef66e5f001aa88378009ff1ede36b13f4ea26` |
| `baseline-wayland/runtime.log` | Original complete successful run |
| Both `baseline-wayland/shots/` composition PNGs | 44089 bytes each; `d96a47682a87cc13c9fc9dc6ee6645b4b9ee5783bab4ad0e3901bcbfc5ea4834` |

Images survive harness cleanup. The built app SHA-256 is
`3d7b87625dce75ac6c6eda89407ef71d3398aad854c5107bff9a8d31d0523446`.
Per-run source and manifest checks pass, binary hashes match between backends,
and production manifest/lock/smoke/recipe hashes remain unchanged. The frozen
source inventory SHA-256 is
`40cffdc972da870e7f6ca1fe63b666f5610d00b44a580002c9d7fb1a091d1c06`.

The native ordering hypothesis remains unproven without trace evidence. These
two baselines consume two of the six distinct planned native invocations; no
baseline retry occurred. Diagnostic exact-diff review is next, not a scheduler
implementation or a claim of lifetime isolation/platform acceptance.

## Diagnostic preparation

The independent review approves bounded trace-only implementation, not native
execution. The sender and processor share a recorder owned by their event loop;
no mutable global or new wake/queue consumption is introduced. Actual send
completion is separate from later request handling and sampled filter permission.
The [trace evidence record](agent-handover-typing-trace-evidence.md) describes
the exact fields, completeness rules, local archive and preparatory tests.
The approved diagnostic ran once and reproduced the failure; its complete
718-record trace is recorded in the linked evidence. No candidate implementation
has occurred.

## Concrete candidate checkpoint after diagnostic

**Independent design review approved disposable implementation and focused tests;
native execution remains gated on exact-code/package review.** The
diagnostic observed Sent Allow(true) at sequence 322 inside Disabled delivery,
then a pressed native key with allowed=false at 327, unfiltered at 328 and
Keyboard delivery at 329. Handling Allow(true) began only at 332. This directly
supports the queue-ordering defect; attributing that content-free key to the
literal leading `n` remains an inference from the unchanged smoke and failed PNG.

Implement only in new `sources/candidate-trace/` and later
`sources/candidate/`, each with independent actual archive/consumer/cache/target.
Never modify the trace baseline, its extraction, frozen app, or existing evidence.
The proposed change is scheduling of the existing X11 IME queues, not creation
identity, stale-callback lifetime safety or permission to activate native UI.

### Dependency modules and boundary

- A focused `x11/ime/service.rs` owns both existing receivers as
  `PeekableReceiver`s, plus persisted `Requests`/`Callbacks` phase. A typed
  `next(&mut self, budget: &mut Budget)` returns one request, one lifecycle
  entry, Quiescent or Yield. It performs no native operation or app callback.
  Tests exercise this actual helper, not a separately copied scheduler model.
- The processor executes the returned item through extracted existing request
  and lifecycle handlers. A dequeued ignored lifecycle entry still costs budget.
  Existing composing guards, missing-context behavior and callback payloads
  remain unchanged. No reset request is coalesced or synthesized.
- One budget of 64 consumed queue entries belongs to each `drain_events` call,
  shared across pre-X and post-X service. Requests drain FIFO, then callbacks
  drain FIFO, then any callback-generated requests are serviced in another round.
  A callback-generated reset never interrupts the existing callback phase.
- Before `poll_one_event`, service must report Quiescent. Yield preserves phase
  and buffered queue entries, returns from the drain and leaves the next X event
  untouched in Xlib. Do not dequeue/copy/put back an event or GenericEvent cookie.
  Post-X service uses the same helper and remaining budget. Before accepting
  another X event, lifecycle delivery and any resulting reset round must finish.
- A callback-requested exit returns to the existing exit path without admitting
  another native event. Yield permits ordinary user/redraw/AboutToWait work and
  the existing exit check; it is not an unbounded feedback loop in one iteration.

### Wake and pending contract

Use the existing `WakeSender`/calloop Ping for **both** IME requests and lifecycle
notifications, including callbacks produced without another readable X event.
Create/register the existing poller/waker before IME construction, extracting
that setup into a small helper rather than enlarging the old constructor.
Creating/registering the poller does not dispatch X events or lifecycle callbacks.

`has_pending` includes both IME receivers, not only X/user/redraw work. The
implementation refines continuation to the buffered item itself: Yield is
returned only after finding an item that cannot fit the remaining budget.
Thus Yield implies pending without a redundant continuation flag. Exactly 64
consumed entries followed by empty queues is Quiescent and may admit native
input; exhaustion yields only when more queued work exists. A yield schedules
another iteration through the pending/waker mechanism. Peeked items
remain FIFO and are consumed only by the service helper. Requests from user,
redraw and AboutToWait therefore cannot leave the loop asleep indefinitely.
No timer, delayed enable, extra input, app permission workaround or change to
Wayland is proposed. Cross-thread arrivals after an observed empty boundary are
handled at the next boundary; no impossible atomic native/producer ordering is
claimed. Infinite feedback may delay input but cannot monopolize one drain call.

### Required candidate checks before runtime

Exercise Disabled→true; Enabled→another false/true reset; FIFO across phase
changes and multiple budget yields; exact-budget boundary with the next native
dequeue untouched; request-only wake; callback-only wake with no X events;
exit during callback feedback; absent/destroyed-context handler behavior. Tests
must use the actual queue helper and admission boundary. Keep original native
smoke/assertions and frozen app/backend byte-identical.

After code/diff/package review, the remaining planned native invocations are one
diagnostic candidate X11, then one uninstrumented candidate X11 and one Wayland.
Require complete lifecycle/reset servicing before the relevant next key, exact
Japanese clipboard assertions and source isolation; no retry-to-pass. Candidate
success would establish only this bounded Linux regression, not lifetime safety.

Implementation, package identity and focused-test evidence are recorded in
[the candidate checkpoint](agent-handover-typing-candidate-evidence.md).
