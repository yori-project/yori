# Handover app independent review history

Historical checkpoints; current status: [independent review](agent-handover-app-independent-review.md).

Scope: this app worktree only, against [M10e](../gates/M10e.md),
[the design](agent-handover.md) and [S-181](agent-handover-scenarios.md).
Implementation was actively changing during review; line references identify
the inspected checkpoint, not an immutable revision. No implementation was
edited. Preview was neither inspected nor touched. Daemon enforcement is a
separate review and is not assessed here.

## Findings

### P1 — Bind IME composition to its handover input context

Evidence:

- `crates/app/src/ui/handover/input.rs:10` routes IME solely by whether the
  current draft is shown, and stores preedit in `draft.editor.marked` at
  line 23. It has no composition ownership after the draft closes or hides.
- `crates/app/src/model/workspace/handover.rs:116` drops the draft on Close;
  `crates/app/src/model/workspace/handover/operations.rs:96` hides it on
  Show destination. Neither transition invalidates the IME input context.
- `crates/app/src/ui/ime.rs:91` resets composition for stale terminal or
  file-viewer marks, but does not inspect handover marks or a handover
  context transition. Closing the overlay over a driving terminal leaves
  `wanted` true, so the allowed-state comparison does not reset the IME.
- A following Commit falls through to ordinary terminal input at
  `crates/app/src/ui/ime.rs:77`, rather than checked handover delivery.

Concrete trace: open review over a live source, receive Preedit, click
Close brief, then receive that composition's delayed Commit. The draft is
gone, the source still drives, and the commit becomes source PTY input.
Hiding review to inspect a destination has the equivalent risk. This
violates the promise that editor input never reaches a terminal, including
when the person has not explicitly pasted a reviewed brief.

Related ownership gap: `crates/app/src/ui/handover/input.rs:94` and `:124`
process Escape, cursor movement, Enter and text without consulting
`editor.marked`. A key event delivered during preedit can close review or
mutate its buffer instead of remaining part of the IME composition.

Action: explicitly track/reset handover composition ownership when review
closes, hides, changes generation or loses its input context; discard
commits belonging to the old context rather than retargeting them. Ensure
composition keys do not independently edit/close review. Reuse the app's
IME lifecycle, not a delay or inferred readiness timer.

Required regressions: Preedit → Close → delayed Commit; Preedit → Show
destination → delayed Commit; Preedit → close/reopen → delayed Commit;
composition Enter/Escape. Prove no `Effect::Input`/PTY bytes and no change
to a replacement draft, while subsequent deliberate input still works.
The existing overlay smoke sends Preedit and Commit before closing and
does not exercise these transitions.

### P1 — Retain exact destination IDs in the review model

Evidence:

- `crates/app/src/model/workspace/handover/answers.rs:60` consumes the
  successful `Started` IDs through normal tab attachment, but retains only
  `Phase::Destination(pane)` in the draft.
- `crates/app/src/model/workspace/handover/operations.rs:72` checks only
  that this pane is Live and on the source machine before Paste.
  `show_handover_destination` at line 87 likewise focuses by PaneId alone.
- `crates/app/src/model/workspace/tabs/rebuild.rs:263` explicitly permits a
  pane's terminal to change after a structure Show: it removes the old
  pane object but reuses the same PaneId at line 277, then installs the new
  terminal at line 291.
- `crates/app/src/bridge/run/handover.rs:124` correctly retains and sends
  to the original checked target; it does not follow the pane replacement.

Consequently, after the destination pane is rebound, Show destination and
the visible-prompt confirmation can refer to terminal B while the checked
request still names original terminal A. Checking privacy/process identity
on the daemon cannot establish which prompt the app showed the person.
An example to exercise is a destination structure changed while shared,
then made private again before delivery. No claim is made here about which
daemon transition might independently refuse that sequence: the app's
visible-identity check is missing regardless.

Action: preserve the returned machine/session/terminal identity alongside
the destination PaneId. Before showing its prompt or enabling explicit
paste, require that pane to display those exact IDs; refuse on replacement
and never substitute another focused pane. No new daemon protocol is
needed for this app-side consistency check.

Required regression: start a handover, replace the target pane's terminal
while retaining PaneId and a Live status on the same machine, and assert
that neither Show destination nor Paste succeeds or emits a checked paste.
Also cover session changes and unchanged-target success. The current
missing-destination test only removes the PaneId, which misses this case.

## In-flight integration, not additional defect findings

- `Cargo.lock:5329` still selects the published `yori-client` 0.1.27.
  The bridge deliberately uses the new checked handover API. The existing
  [verification record](agent-handover-verification.md) records that the
  disposable packaged dependency is not yet supplied. That known seam is
  not reported as a new implementation bug or as a failed final gate.
