# Handover native input-method reset coordination

Date: 2026-12-20. Status: **Implemented; native acceptance blocked by independent review**.
This refines [the handover design](agent-handover.md), not owner scope.
The [independent finding](agent-handover-app-independent-review.md) shows why
an acknowledged Disabled alone cannot identify a newer requested reset.

Approval recorded 2026-12-20 within locked M10e: this is technical review,
not a new owner decision. Enabled while disabling must never release input;
desired false must never trigger re-enable; unexpected callbacks fail closed.
The final implementation remains subject to independent code review and the
native-platform acceptance gap below.

Volta's independent design review also approves the same guards (recorded in
[the review artifact](agent-handover-app-independent-review.md)). Implementation
now routes native requests and callbacks through one coordinator; adapter-plan
tests invoke that production coordinator and composition guard together.
Context invalidation is retained even before a native surface is available.
Code-review acceptance remains pending; these are not native backend results.

Latest coordinator-relayed review, 2026-12-20: the specific overlapping-cycle
trace and source separation are corrected, but the generic acknowledgement
model is not accepted. On macOS/Windows, Enabled may start fresh composition;
the dirty-enabling branch then cancels that fresh input. X11 also has the
observed first-input failure below. Earlier design approval is retained as
history, not current acceptance of those native behaviors.

Winit's documented initial IME permission is disallowed. That is a legitimate
initial permission value, not an acknowledgement of any later reset. The
implementation's unknown-initial model and tests must not be treated as a
requirement to wait for or cancel the first real composition.

## Request and acknowledgement ownership

A focused native adapter owns the requested/acknowledged lifecycle, rather
than independently issuing false/true pairs from `sync_ime`. Its phases are
initial, disabled, enabling, enabled and disabling. It retains the latest
desired allowed state and whether a context changed after enabling began.
Only this adapter produces native `set_ime_allowed` calls. Synthetic lifecycle
events remain in their separate composition state and cannot acknowledge it.

At most one native transition is outstanding. An enabled context that needs
a reset requests false only. The actual Disabled callback acknowledges that
boundary, then requests true only if the latest context wants input. No true
request is issued before Disabled. A context change while disabling is
coalesced into that pending boundary; all text remains quarantined.

A context change while enabling marks a further reset necessary. The pending
Enabled callback does not release composition quarantine: it triggers a false
request instead. Only the following Disabled and matching Enabled release
input. Thus Enabled one cannot acknowledge reset two, and callbacks queued
between them cannot reach a new draft or the terminal.

If the adapter remains disabled, an acknowledged Disabled is reusable: opening
another context requests true only, and that Enabled releases quarantine.
No second Disabled is awaited without a corresponding request. Initial state
does not fabricate an acknowledgement: an observed initial Disabled is reusable;
otherwise enabling first must complete before a requested reset is serialized.
An unsolicited idle Disabled remains different from a context reset.

The composition guard continues to fence every context change, even Idle and
direct Commit without Preedit. The adapter tells it when a new disable is
requested and only supplies a releasing Enabled when the request sequence is
settled. It never infers readiness from text, elapsed time or automation.
Absent native acknowledgements, native input remains quarantined; ordinary
keyboard editing is not used to bypass that boundary.

## Regression evidence required

Tests record the exact native call plan consumed by `sync_ime`, alongside
composition routing, not a duplicate model of what the adapter might do:

- Enabled → context reset → false → Disabled → true → context reset →
  Enabled one → false → queued direct Commit discarded → Disabled two →
  true → Enabled two → fresh direct Commit accepted.
- Desired false → false → Disabled → reopen → true only → Enabled → fresh
  direct Commit accepted; no phantom second disable, including focus return.
- Initial Disabled before opening, initial unknown state, and unsolicited
  idle Disabled are distinguished; no inferred acknowledgement.
- Multiple context changes while disabling coalesce without extra transitions;
  changes while enabling cannot release queued Preedit or direct Commit.
- Native and injected lifecycle acknowledgements remain mutually isolated.

Existing focused/library/synthetic smoke checks must be repeated. Real native
IME emission/order/recovery on X11, Wayland, macOS and Windows remains an
explicit acceptance gap, not established by the injected adapter.

