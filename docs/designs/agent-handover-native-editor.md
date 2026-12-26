# Dedicated native handover review editor

Date: 2026-12-20. Status: **Native UI held; model-only ownership slice approved**.
Owner approved the dedicated-window UX asynchronously on this date; [M10e
B3](../gates/M10e.md) records the exact scope. Native/window-lifetime
verification remains a condition. Earlier inline code and failing evidence
are preserved, not accepted or discarded by this design.

Owner B4 answer, 2026-12-20: "Require lifetime-safe native support (Recommended)".
Normal window availability must be preserved. Bounded history, capacity and
reuse-driven ordinary or review creation refusals are **rejected**, not pending.
The native UI slice remains held: no registry fallback or alternate UI activation.
The proposals below are retained as historical evidence, not implementation
instructions. Protection must cover both old ordinary input entering a new
review and old review input reaching any new recipient. Separately approved
model-only ownership work continues without changing native routing.

## Goal and non-goals

Keep every native review event bound to one draft, never to a terminal or
another draft. Source remains running/open; the chosen agent opens in a new
tab on the same host/folder. Destination identity checks, explicit reviewed
delivery, no Enter, no brief in argv and uncertain outcomes are unchanged.

Do not infer a reset acknowledgement from Enabled/Disabled. Do not retain
hidden native windows after closing, retry creation until an ID changes,
wait a guessed interval, or infer drainage from Destroyed. No daemon/schema
change is needed. Native IME correctness remains a separate acceptance check.

## Ownership

Keep the Draft in its originating ordinary WindowState, as today, with a new
stable ReviewId independent of the daemon observation/request generation.
Reinspection changes request generation but never ReviewId or source IDs.
One draft per originating ordinary window preserves the current bound.

App owns a separate collection of ReviewWindow values, indexed by ReviewId:
source model-window ID, native Surface, Scene, size/scale, pointer position,
modifiers, scroll/caret viewport and composition display. It contains no
terminal pane, tab, general-purpose field or ordinary window layout.
Its native surface is not registered in the ordinary `winit_ids` map.
Review windows do not join Layout or persist in saved window state.

The existing ordinary-window limit bounds concurrently owned drafts/review
windows. Closing an ordinary source window disposes its review receiver first;
it must not keep that receiver alive with a dangling source reference. This
does not suppress the ordinary close confirmation or end any extra terminal.
An unexpected loss of the source makes review unavailable and sends nothing.

Review surface creation is distinct from ordinary window creation, but both
must use one native-registration guard. Reuse existing GPU/fonts and the
bounded draft/editor drawing logic, not the ordinary window input dispatcher.
Extract only narrowly shared surface configuration/rendering primitives;
do not create an empty terminal window and hope its input has no destination.

## Rejected proposal: native identity policy

Historical proposal, rejected by owner B4. Do not implement this fallback.

The inspected published API does not provide a lifetime generation on each
native event. Prefer such a proven boundary if independent review finds one;
the concrete fallback proposed here is permanent rejection of reused editor
IDs for the current app process, with bounded storage and explicit refusal.

One NativeRegistry owns ordinary bindings, active review bindings, and a set
of all native IDs ever issued to review surfaces, including already retired
ones. Set entries are raw WindowId values only: no text, pointers dereferenced
by the app, windows, surfaces or native resources retained. Entries are never
evicted or cleared while this app process remains alive.

Proposed implementation bound: 1,024 distinct review IDs per app process,
named `MAX_REVIEW_NATIVE_IDS`. This is a technical resource bound proposed
for review, not a new owner decision. Active IDs count toward it. Reserve
capacity before creating an editor; reaching the bound refuses creation
before asking the OS for another surface. No oldest-entry eviction is allowed.

Creation and registration order for every ordinary or review window:

1. Create the native window initially hidden and with default disallowed IME.
2. Read its WindowId before setting IME permission, allocating its GPU surface,
   showing it, registering input routes, or invoking application callbacks.
3. If the ID is already bound or is in the ever-review set, refuse this new
   surface and drop it without installing a route. Never replace a binding.
4. For an accepted review ID, add it to the ever-review set immediately,
   before further fallible initialization. A later GPU/configuration failure
   still retires that ID. Register its ReviewId only after initialization.
5. For an accepted ordinary ID, register only the ordinary destination.
   Ordinary windows are not exempt from the ever-review collision check.
6. Enable IME for a review's lifetime, then show it. This ordering is not
   itself a native-first-key proof; the platform checks below remain required.

On review close, remove its active binding before releasing Surface/Window.
The ever-review entry remains. Destroyed does not remove that entry or
authorize reusing the native ID. A later callback with that ID is discarded.
If an ordinary surface obtains it later, registration refuses that surface
too, so a delayed editor callback cannot enter an ordinary terminal route.

