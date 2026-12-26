# Independent review: handover draft ownership

Date: 2026-12-20. Status: **Model-only source review accepted; builder reports checks passed**.
Scope: stable ReviewId, pinned source and immutable dispatch snapshots from
[the dedicated-editor design](agent-handover-native-editor.md). This slice is
independent of the native lifetime mechanism. Goodall owns implementation.
The [main independent review](agent-handover-app-independent-review.md) retains
the unresolved native identity and availability findings.

## Boundary of approval

Approved for model-only implementation and focused regressions: distinguish
draft lifetime from request freshness, resolve operations against the pinned
owner/source, and retain immutable operation payloads. This does not approve
NativeRegistry, retirement history, a capacity/refusal policy, native window
creation, event routing, IME changes or exposing the alternate UI.

The coordinator relayed the owner's B4 answer on 2026-12-20: require
lifetime-safe native support preserving normal window availability. Reuse-driven
refusals and a capacity fallback are rejected. B3's dedicated-window UX remains
approved, conditional on lifetime/platform verification; native UI is held.
This review authorizes neither fallback implementation nor UI activation.

## Required invariants

- ReviewId identifies one draft lifetime, is not a native WindowId and is
  never reassigned to a replacement draft. Reinspection changes request
  generation, not ReviewId, source identity or existing editor contents.
- Source model-window, machine/session/terminal identity and reviewed folder
  remain pinned. Acting from another foreground window cannot change them.
  If that source no longer resolves, fail explicitly; do not choose a current
  pane, recreate a source or select another draft as a fallback.
- ReviewId does not replace request-generation checks. Late daemon answers
  and clipboard results must still match the operation's required generation
  and live owning draft. Disposal rejects both kinds of late completion.
- Start owns its selected executable/arguments and exact checked source.
  Paste owns its reviewed text and exact checked destination at dispatch.
  Later editor changes cannot change that payload, choose a new destination
  or cause a duplicate operation. Existing checked capabilities remain the
  authority; this is not a new daemon or public-client contract.
- A receipt describes dispatched bytes, not the currently edited buffer.
  Editing after dispatch must not make the UI imply the later changes were
  sent. Refusal/uncertainty preserves edits and never automatically resends.
  Snapshot contents retain the existing bounds and no-content logging rules.

## Existing source evidence, not new implementation acceptance

`crates/app/src/model/handover/protocol.rs:9` already separates a model window
and request generation in Key. Its owned Brief at line 15 is compatible with
immutable dispatch, without logging content through Debug.
`crates/app/src/model/workspace/handover/operations.rs:6` reinspection preserves
the source while replacing generation. At line 67, paste validates source and
destination and queues owned text after entering Sending. These mechanisms
should be preserved rather than replaced with native-ID-based authority.
Current operations use the entered model window; future explicit ownership
resolution must not accidentally substitute the foreground review window.

## Focused evidence required

1. Reinspect retains ReviewId, source and edits; an old-generation answer
   cannot authorize the new observation or mutate a replacement draft.
2. Close and reopen in the same model window produces a new ReviewId; late
   clipboard/daemon results for the former draft are ignored.
3. Two source windows and a foreground switch cannot redirect Start, Paste,
   source context inclusion or a completion into the other draft/window.
4. Dispatch text A, edit to B before completion: the queued request remains A,
   the editor remains B, and the receipt/uncertain state refers to A only.
5. Repeated actions while an operation is in flight do not duplicate it;
   source removal, rebound destination and unavailable authority still refuse.

This review inspected only the narrow model/design boundary. No tests were
executed, production files changed or native lifetime investigations extended.
Passing these model tests cannot satisfy B4's native requirement or establish
native platform support.

## Ownership implementation checkpoint

Reviewed the current implementation and six ownership regressions, including
the test checkpoint dated 2026-12-20 04:06:54 UTC. **No new blocking source
defect found in this model-only slice.** This is not runtime acceptance,
closure of the native findings or approval of dedicated-window activation.

### Temporary selection is not native focus

`crates/app/src/model/workspace/handover/ownership.rs:5` first resolves the
live ReviewId, enters its owning model window, runs one synchronous operation,
then restores the previous selection on both success and returned error.
None of these three operations removes that previous window or yields to
native callbacks. The ignored restoration result therefore has no demonstrated
failure path here; a generic selection abstraction is not required by this review.

`crates/app/src/model/workspace/windows.rs:60` and
`crates/app/src/model/layout/window.rs:42` only change the current model
selector. They do not change native-focus flags, window recency or raise state;
the distinct focus/raise path is `windows.rs:264`. Native synchronization runs
after the action in `crates/app/src/ui/frame_pacing.rs:119`, not between the
temporary enter and restore. No transient native input/presence redirect was
found in this path.