## Implementation checkpoint

**Ready for independent source review, 2026-12-20.** The serialized adapter,
its integration and the eleven adapter-plan regressions are implemented;
they are not awaiting further implementation before review. Review the
current `ui/ime_reset.rs`, `ui/ime.rs`, `ui/handover/composition.rs` and
`ui/handover/composition/reset_tests.rs` together. The full library and
focused results below cover this version. Native first-input recovery is
a separate unresolved acceptance issue, not a reason to delay source review.

The native coordinator is `crates/app/src/ui/ime_reset.rs`. InputMethods applies
its boundary decisions to the native guard; `App::apply_native_ime_request`
is the only `set_ime_allowed` call site. Native callbacks consult the same
coordinator before releasing any composition. Injected lifecycle handling
cannot produce a native request or acknowledge its outstanding transition.

Eleven regression tests in `ui/handover/composition/reset_tests.rs` exercise
the production InputMethods/coordinator composition and record the exact
optional request passed to the App's execution method. They include the
reviewed two-cycle trace, coalescing, both reopen orderings, desired false,
unexpected Enabled/Disabled, initial known versus unknown state, delayed
surface availability and source separation. They do not construct a fake
native window or claim that the OS emitted these callbacks.

The initial nine-test implementation passes the focused packaged run:
61 selected tests, 8.979s. The final eleven-test version passes all 63 focused
tests in 8.999s and workspace/all-targets clippy with warnings denied in
34.38s. The full 1243-test app library suite passes in 198.855s. The six
synthetic handover smoke checks pass on each backend: X11 22.02s and Wayland
16.46s, one run each concurrently through the repository harness. Commands use the final archive
snapshot, offline locked resolution, one build job, four nextest threads and
short isolated Yori homes; no manifest/lockfile or registry source changes.

A separate opt-in native-IME smoke (`YORI_SMOKE_MATRIX=ime`) uses the existing
isolated Fcitx/Mozc matrix fixture and real X11/Wayland keyboard adapters.
It deliberately supplies no injected lifecycle acknowledgements, commits
Japanese text into the reviewed brief, then tests reopen/focus recovery and
exact clipboard contents while the raw source receives only a later explicit
key. A pass is limited headless Linux evidence, not the full manual
matrix, native queued-callback race reproduction or macOS/Windows acceptance.

That native run passes on Wayland (one test, 3.34s), including reopen/focus
return and exact Japanese copy. X11 fails (one test, 16.06s): the first
reviewed commit never reaches the expected nine bytes. Its retained failure
screenshot shows `nいほん` (ten bytes), rather than `にほん`, after typing
immediately following the editor-context reset. This demonstrates partial
native composition, not a proven missing callback or a successful native
acceptance run. No guard, assertion or production behavior was weakened to
hide the failure. Native X11 first-input recovery remains an acceptance issue;
the full platform matrix and queued-native-input ordering remain unproven.
All-targets clippy after the new native fixture passes in 1.23s.

The unchanged ordinary input smoke checks (`keys_reach_program`, `layouts`,
`ime`, `basics`, exact names) pass on both backends: four tests each, X11
5.18s and Wayland 5.08s. These use the existing input fixtures; the `ime`
check injects composition events and does not supersede the native failure.

The existing real-input `input_matrix` also passes once per backend against
the same frozen runtime: X11 9.89s, Wayland 8.00s. Its JSON results report
cases 1–5, 9–13 and 17–24 passing, including native Japanese composition;
6–8 are inapplicable Linux Option-as-Alt cases, and 14–16 remain unrun
because those engines are unavailable. This run does not cover cases 25–29
or replace the failing handover-specific X11 first-input test. It establishes
that ordinary native composition works in the tested non-handover path.

Reproduction commands, run inside the disposable package copy with the
isolated homes/Cargo home and explicit scratch daemon described above:

```sh
scripts/capped.sh cargo nextest run --workspace --lib --locked --offline -j1 --no-fail-fast -E 'package(yori-app) & (test(/handover/) | test(/automation_ime/))'
scripts/capped.sh cargo clippy --workspace --all-targets --locked --offline -j1 -- -D warnings
scripts/capped.sh cargo nextest run --workspace --lib --locked --offline -j1 --no-fail-fast -E 'package(yori-app)'
YORI_SMOKE_MATRIX=ime scripts/capped.sh scripts/app-smoke.sh both 1 handover_native_ime_recovers_after_review_reopen_and_focus_return
scripts/capped.sh scripts/app-smoke.sh both 1 --exact keys_reach_program layouts ime basics
YORI_SMOKE_MATRIX=1 scripts/capped.sh scripts/app-smoke.sh both 1 input_matrix
```

The six-check handover command selects `handover_preparation`,
`handover_checked_delivery`, `handover_overlay_does_not_send_keys_ime_or_wheel_to_source`,
`closed_or_replaced_review_discards_late_ime_commit`,
`handover_focus_round_trip_discards_pending_composition` and
`closed_review_discards_direct_ime_commit_without_preedit`, using
`scripts/capped.sh scripts/app-smoke.sh both 1` with those names.

## Remaining native semantics

Inspection of the pinned winit 0.30.13 source in the disposable Cargo cache
confirms that lifecycle events are not a uniform request-acknowledgement API.
On X11, `EventProcessor::process_event` first processes the X event, then
drains IME requests, then drains IME callbacks. `set_ime_allowed` only queues
an Allow request. A true request made inside the Disabled callback is
therefore queued after that iteration's request drain; a subsequent X key
event can be processed before the queued true. The disabled path deliberately
bypasses XFilterEvent. This is a source-based explanation consistent with
the literal first `n` in the failing smoke, not an instrumented native trace.
Waking the Rust event loop or waiting for redraw is not by itself evidence
that an X event processed the queued request. No synthetic acknowledgement,
extra key, timeout or dependency-cache patch is used as a correction.

Its macOS view queues Enabled from `setMarkedText` when composition becomes
active; setting allowed true returns without such an event. Setting false
queues Disabled only if its input-method state was not already disabled.
Windows queues Enabled on `WM_IME_STARTCOMPOSITION` and Disabled at the end
of composition; `set_ime_allowed` changes the native context, not a tagged
acknowledgement protocol. These are source observations, not native runs.

Therefore serialization fixes the reviewed overlapping-request trace, but
cannot by itself prove fresh-input availability or queued-text drainage on
every backend. A pending enable may wait for real composition to start; a
context change meanwhile remains quarantined and can cancel that first
composition. No platform-specific readiness is fabricated, no dependency is
patched, and ordinary text cannot release the guard. macOS/Windows native
acceptance remains open, alongside the observed X11 first-input failure.
Any platform-adapter correction needs independent review of actual backend
semantics rather than weakening quarantine or adding a timeout.

## Runtime verification boundary

The recorded smoke results use the frozen backend from before the subsequent
login-environment-preservation change. They must not be presented as coverage
of that later backend. Future synthetic checked-start tests against the new
backend require an explicit typed stand-in login shell so they cannot read
real profiles. That fixture correction and the new backend's verification are
coordinated separately; no installed runtime or real profile is a substitute.

## Required technical correction

Permission requested by the app and native composition lifecycle must be
separate concepts. Treating Enabled/Disabled uniformly as permission-reset
acknowledgements cannot establish the cross-platform boundary in this design.
The currently exposed events carry neither a request generation nor a uniform
cancellation acknowledgement. A pure state-machine change cannot manufacture
the missing native evidence. No timeout, simulated callback, consumed first
composition or repeated smoke pass is an acceptable substitute.

The builder has raised this as a technical design blocker to the coordinator
and independent reviewer. Options require review before implementation:
platform-native cancellation/routing boundaries with real-platform tests, or
an editor-only native surface whose event identity is never rebound to a
terminal or another draft. The latter must explicitly address surface-ID
retirement/reuse and changes to the current in-window review workflow; it is
not yet a proven or approved alternative. Neither option changes the approved
checked daemon launch/delivery contract. All current work and failing evidence
remain preserved while that boundary is resolved.