- Model regressions now distinguish uncertain start from a definitive
  refusal, withdraw only the provisional pane, preserve source/review and
  prohibit retry. This review does not repeat the previously corrected
  generic failed-start mapping as an outstanding finding.
- New checked-delivery and input-isolation smoke tests are present, but
  their integrated execution is still pending. They do not yet constitute
  end-to-end acceptance evidence.

## Positive checks and limits

Static inspection found the source captured with exact pane/machine/session/
terminal/folder identity; context and Copy recheck current source eligibility;
old/unknown privacy support fails closed. Reviewed text is bounded and
control-filtered, with UTF-8-aware truncation and multicursor accounting.
Launch requests contain catalog argv rather than the brief. Brief Debug
output is length-only, and automation/saved layout omit draft contents.
Delayed clipboard answers bind window plus generation. Start/Paste are
explicit, busy states block duplicate dispatch, and uncertain outcomes do
not auto-retry. Successful paste says bytes sent, not agent acceptance.

Executed with scratch `YORI_HOME`, `YORI_APP_HOME`, `YORI_CONFIG_HOME` and
`NEXTEST_TEST_THREADS=4`: `git diff --check` and
`cargo fmt --all --check`, both exit 0. The review artifact's line count
was checked separately against the 400-line limit.

Not executed by this reviewer: integrated compilation, unit tests, clippy,
S-181, display smoke or native-platform IME checks. Findings are source-level
control-flow traces, not claimed runtime reproductions. No daemon, holder,
live service, provider agent or credential was accessed. No publishing,
push, merge, commit, installation or cleanup was performed. Re-review both
findings and run their regressions after integration; this is not owner
stage sign-off.

## Scoped re-review of the two fixes

Date: 2026-12-19. Result: destination finding resolved at source-review
level; IME finding partially resolved, with cancellation issues below.
Integrated execution remains pending the packaged API. The separately
owned confirmed-start-before-listing correction was not reviewed here.

### Destination identity — resolved, pending test execution

`model/handover/protocol.rs` now stores a `Destination` containing the
pane, machine/session place and terminal ID. `handover_started` constructs
it from the successful response, and Sending/Sent preserve that value.
Both Show and Paste call the same exact-identity check in
`crates/app/src/model/workspace/handover/operations.rs:98`, before focus
changes or paste effects. It compares Live status plus all three IDs;
no fallback to another pane or machine was introduced.

The regressions `rebound_destination_cannot_confirm_a_different_visible_prompt`
and `unchanged_destination_can_be_shown_then_explicitly_pasted`, in
`crates/app/src/model/workspace/handover/tests/operations.rs:202`, exercise
terminal/session replacement with retained PaneId, no emitted effects on
refusal, and unchanged-target success. Static inspection resolves the
reported mismatch. These tests have not been executed by this reviewer.

### IME ownership — simple delayed-commit paths fixed

Per-window `Composition` now records the draft key, invalidates pending
composition on context changes, and participates in `sync_ime` resets.
Click/key transitions synchronize immediately, focus events call
`sync_input_focus`, and IME routing synchronizes before delivery. This
fixes the originally reported simple Preedit → Close/Hide → Commit trace.
While nonempty preedit is active, handover keys no longer independently
edit the buffer or close review. Unit tests and smoke source cover these
paths, including empty preedit before the delayed commit and replacement
drafts. They remain unrun in the integrated app.

### P1 still open — a pending preedit update erases invalidation

`crates/app/src/ui/handover/composition.rs:45` treats every nonempty
Preedit as a new composition, unconditionally replacing `Pending::Discard`.
There is no acknowledged reset boundary in this state machine:
`crates/app/src/ui/window_events.rs:239` converts Disabled to empty Preedit
and ignores Enabled. An old composition's queued nonempty update therefore
has no protection equivalent to its queued Commit.

Source-level trace: sync draft A → Preedit("old") → hide/close (Discard)
→ pending Preedit("old update") → Commit("old update"). With no draft,
the update sets Idle and both events route Other; Commit reaches ordinary
terminal input. With a replacement draft, both route Editor instead.
The current tests send only empty preedit after cancellation, so they
cannot catch this trace.

This is a remaining source-level safety hole, not a claimed reproduction
with a native IME. The design's sentence declaring the next nonempty
preedit fresh does not establish that queued native events are fresh.
Keep this finding open until the input adapter preserves a real reset/
generation boundary, or native backend evidence establishes that canceled
updates cannot cross it on every supported backend. Add the queued-update
regression alongside the existing delayed-commit regression; do not simply
clear Discard upon arbitrary nonempty text.

### P2 — cancellation without Commit drops later deliberate input

`crates/app/src/ui/handover/composition.rs:48` retains AwaitingCommit after
empty preedit; `:28` changes it to Discard on Close; `:53` consumes the next
Commit regardless of whether it belongs to the canceled composition.
Disabled/Enabled currently provide no way to finish that cancellation.