Start is intentionally not side-effect-free:
`crates/app/src/model/workspace/tabs/new_terminals.rs:87` prepares and shows the new tab. Its owner is taken
from the selected model window in `tabs/edits.rs:72`, so entering the pinned
source is necessary. `crates/app/src/model/layout/tabs.rs:157` changes that
window's active tab; `want` at line 175 does not request raising the already
selected source. The old source remains open. Normal rebuild/relayout, resize
effects and recent-place accounting still occur
(`crates/app/src/model/workspace/geometry.rs:91`,
`crates/app/src/model/workspace/files/pins.rs:358`). These are effects of creating
the new source-owned tab, not leaked temporary native focus. Include/Paste do
not take this tab-creation path. This does not promise zero later presence or
focus consequences from the intentional active-tab change.

### Identity, freshness and snapshots

`crates/app/src/model/workspace/handover.rs:25` increments Workspace version
before the sole production Draft constructor. ReviewId stores this creation
value with the model-window ID (`crates/app/src/model/handover/ownership.rs:5`).
Reinspection increments request generation without changing ReviewId
(`crates/app/src/model/workspace/handover/operations.rs:15`). No version reset
or replacement-ID reuse was found in the reviewed paths; this uses the existing
u64 version counter, not a new checked-overflow or native-provenance guarantee.

Clipboard targets capture both identity and generation in
`crates/app/src/ui/paste.rs:19`; completion returns through the dedicated
handover branch at line 91, never falling back to PTY paste. The model checks
live identity, generation and nonbusy state before applying success or failure
(`crates/app/src/model/workspace/handover/ownership.rs:26`). Missing windows
are not recreated. Source and exact destination revalidation remain in
`crates/app/src/model/workspace/handover/operations.rs:49` and line 72;
owned launch arguments and paste bytes are queued before later edits can occur.

### Initial checkpoint evidence

Read all six registered tests in
`crates/app/src/model/workspace/handover/tests/ownership.rs`:
lines 40, 64, 86, 128, 174 and 196 cover reinspect freshness,
replacement rejection, two-window source routing, immutable dispatch/receipts,
source removal and authority/destination changes. They cover the model-only
requirements; their assertions are not native backend evidence.

**Nonblocking test-evidence gap, since resolved below:** the foreground-switch test at line 86
asserts restored model selection and correct tab ownership, but not unchanged
window-focus flags, window recency, raise/wanted state or the other window's
active pane. Add those assertions with fixture-generated raise state drained
before the action, including an operation error. Allow Start's intentional
source active-tab change rather than requiring a wholly unchanged workspace.
No source defect is inferred solely from this missing regression protection.

No compile, unit, smoke or native test was executed for this checkpoint by
this reviewer. Focused packaged execution remains required. Production was
not edited, native fallback investigation was not resumed, and generic panels
remain outside scope.

## Final focus-assertion delta review

**Accepted; the previous nonblocking coverage gap is closed.** This final
review covers only the added test assertions, not another production or native
investigation. Historical line references above describe the earlier checkpoint.

`crates/app/src/model/workspace/handover/tests/ownership.rs:40` now snapshots
the selected model window, every window's focus flag, window recency and the
foreground pane. Its assertion at line 57 checks those unchanged, then checks
both wanted-window and raise queues are empty. Reading `take_wanted` does not
hide a pending request: a nonempty result fails before `take_raise` runs.

At line 120 the fixture establishes distinct source/foreground focus and drains
the initial raise before capture. Assertions run after Include, successful
Start and duplicate-Start refusal (lines 125, 134 and 136). The source pane
remains active after Include; Start explicitly selects its new target instead
(lines 127 and 141). Thus the test permits the intended source-tab change
without allowing foreground focus or selection to move.

The Paste test repeats that setup at line 176, checks successful dispatch and
duplicate refusal at lines 181 and 183, then checks foreground preservation
after both successful and uncertain completions at line 198. These assertions
provide the requested model-level success, error and completion coverage.

The coordinator relays Goodall's final **69/69 focused tests passed and Clippy
passed**. This reviewer inspected the final test source, did not inspect those
execution logs and did not independently rerun tests or Clippy. No new finding
arose from the delta; no model-only review request remains open.

Limits remain explicit: fixture-assigned focus flags and model queues do not
exercise OS focus, native IME callbacks, native identity reuse or actual
presence/input delivery. This is not full integration, native platform or
stage acceptance. B4 still requires lifetime-safe native support preserving
normal window availability, with reuse/cap refusals rejected; native UI remains
held despite B3's conditional dedicated-window UX approval. No production
changes, native investigation or Preview work were performed.
