# Independent handover app review

Date: 2026-12-20. Status: **Changes requested** for native platform semantics.
Latest assessment: [dedicated-editor design review](#dedicated-editor-design-review).
Separate [model-only ownership review](agent-handover-editor-ownership-review.md)
approves stable draft identity/pinned-source/snapshot work only; native lifetime
implementation remains held on the recorded findings. B4 now requires
lifetime-safe support preserving normal window availability, rejecting
reuse/cap refusals; B3's conditional dedicated-window UX approval remains.
The original overlapping-reset trace is corrected at source level; native
availability and cross-platform isolation acceptance remain open.

Scope: handover app only, against [M10e](../gates/M10e.md),
[the design](agent-handover.md) and [S-181](agent-handover-scenarios.md).
No production edits. Daemon review and the separately owned confirmed-start-
before-listing slice are excluded. Preview was neither inspected nor touched.

The [complete earlier review history](agent-handover-app-review-history.md)
preserves every finding, intermediate resolution and evidence qualification.
It was moved intact apart from its heading/status to keep each artifact
below 400 lines. This document owns the current assessment, not a rewrite
of historical evidence.

## Earlier checkpoint: overlapping-reset finding

### P1 — a previous Enabled acknowledges a newer requested reset

**Confirmed from the integration at this checkpoint**, not just isolated Composition.
Inspected `composition.rs` checkpoint: 2026-12-20 03:10:43 UTC;
`ime.rs`: 03:07:30 UTC. This is a source-level ordering defect, not a
claimed native-backend reproduction.

Evidence:

- `crates/app/src/ui/handover/composition.rs:89`: Disabled sets
  `disabled_acknowledged=true` and pending AwaitingEnabled.
- `crates/app/src/ui/handover/composition.rs:69`: another context change
  reuses that flag to choose AwaitingEnabled.
- `crates/app/src/ui/ime.rs:107`: when stale and `ime_allowed==Some(true)`,
  the app calls `set_ime_allowed(false)` and then `set_ime_allowed(wanted)`.
  It updates `ime_allowed` to the requested value immediately at line 113.
  It does not inform Composition that another disable/enable was requested.
- `crates/app/src/ui/handover/composition.rs:96`: any Enabled received
  while AwaitingEnabled clears quarantine to Idle. There is no association
  with the disable/enable request that the app most recently issued.

Concrete ordering with requested state still true:

1. The app requests reset one: false then true. `ime_allowed` is true.
2. Disabled one arrives; Composition acknowledges it and awaits Enabled.
3. Before Enabled one arrives, the review context changes again.
4. Composition reuses the acknowledged-disabled flag, remaining AwaitingEnabled.
5. `sync_ime` sees stale plus requested true, so issues reset two: false/true.
6. Enabled one arrives. It clears AwaitingEnabled to Idle immediately.
7. A Preedit/Commit before Disabled two is now accepted for the new context,
   although reset two has not been acknowledged. If that is an old-context
   queued event, it can reach a replacement review or ordinary terminal.

The question's first Enabled therefore **can release quarantine before the
second reset acknowledgement** in the inspected source. Neither the adapter
nor current tests prove a backend ordering that makes step 7 impossible.
Do not infer such an ordering from synthetic smoke passes.

### Contrast: non-driving false-to-true reuse

If hiding review requested false only, Disabled has been acknowledged and
`ime_allowed` remains false, reopening review issues true only. Reusing
AwaitingEnabled is correct for this ordering: there is no second disable
request whose acknowledgement must precede acceptance. The new
`disabled_acknowledged` flag resolves the earlier P2 for that case.

The integration currently treats these cases alike inside Composition even
though `sync_ime` emits different native requests. The pure
`acknowledged_disabled_survives_reopen_and_focus_return` regression models
the valid reuse case, but cannot prove the true-requested-state case.

### Required correction and evidence

Coordinate the request plan and acknowledged native state in one place:
reuse an existing disabled boundary only when the adapter actually reuses
it; otherwise keep quarantine until the new requested reset is acknowledged.
Serialize/coalesce resets or track their outstanding phases so an earlier
Enabled cannot acknowledge a later request. Simply changing one boolean
without considering already queued callbacks is insufficient.

Add an adapter/App-level regression that records the actual native calls:
reset one → Disabled one → context change with requested state true →
reset two → Enabled one → queued text → Disabled two → Enabled two.
Queued text must remain discarded until the correct boundary. Contrast
requested false → acknowledged Disabled → context change → true only,
which must accept fresh text after Enabled without waiting for an extra
Disabled. Include initial-disabled and focus/reopen variants, and preserve
the direct-Commit-without-Preedit protection.

## Injection adapter assessment

**Accepted at source-review level for source separation**, independently
of the native request-coordination defect above.

- `InputMethods` stores separate native and injected Composition values;
  `of(origin)` routes lifecycle and text to only the named origin.
- `crates/app/src/ui/automation_ime.rs:7` parses explicit injected events
  and calls the same `ime_event` path with Origin::Injected. Native callbacks
  enter with Origin::Native. Neither uses direct pending-state clearing.
- Context changes synchronize both sources, while each source acknowledges
  its own reset. The cross-origin regression checks that one source cannot
  acknowledge or overwrite the other's pending composition/marked text.
- `crates/app/tests/smoke/handover/composition.rs` explicitly acknowledges
  the injected stream with Disabled/Enabled. Queued old events are supplied
  before that boundary; fresh direct Commit follows it. This is legitimate
  modeling of the injected stream, not a production-guard bypass.
- Automation focus now uses the same `sync_input_focus` helper as native
  focus. The adapter's explicit acknowledgements cannot establish whether
  a real native backend emits or orders its callbacks correctly.

## Earlier findings: current disposition

- **Destination-ID P1: resolved at source level.** The review retains exact
  machine/session/terminal identity, and Show/Paste reject a rebound pane.
  No contrary change was part of this scoped review.
- **IME simple delayed Commit and queued nonempty update: corrected in the
  state machine**, but full isolation remains subject to the open native
  request-coordination P1 above.
- **Cancellation without an old Commit P2: corrected.** Completion uses
  lifecycle acknowledgements rather than waiting for a phantom Commit.
- **Idle direct-Commit P1: corrected at source level.** Every context change
  fences input, even without preedit or after a prior accepted Commit.
- **Already-disabled reopen P2: corrected for true boundary reuse**; the
  newly identified request/acknowledgement mismatch prevents blanket approval.
- **Idle unsolicited Disabled:** remains distinct from a requested context
  reset. The tests preserve direct input after an unsolicited idle event.

## Verification and limitations

Reviewer checks use scratch `YORI_HOME`, `YORI_APP_HOME`, `YORI_CONFIG_HOME`
and `NEXTEST_TEST_THREADS=4`: formatting and diff checks only. No production
files, live services, credentials or provider agents were changed/accessed.
No publication, push, merge, commit, installation or cleanup occurred.

Earlier coordinator-observed builder evidence: final packaged **52/52
focused tests passed**, including the then-newest reset regressions. Later
builder verification records describe additional package/library/smoke
results; those are not independent reviewer execution and do not prove
this newly traced adapter ordering. All historical evidence and its scope
remain in the history artifact and the builder's verification record.

This reviewer has not run the current integrated unit/smoke suite or native
IME backend matrix. Source acceptance of individual corrections is not
runtime acceptance or owner stage sign-off. Native Disabled/Enabled emission,
ordering, fresh-input recovery and queued-input isolation remain required
on supported backends; injected lifecycle events are not native evidence.

## Independent serialization design review

**Approved for implementation**, with the phase guards and evidence below.
Reviewed `agent-handover-ime-reset.md:10` through its regression requirements
at the 2026-12-20 03:16:11 UTC checkpoint. This is technical design approval,
not a new owner decision, implementation acceptance or closure of the P1.
The parent's independently stated callback guards agree with this review.

The design addresses the confirmed request/acknowledgement mismatch:

- `agent-handover-ime-reset.md:17` permits only one outstanding transition.
  Reset requests false, waits for Disabled, then requests true when wanted.
  The requested-state boolean can no longer create overlapping reset pairs.
- `agent-handover-ime-reset.md:23` keeps a context change during enabling
  quarantined. Enabled one causes another disable, not release. This changes
  the defective ordering above: reset two is issued only after Enabled one.
- `agent-handover-ime-reset.md:29` correctly reuses an observed disabled
  boundary while actually disabled, including non-driving hide/reopen.
  Initial unknown state is not an acknowledged boundary. Initial enabling
  must finish before a required reset; its Enabled must not release that reset.
- `agent-handover-ime-reset.md:20` coalesces changes during disabling;
  changes during enabling retain the need for a subsequent boundary even
  after several context changes. Latest desired state controls re-enabling.

Implementation obligations, including the parent's explicit guards:

1. A stale Enabled while Disabling cannot release quarantine, alter the
   outstanding request or trigger true. Unexpected callbacks must not
   manufacture readiness. Test these against the production adapter.
2. If desired becomes false while Enabling, its Enabled cannot release input:
   request false and remain quarantined. Disabled with latest desired false
   must not auto-enable. Reopening after that acknowledgement requests true
   only; reopening before it must wait. Cover focus return in both orderings.
3. Native lifecycle handling must consult the adapter before passing a
   releasing Enabled to Composition. Injected acknowledgements never update
   native phases. All actual `set_ime_allowed` calls use this one coordinator;
   do not retain the old unconditional pair alongside the new model.
4. Record the exact call plan used by the App's native-call execution path,
   not a parallel test implementation. For the primary regression require:
   reset one → false → Disabled one → true → context change → Enabled one
   → false → queued Preedit/direct Commit discarded → Disabled two → true
   → Enabled two → fresh direct Commit accepted. Also assert no extra calls
   during coalesced changes or valid disabled-boundary reuse.

No additional design blocker was found with those guards. "Matching Enabled"
means an expected adapter phase, not a native request ID: callbacks carry no
such identity here. Serialization is a source-level correction, not proof
that every backend emits acknowledgements or excludes all unexpected event
orders. Real emission, ordering and recovery still require the native matrix.

At this review checkpoint, `crates/app/src/ui/ime.rs:107` and
`crates/app/src/ui/handover/composition.rs:96` still contain the previously
reviewed implementation. Goodall is implementing the approved design;
this is in-flight integration, not a new defect or a completed correction.
The original P1 stays open pending current implementation and trace review.

Parent reports 1,232 unit tests and six synthetic smoke checks on each of
X11 and Wayland passing. These were not executed by this reviewer and do not
prove native callback behavior or the proposed serialization implementation.
This pass reviews design and existing call sites only; no production edits,
builds, app launches or native backend tests were performed.

## Serialized implementation review

Reviewed 2026-12-20: `crates/app/src/ui/ime_reset.rs` checkpoint 03:26:35 UTC,
`crates/app/src/ui/handover/composition.rs` 03:26:12 UTC and
`crates/app/src/ui/ime.rs` 03:23:33 UTC. The platform observations are restated
in [Remaining native semantics](agent-handover-ime-reset.md#remaining-native-semantics).
These findings supersede the earlier checkpoint's current-status statements;
the full reasoning and prior approvals remain preserved above and in history.

### Original overlapping-reset P1: corrected at source level

`crates/app/src/ui/ime_reset.rs:62` serializes the request plan. A changed
context during Enabling retains quarantine; its Enabled requests another
disable rather than releasing text. Enabled during Disabling cannot release
the guard (`ime_reset.rs:93`). Latest desired false prevents automatic enable.
`crates/app/src/ui/ime.rs:114` is the single native request execution site.
`crates/app/src/ui/handover/composition.rs:49` keeps injected lifecycle events
separate from the native coordinator. These are accepted source corrections,
not proof of the native lifecycle contract assumed by the state machine.

Eleven tests in `crates/app/src/ui/handover/composition/reset_tests.rs` exercise
the production coordinator with Composition, recording returned request plans.
They cover the overlapping trace, reuse, coalescing, desired false, unexpected
callbacks and delayed surface availability. They do not execute native calls
or prove that native lifecycle events acknowledge those calls.

### P1 — composition-start events cancel fresh input after a context change

Evidence: `crates/app/src/ui/ime_reset.rs:49` retains context invalidation
while Enabling. At `ime_reset.rs:93`, Enabled then reaches `advance`, whose
changed branch at line 69 requests false and quarantines input. This follows
the approved serialization model but conflicts with actual backend semantics.

Independently inspected pinned dependency source, version recorded in
`Cargo.lock:5001`: macOS emits Enabled when marked-text composition starts;
allowing IME alone does not emit it. Windows emits Enabled on composition
start and Disabled on composition end, rather than acknowledging each
permission request. These observations agree with the repository addendum;
neither is a native macOS/Windows execution result.

Concrete source trace: request true before any composition → open/change
review while Enabling → user begins a fresh composition → Enabled → app
requests false and discards that composition's events. Opening/reopening
review can therefore cancel the first deliberate composition, not merely
wait for a background permission acknowledgement. Initial-unknown tests at
`reset_tests.rs:77` currently require this extra false/true cycle.

Required correction: independently review a design that distinguishes native
permission state, actual composition lifecycle and old-context invalidation.
It must preserve first deliberate input as well as rejecting stale text;
requiring a sacrificial first composition is not accepted behavior. Document
which real platform operation establishes the necessary input boundary.

### P2 — X11 first-input corruption remains an availability blocker

Evidence: `crates/app/src/ui/ime_reset.rs:82` produces the true request while
processing Disabled; `crates/app/src/ui/handover/composition.rs:182` executes
it inside that callback. Pinned X11 source processes an X event, drains IME
requests, then drains lifecycle callbacks. A true request issued in Disabled
handling therefore misses that iteration's request drain. A subsequent key
can be processed while IME remains disabled and bypass native composition.

`crates/app/src/ui/window_events.rs:220` routes ordinary KeyboardInput to
the key handler; `crates/app/src/ui/handover/input.rs:72` permits ordinary
editing while the IME guard is quarantined. This explains a route for the
literal first letter; it is not evidence that private text reached the PTY.
The builder reports `nいほん` instead of `にほん` in the native smoke defined
at `crates/app/tests/smoke/handover/native_ime.rs:25`. The ordering above is
consistent with that report, not an independently instrumented reproduction.

Required correction: establish actual native request processing and preserve
the first intended composed character across reset. Redraw, an event-loop
wakeup, extra user keystrokes or elapsed time alone do not prove processing.
Keep the immediate first-input assertion; do not hide failure with warm-up
after opening review, a timeout, fabricated lifecycle events or weaker text
expectations. Existing pre-review warm-up does not verify cold initialization.

### Construction default and safety acceptance boundary

The pinned API documents that a newly constructed window initially disallows
IME. `crates/app/src/ui/surface.rs:39` creates the native window; the reviewed
app has one permission-request site, at `crates/app/src/ui/ime.rs:117`.
It is legitimate to model known false for a genuinely fresh, never-enabled
window. This is a construction invariant, not an invented Disabled callback.
It cannot prove completion of a later false request, drainage of queued text,
or readiness after any true request. Changing the initial phase alone does
not resolve later context changes during an outstanding enable.

Serialization prevents the previously reviewed overlapping request plan.
However, lifecycle events carry no request identity and the backend evidence
does not establish a universal request-correlated drainage barrier. No new
native retargeting exploit was reproduced in this pass; full safety acceptance
remains blocked on an evidenced platform contract, not on an asserted leak.
The earlier technical design approval is not approval to weaken isolation or
fresh-input behavior. Goodall's next corrective design needs independent
review before changing these semantics; the parent has relayed the findings.

### Evidence limits

This review inspected source, the eleven tests and pinned dependency code;
it executed no unit, integration, smoke or native backend tests. Builder test
counts and reported Wayland native success remain attributed evidence, not
reviewer execution or proof of other platforms. The addendum's runtime
verification boundary excludes later daemon login-environment changes from
earlier smoke coverage. This pass makes only the review-document edit; no
production, dependency, Preview, service or credential changes were made.

## Dedicated-editor design review

**B3 owner approval received and verified** in `docs/gates/M10e.md:74`.
It approves the dedicated review-window UX conditionally, not every native
lifetime policy or a new compatibility restriction. Reviewed
`agent-handover-native-editor.md` at its 03:58:39 UTC checkpoint on 2026-12-20.
**Changes requested before production implementation.**

### Accepted direction: prevent retired editor IDs from being rebound

`agent-handover-native-editor.md:54` retains active and retired editor IDs
for the process lifetime; line 66 guards both ordinary and review creation.
Line 81 removes the active recipient before releasing the native surface.
Line 87 permits an ever-review ID to reach only its still-active ReviewId.
Together these rules prevent an already-labelled old editor callback from
entering another review or an ordinary window, even if the numeric ID recurs.
No guessed drainage, fabricated IME acknowledgement or retained hidden
native window is needed for that limited app-routing guarantee.

Reserving capacity before creation and retaining IDs after later initialization
failure are sound requirements. Explicit editor-only dispatch, immutable
source/target identity, stable ReviewId across reinspection and immutable
delivery snapshots preserve the intended ownership model. Native attribution
before WindowId assignment and first-input availability remain unproven.

### P1 — new editors can inherit an earlier ordinary window's native ID

`agent-handover-native-editor.md:54` remembers only ever-review IDs; line 71
rejects active bindings and those IDs, not retired ordinary IDs. A closed
ordinary window's ID may therefore be accepted as a new editor ID. Any old
buffered ordinary input with that value is indistinguishable from new editor
input after registration and can contaminate the reviewed brief.

This is the reverse direction of the already-covered editor-to-terminal
collision. It follows from the proposed membership rules and the previously
inspected ID-only native queues, not from a native reuse reproduction.
Require an evidenced prior-lifetime boundary for incoming editor IDs too,
or a conservative history policy covering that direction. An application
generation assigned on receipt does not recover the lost provenance. Any
expanded history must have its own bounded-capacity and availability policy.

### Owner decision required — native reuse can block ordinary windows

`agent-handover-native-editor.md:60` proposes 1,024 review IDs per process;
lines 98 and 110 explicitly allow reuse refusal, including ordinary windows.
The design honestly reports the cost, but calling the cap a technical bound
does not approve its user-visible consequences. Reuse may refuse the next
review or an unrelated terminal window well before that cap. No measured
compatibility evidence establishes acceptable repeated-open behavior yet.

Raise the policy in M10e Open during build and obtain the owner's answer:
may ambiguous native-ID reuse or exhausted lifetime-history capacity prevent
further reviews and, on collisions, ordinary-window creation for this run?
B3's conditional UX approval does not supply that additional decision.
If accepted, report actual refusals and unsupported behavior; do not claim
platform completion from fail-closed routing tests alone.

### Required next checkpoint

Resolve both design issues before implementation approval. Preserve the
no-retry-loop, no-fallback, no-eviction and no-hidden-window rules. A genuine
creation-lifetime identity carried through native buffering would avoid the
retirement policy's reuse refusals, but no such mechanism is established here.
Neither alternative is approved by implementation convenience. This pass
reviews the document only; no production code or native tests were run.