Concrete trace: Preedit → empty Preedit (cancel without committing) →
Close → native Disabled/Enabled → later deliberate Commit without preedit.
That later text is silently discarded. Direct Commit is already supported
by this app's input contract and smoke inputs; a canceled composition need
not produce a Commit (`crates/app/src/ui/input.rs:23`). The same loss can
occur after closing during preedit if the reset cancels it successfully.

Resolve cancellation using the actual input lifecycle, preserving late-event
isolation without requiring a phantom old Commit to unblock new input.
Add a no-old-commit regression proving subsequent deliberate IME text works,
not just ordinary key text or a fresh nonempty preedit. Existing tests always
consume an old Commit first, or restart with nonempty preedit.

### Re-review verification

Scratch-home `git diff --check` and `cargo fmt --all --check` both pass.
No implementation files were changed, no runtime scenarios were launched,
and Preview remained untouched. Updated review length remains below 400
lines. Destination resolution is not integrated-test or stage sign-off;
the two IME traces require correction/verification before closing that P1.

## Native lifecycle correction re-review

Date: 2026-12-20. **Both remaining IME findings are resolved at static
implementation-review level.** This supersedes the open IME status above,
not the outstanding runtime/native acceptance gates. The destination-ID
finding remains resolved as recorded in the previous scoped review.

Reviewed current `ui/handover/composition.rs`, its six unit regressions,
handover input dispatch, native event dispatch, `sync_ime`, and the updated
close/hide smoke injections. No production edits, daemon review,
confirmed-start-before-listing review or Preview inspection occurred.

### Queued nonempty preedit P1 — resolved

`crates/app/src/ui/handover/composition.rs:29` now invalidates a pending
composition into AwaitingDisabled. Its routing guard at line 57 discards
both Preedit and Commit throughout AwaitingDisabled/AwaitingEnabled; text
cannot replace the reset state, and a discarded Commit cannot clear it.
Enabled alone cannot release AwaitingDisabled. Disabled followed by Enabled
is the explicit boundary that releases the quarantine.

`crates/app/src/ui/handover/composition.rs:83` retains native lifecycle
events, and `crates/app/src/ui/window_events.rs:235` routes native IME
through it. This replaces the earlier unsupported inference that any
nonempty preedit was fresh. The queued-update unit regression covers both
no-draft and replacement-draft routes, premature Enabled, and events
between Disabled and Enabled. The source-level trace previously reported
now stays discarded until the acknowledged reset completes.

### No-old-commit cancellation P2 — resolved

`Composition::enabled` clears AwaitingEnabled without requiring a Commit
from the canceled composition. The new
`cancellation_without_old_commit_allows_deliberate_direct_commit_after_native_reset`
test covers cancellation with and without empty preedit, followed by a
direct terminal Commit and a direct Commit into a replacement draft.
Thus the earlier phantom-Commit requirement is removed. Ordinary key
handling remains separate from this IME quarantine.

### Verification still required

The updated smoke batches the close/hide click and queued old events in
one automation request, rather than labeling post-reset text as old. This
is appropriate for the reviewed ordering, but synthetic event injection
does not prove native reset emission/order or recovery on each backend.
Run the updated unit/smoke suites and the supported-platform input matrix;
in particular prove that a real reset emits Disabled then Enabled and that
fresh deliberate IME text works afterward. A backend that does not emit
that sequence intentionally remains quarantined, so usability still needs
native evidence. No additional source-level blocker was identified in
this narrow review.

Reviewer checks in scratch Yori homes: `git diff --check` and
`cargo fmt --all --check` pass. No integrated build, unit/smoke execution
or native IME run was performed by this reviewer. The builder's documented
50-test package run predates this final lifecycle correction and is not
claimed as evidence for it. Review artifact remains below 400 lines.

### Subsequent packaged-test evidence

The coordinator subsequently reports inspecting the final disposable-package
`handover-nextest-current.log`: **52/52 focused tests passed**, including
both newest native-reset state-machine regressions. This supersedes the
earlier 50-test checkpoint for the corrected source. It is coordinator-
observed builder evidence, not a test run or independent log inspection
by this reviewer. The native IME backend matrix remains unproven; these
passing tests do not establish real Disabled/Enabled behavior per platform.

## Direct-Commit ownership and idle-Disabled re-review

Date: 2026-12-20. **One source-level P1 remains open for direct Commit
without Preedit.** The previous resolution covered observed compositions,
not this newly examined input path. Destination-ID resolution is unchanged.

### P1 — Idle is not proof that no old-context Commit is queued

`crates/app/src/ui/handover/composition.rs:29` updates the context but
leaves Pending::Idle unchanged. `route` at line 69 accepts a direct Commit
from Idle, and line 78 routes it solely by the new context. Direct Commit
without preedit is intentionally supported, including by the new tests.