All event dispatch consults this single registry. An ever-review ID may reach
only its still-active, exact ReviewId; absent that binding, discard it.
Only IDs outside that set may use the ordinary window map. Unknown IDs are
discarded. Input callbacks do not invent a generation from the current window.

This policy protects the old-editor-to-new-recipient direction only; it does not prove
that a platform correctly labels text before presenting a WindowId. The
Wayland seat receiver and native input focus ordering still require evidence.

## Rejected proposal: refusal and availability costs

A reused native ID may be common on pointer/handle-based platforms. Therefore
refusal is a real availability cost, not an assertion that Mac/Windows work.
Report: "This window could not open safely because its native identity was
used by a closed review. Nothing was sent."

For a review creation failure, preserve the draft in its source window and
show the failure there. Copy may be explicitly requested from the preserved
draft subject to the existing source-authority checks; there is no hidden
terminal paste or automatic launch. A user-requested
new attempt performs one creation attempt only and remains subject to the
same bound and collision rule. The app never loops looking for a usable ID.

For an ordinary creation collision, preserve the model window and its tabs
without ending/detaching any program. Mark that specific surface creation as
refused so `sync_windows` cannot retry it on every turn. Show a notification
in an existing ordinary window with an explicit recovery action; an explicit
retry is one attempt, not an automatic loop. Startup with no usable surface
fails visibly rather than routing input to an ambiguous receiver.

At the review-ID cap: "The safe review-window limit for this app run has been
reached. Existing windows and terminals remain open." No reset button clears
the guard; ordinary windows with nonconflicting IDs may still open. Assess
real repeated-close/reopen behavior before accepting this availability cost.

## Input and rendering

`App::window_event` asks the registry for Receiver::Ordinary or Receiver::Review
before entering any ordinary model window. Review dispatch handles only its
own keys, pointer/scroll, focus, resize, redraw, close and IME events. It always
consumes them, including unsupported shortcuts. There is no fallback call to
ordinary `key`, `ime`, pane mouse reporting or `Workspace::type_bytes`.

Review dispatch obtains its exact source-owned Draft by ReviewId. A missing or
mismatched draft consumes the event and closes/unavailable-marks that receiver;
it does not select the currently focused draft. Async clipboard replies carry
ReviewId plus the required request generation and are ignored after disposal.

Native composition updates marked text in that one draft. Commit inserts into
that same bounded editor, never another receiver. Focus loss may clear visual
preedit as native lifecycle requests, but cannot authorize retargeting. Keep
IME permission enabled while the native review exists; do not reset it for
source reinspection, launching, showing the destination or ordinary focus
changes. Known initially disallowed permission is construction state only.

The editor remains editable across daemon start/paste waits; each dispatched
paste owns an immutable reviewed snapshot. Pending preedit is visually distinct
from committed text; explicit delivery is unavailable while marked composition
is visible. A later native commit still edits only this draft and cannot alter
already dispatched bytes. A receipt reports the dispatched byte count, not
that later edits were also sent. No automatic Enter or composition cancellation.

The review frame uses the existing editor layout/hit testing and context/status
actions without the dimmed terminal background or ordinary tab/sidebar chrome.
Candidate position follows the editor caret. Global theme/font changes redraw
both collections; terminal resizes and presence remain ordinary-window work.

## Target workflow and lifecycle

Start resolves the pinned source window explicitly before creating its new
agent tab; foreground review identity must not select a different host/folder.
Returned exact destination IDs remain pinned as today and survive listing lag.
Show destination raises that exact ordinary window/tab; the review remains
the same native context, available through the OS window list and a source
window "Review handover brief" action. It is not destroyed/recreated merely
to inspect the prompt. Returning raises the existing receiver.

Copy and Paste are explicit actions in the review window. Paste rechecks the
same exact destination, source authority and unused checked launch. Closing
is refused while start/paste is dispatched, with the existing explanation
that closing cannot cancel it. App/source-window destruction may still end
the UI; forgetting that receiver ignores late results but cannot retract work.
Preserve uncertain outcomes and never automatically repeat either operation.

A deliberate Close after an operation settles destroys the native review and
retires its ID. A new handover creates a new ReviewId/context, never repurposes
the old native window. Source context refresh/failure preserves existing edits.

## Automation and privacy

Add an explicit review target to input automation, identified by ReviewId;
ordinary input continues to target an ordinary window. Automation cannot
silently change the review's source/destination or expose the brief text.
Review state may report IDs, phase, byte count, rectangles and notice only.
Injected lifecycle events affect only injected composition display and never
acknowledge native permission, change native routing or release a native guard.

No brief in Debug/logs, native title, saved layout or launch arguments. Window
title is generic. Source/destination labels remain inside the rendered review.
Retain the disclosure that explicit delivery can enter normal agent/history
storage. Explicit Copy is the only clipboard-write action.