Deterministic state-machine trace: synchronize draft A; do not send any
preedit; close/hide A (`sync(None)`); deliver a queued direct Commit before
any reset acknowledgement. The result is Other, reaching ordinary PTY
input through `crates/app/src/ui/ime.rs:77`. Replace A with draft B instead
and the result is Editor for B. Idle also occurs immediately after a
previous accepted Commit, so the issue is not limited to unused drafts.

This is an app-side ownership gap under an admitted event sequence, not a
claim that a native backend reproduction has been run. No reviewed source
or test establishes that every backend delivers all old direct commits
before the close/hide callback or flushes queued callbacks synchronously
when `set_ime_allowed` runs. The asynchronous Disabled/Enabled fence cannot
protect this path because it is never armed while Idle. Do not infer such
ordering from the absence of preedit or from synthetic smoke success.

Action: track an input-context reset independently of whether a preedit has
been observed, and protect outgoing/replaced review contexts even when
Idle. Preserve fresh direct commits after the acknowledged boundary. Do
not fix this by requiring users to generate preedit or by treating arbitrary
text as a reset acknowledgement. Add no-preedit tests for close, hide,
replacement and focus round-trip: old direct commits before the boundary
must not reach a terminal/new draft; fresh ones after it must work.

### Idle Disabled — distinguish unsolicited from requested resets

The current `disabled` at line 44 no longer quarantines an otherwise Idle
context. That avoids the reported initial idle callback swallowing fresh
synthetic input, but does not establish ownership across an explicit
context change. `idle_native_disabled_does_not_invalidate_a_composition_that_never_existed`
currently also accepts a direct terminal Commit after `sync(None)` and
Disabled without Enabled. That assertion encodes the unprotected transition
above rather than testing the required old-versus-fresh boundary. Separate
initial/unsolicited lifecycle handling from an outstanding requested reset.

### Injection adapter — in flight, not approved unseen

At this inspection, automation IME still calls `self.ime` directly;
`native_ime` and automation share the same `WinUi::handover_composition`.
No source-specific injection lifecycle adapter is present in the inspected
files. Therefore no approval is given for that planned adaptation yet.
The automation focus path now calls the same `sync_input_focus` helper as
native focus; this correctly fixes the earlier batching discrepancy.

For the forthcoming adapter review, injected and native lifecycle events
must not acknowledge each other's reset or overwrite each other's pending
composition. Both sources must exercise the same ownership/refusal rules.
Tests may explicitly model their own ordered reset boundary, but must not
turn off the production guard, manually clear pending state to force a
pass, or count injected acknowledgements as native backend evidence.

Checks: scratch-home `git diff --check` and `cargo fmt --all --check` pass.
No implementation edits or runtime tests by this reviewer. Existing test
counts do not prove the no-preedit transition, which lacks a rejecting
regression in the inspected code. Preview remains untouched.

## All-context reset re-review

2026-12-20, current `composition.rs` checkpoint 03:03:52 UTC.
The direct-Commit P1 is **resolved at source level**: `sync` now fences
every changed context, including Idle. New tests cover direct commits
before acknowledgements, replacement, focus round-trip and prior accepted
commits. This does not establish native backend behavior.

### P2 — changing context while already disabled loses the reset boundary

`crates/app/src/ui/handover/composition.rs:34` now unconditionally assigns
AwaitingDisabled, including when the existing state is AwaitingEnabled.
Trace: active editor → hide (`sync(None)`) → Disabled acknowledgement →
show review (`sync(Some(key))`) → Enabled. The last context change replaces
AwaitingEnabled with AwaitingDisabled, so Enabled is ignored and every
subsequent IME event remains discarded.

This matters when hiding review leaves a non-driving terminal: the prior
`sync_ime` disables IME. Showing review then enters with `ime_allowed=false`.
`crates/app/src/ui/ime.rs:108` only requests false when the previous value
was true; this transition requests true alone. The state machine therefore
waits for an acknowledgement of a disable it did not request. The same
problem exists if the input context changes after Disabled but before the
matching Enabled callback. No native ordering guarantee is assumed here.

Action: retain an already-acknowledged disabled boundary across context
changes while continuing to quarantine input, or explicitly coordinate a
new reset with the adapter. Add hide → Disabled → reopen → Enabled and
focus-loss → Disabled → focus-return → Enabled tests proving fresh direct
Commit resumes without allowing pre-boundary input. Existing round-trip
tests change both contexts before Disabled, so they miss this ordering.

Latest source check before recording: the injection path still calls
`self.ime` and shares `handover_composition` with native callbacks; the
source-specific adapter is not present yet and remains unreviewed, not a
new defect assigned to in-flight code. Scratch-home formatting and diff
checks pass. No reviewer runtime tests or production edits; Preview untouched.