## Implementation slices and verification

Historical plan, superseded by B4. Steps requiring the rejected registry or
creation-refusal mechanism are not authorized. A replacement native lifetime
design preserving normal availability requires independent review before code:

1. NativeRegistry plus collision/cap/retirement tests; wire every window
   creation and native event dispatch before exposing a review surface.
2. Stable ReviewId and source-owned surface state; no-retry failure handling
   for both review and ordinary creation; persistence exclusion tests.
3. Dedicated review surface/frame/input receiver and explicit target workflow.
   Remove handover's generic reset coordinator and restore ordinary IME
   behavior; keep relevant privacy/editor regressions, replace ACK-model tests
   with exact receiver/lifetime tests, preserving prior red-test evidence.
4. Update smoke automation to target the actual review; real native fresh-input
   and close/reopen tests on Linux, then native Mac/Windows acceptance.

Required regressions: queued direct Commit without Preedit after close; old ID
reused for review and ordinary windows; no fallthrough on stale/missing draft;
cap reached with active reviews; GPU failure after ID reservation; source
closure; repeated refuses with no automatic retry; preserved edits and tabs;
exact target through pane rebind/listing lag; all native editor text reachable.

Registry tests use explicit colliding IDs to prove app behavior, not OS reuse.
Native tests must demonstrate first Japanese composition, focus away/back,
source refresh, start/paste, prompt inspection/return and close/reopen with
exact Copy and raw PTY assertions. Report actual native IDs/reuse/refusals
without logging brief text. Do not retry a failing smoke into acceptance.

Current packaged/native logs remain valid only for their recorded older
implementation/runtime. Later daemon login-environment verification requires
typed stand-in shells and distinct evidence. No dependency-cache patch, path
dependency, publishing, installation or live service access is authorized.

## Rejected amendment: bounded bidirectional lifetime protection

The coordinator identified the inverse case: ordinary window A closes;
editor B receives A's native ID; queued A text is now routed into B's brief.
An ever-review-only set does not reject that registration. This is a design
gap, not a reproduced native exploit. The stronger bounded-history candidate
below was considered independently and rejected by owner B4 because its
availability costs are unacceptable. The bidirectional safety requirement
remains; this mechanism must not be implemented.

A stronger candidate is one bounded, process-lifetime set of **all observed
native window IDs**, starting with the first ordinary window, before handover
is used. Every successfully created native window reserves its ID before
input registration, even if later surface setup fails. Close removes only
the active receiver, never its seen-ID entry. Every role refuses any new
window whose ID is already seen. Existing active bindings continue unchanged.
This protects ordinary-to-review, review-to-ordinary and review-to-review
rebinding without an invented native acknowledgement or generation.

Unknown callback IDs must also be accounted for rather than discarded and
then eligible for a later receiver: record them when capacity permits. If
an unknown ID arrives at capacity, latch refusal of all further native window
creation, continue delivering only to existing exact active bindings, and
discard unknown/retired events. Never evict an ID to regain capacity. The
registration/dispatch design must distinguish callbacks for an existing active
window from observations of IDs that have no registered receiver.

This stronger policy changes the proposed capacity and availability contract:
the bound applies to all native windows in the process, not just reviews.
Exhaustion refuses all additional windows, including ordinary ones, before
OS creation; native handle/pointer reuse can refuse them much earlier.
Existing terminals, active review editors and preserved drafts stay intact.
Neither automatic retries nor hidden retained windows mitigate that cost.
Any implementation bound/name and refusal message must be revised consistently
after review; the earlier 1,024-review-only proposal is not sufficient.

Required additional tests include ordinary A to review B collision, failed
ordinary setup to review collision, observations before any review existed,
unknown callback IDs, and capacity exhaustion by ordinary windows. Positive
tests must retain normal input for existing receivers after creation refusal.
These prove registry behavior, not native platform availability or correctness
of the backend's labeling before the app sees a WindowId. Native evidence and
the owner's conditional UX approval remain necessary and separate.

## Approved model-only ownership slice

Approved for model-only implementation by Volta on 2026-12-20 in
[the ownership review](agent-handover-editor-ownership-review.md). Scope is
stable ReviewId, pinned owner/source operations and immutable dispatch
regressions using the existing clipboard path. Native registry/routing,
window creation, IME changes and alternate UI activation remain excluded.

The following scope has separate independent approval despite the native UI
hold. It does not authorize registry/native-window work, change native
IME routing, or claim that a pure model establishes native event provenance.

Add a stable ReviewId to each Draft, consisting of its originating model
WindowId and the creation generation already allocated when opening a brief.
Construct it once. Keep the existing changing daemon observation generation
separate: reinspection preserves ReviewId and edits but invalidates old
observation-dependent replies. No new counter, native ID or persisted field
is needed. Closing/replacing the draft invalidates its ReviewId.

Use this identity immediately in the existing asynchronous clipboard-to-draft
path, rather than adding an unused receiver abstraction. A clipboard request
captures ReviewId plus observation generation. Completion looks up that exact
source-owned draft; absent source window, different review identity, old
observation generation or disallowed phase discards the result. Foreground
window and current pane never select the recipient. Existing authority checks,
bounded insertion and explicit Copy remain unchanged.

Keep daemon request keys and the checked launch/delivery contract unchanged.
The current paste path already captures an owned Brief string at explicit
dispatch. Add regression evidence that later editor/context changes cannot
alter that queued request or its exact destination, and that one dispatch
does not repeat on focus/answer changes. Do not add another snapshot container
or change editing-during-dispatch behavior in this partial scope.

Tests: ReviewId stable across reinspection while request generation changes;
closed/replaced draft rejects old clipboard result; focus moved to another
window cannot receive or redirect the result; reinspection rejects an old
observation-bound result while preserving edits; immutable dispatched Unicode
brief survives later model edits; destination rebind still refuses delivery.
Run focused packaged model tests and clippy using isolated homes. This work
can be useful in the existing editor independently of the disputed native
lifetime mechanism. Its separate design approval is recorded above.

## Model-only implementation evidence, 2026-12-20

Stable ReviewId and ClipboardTarget are implemented in
`crates/app/src/model/handover/ownership.rs`. The actual asynchronous clipboard
path carries both review lifetime and observation generation. Pinned operations
resolve their live owner in `model/workspace/handover/ownership.rs`, preserve
existing authority checks, and restore the previous model selection on success
and error. No native routing, registry or dedicated surface was added.

Six regressions in `model/workspace/handover/tests/ownership.rs` cover
reinspection, replacement/disposal, two-window context/start/paste, immutable
Unicode dispatch/receipts, source removal and changed authority/destination.
The independent source review found no blocker. Its nonblocking test request
is implemented: drain fixture raise state, assert focus flags, recency,
raise/wanted state and the other active pane across success/error, while
allowing Start to change the source's active tab intentionally. Volta accepted
the final delta in [the ownership review](agent-handover-editor-ownership-review.md#final-focus-assertion-delta-review);
no model-only review requests remain. The reviewer did not execute tests.

Verification used the disposable app copy from the final exported package
snapshot, offline/locked, its own target, scratch Yori homes, one Cargo job and
four nextest threads. Original manifest/lock and exported archives unchanged.

```sh
scripts/capped.sh cargo nextest run --workspace --lib --locked --offline -j1 \
  --no-fail-fast -E 'package(yori-app) & (test(/handover/) | test(/automation_ime/))'
scripts/capped.sh cargo clippy --workspace --all-targets --locked --offline -j1 -- -D warnings
```

Before the added focus assertions: 69/69 passed in 9.579s; clippy passed in
30.50s. Final focus-assertion run: **69/69 passed in 9.578s**, 1,180 skipped;
all-target workspace clippy passed in **12.56s**. Build took 18.89s. Logs are
`ownership-final-focused.log` and `ownership-final-clippy.log` in the scratch
verification directory recorded in the coordinator checkpoint. No runtime
daemon, holder, provider or native window was launched by this model-only run.

Passing the historical synthetic IME tests does not close native failures.
The recorded X11 first-input corruption and Mac/Windows composition boundary
remain unresolved. Earlier packaged smokes used a frozen daemon predating
login-environment capture; they do not verify that subsequent backend change.
No new native/platform sign-off, S-181 acceptance or stage completion is claimed.

All touched Rust files pass the pinned formatter check with repository config
and `skip_children=true`; `git diff --check` passes. The line audit covers all
changed/untracked files. New production files are below 400 lines; existing
test root `crates/app/tests/smoke.rs` is 6,677 lines (baseline 6,675), with only
the two handover module-registration lines added. No unrelated formatting
hunks remain. The ownership production helpers have at most three parameters
and fewer than 60 lines. No scratch runtime process was started by this slice.

The already-running full app-library check also completed: **1,249/1,249
passed**, zero skipped, in **202.227s**, using the same capped command with
`-E 'package(yori-app)'`. Log: `ownership-final-app-units.log`. All verification
commands are finished. The 12 ownership source files compare byte-for-byte
with the packaged copy; `ownership-source-sync.log` records their SHA-256s
and copy identity, and `ownership-line-counts.log` records every touched file.
The complete tracked diff and new feature modules were reviewed without
expanding scope. Source is now held after independent model-only acceptance;
the known native blockers and earlier failure evidence remain unchanged.
