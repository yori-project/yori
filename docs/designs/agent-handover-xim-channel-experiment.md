# XIM callback/channel attribution experiment

Gate: [M10e B5](../gates/M10e.md) · Status: **Bounded experiment design approved**
Date: 2026-12-20. DEV TEST ONLY. Independent producer-design approval and parent
concurrence are recorded in the [experiment review](agent-handover-native-experiment-review.md#xim-e1-approved-bounded-design-and-headless-experiment).
Exact baseline instrumentation was independently approved and reproduced the
expected failure; the live control passed. See the [evidence record](agent-handover-xim-experiment-evidence.md).
The independently approved candidate passed all ten focused headless tests once.
Final evidence review remains separate; no app activation.
Supersedes the broader common/public-envelope request in the
[X11 experiment proposal](agent-handover-x11-origin-experiment.md), whose exact
archive provenance and staging layout remain applicable.

## Why this bounded experiment

The actual pinned producer queues only `(raw window, ImeEvent)`. A queued
callback from retired XIC A can therefore be indistinguishable from replacement
XIC B at the same raw window ID. Delivery changes a global composing flag
before emitting text. Old A text may therefore be emitted against the current
raw window recipient. Stale state changes must also be rejected, but an A End
after B Start requires a separately justified producer ordering; the primary
regression does not assume such reordering. Neither has been reproduced by
native execution here. The controlled old-text alias now has baseline evidence;
it does not establish native interleaving reachability.

Establishing a producer-local correction is useful even while native raw-event
attribution remains unresolved. It removes one specific source of identity loss
inside the dependency without pretending to solve the entire window contract.
This design does not choose a new public WindowId or ApplicationHandler API.

## Concrete identity and ownership

Add a private XIM context-origin value backed by `Arc` to a private allocation.
Clone means the same origin; comparison uses allocation identity. It is not
the raw XID, current focus, a numeric history generation or a window token.
Allocate before registering the actual XIC callbacks; both live context state
and ImeContextClientData own it. Every queued callback record retains a clone.

Creating a replacement XIC creates a new context origin, even for the same
window. Destruction removes that live origin before a replacement is installed.
Pending records retain only the old small allocation, not an XIC/OS window.
They cannot alias the replacement, because the allocation remains live while
referenced. Reclaim it when live state, callback data and queued records are
gone. There is no retired set, counter wraparound, cap or creation refusal.

This reclamation claim excludes inherited native-constructor failures. Exact
candidate review rejected a new unconditional XDestroyIC cleanup without live
resource authority. The parent directed the bounded queue experiment to restore
upstream raw-Box/error behavior, except origin initialization. Its early-return
allocation leak and possible native callback-data retention remain unresolved;
no failure-path reclamation or full native lifetime safety is claimed. The
[revision record](agent-handover-xim-experiment-evidence.md#c1-revision-and-retained-rejection)
separates this technical scope correction from shipping acceptance.

Keep native raw lookup separate: current `ImeInner.contexts` still owns the
actual contexts by XID. Expose a narrow internal comparison that answers
whether a queued record's origin is the origin of that current live context.
No match, absent context, destroyed input method or failed replacement means
discard the record before any composing-state mutation or output callback.
Do not create a second independently maintained live-context map.

## Producer and consumer edits after approval

Only the isolated copy's `src/platform_impl/linux/x11/ime/` and
`event_processor.rs` are in the focused patch, plus package-local test modules.
No common/public event API or other backend source changes.

1. ImeContext construction creates/owns origin before XCreateIC can call back.
   Preedit start/draw/caret/done callbacks enqueue the producer's origin,
   raw XID and payload. Enabled/Disabled records emitted by context creation
   also carry its origin. No origin is assigned while draining the queue.
2. XIC replacement and input-method reconstruction create a fresh context
   origin and make failed creation absent. Audit all constructors/emission
   sites so a raw-only record is not an available variant or fallback.
3. Extract the existing channel drain into a focused dependency helper if
   necessary for unit access. EventProcessor actually calls this helper.
   Baseline extraction preserves behavior, including global composing state.
4. Corrected drain checks exact live context identity first. Only accepted
   records may update composing state, become WindowEvents or invoke output
   callbacks. A-End cannot clear B's composing flag after A was replaced.
   Raw WindowId conversion for accepted output remains unchanged in this slice.

Window-scoped Allow/Position queues, native raw event filtering and global
composition across *different still-live* contexts are not claimed fixed here.
Do not silently broaden this patch to make that claim. The test covers retired
context records at one reused raw ID, not all focus/IME lifecycle semantics.
Existing XIC callback-memory validity still applies: invoking a callback with
freed FFI client data is invalid, and Arc does not repair that. Tests retain
valid callback data throughout explicit callback invocations.

## Red test using actual dependency producers

Tests are Rust `#[cfg(test)]` modules inside the copied dependency. They invoke
the real preedit start/draw/done callback functions with fixture-owned valid
ImeContextClientData and actual FFI preedit payload structures. They consume
the actual channel using the production drain helper. No fake event sender,
app relabeling, installed IME, existing display or desktop is involved.

Build the following controlled trace before draining:

1. A's raw XID is R; actual callbacks queue Start, text `old-a` and End.
2. Retire A, then replace the live context binding by B, also raw R.
3. B's actual callbacks queue Start and `fresh-b`. Preserve the channel's FIFO
   order; never remove/reinsert records or invoke callbacks after their client
   data is freed. Old callback data may be dropped after its final invocation.
4. Drain with B as the exact live context. Assert no `old-a` output and exactly
   one `fresh-b` update, with B still composing. Assert that no stale Start/End
   emits an empty preedit either.

The baseline must fail these assertions using its actual raw-only producer
records. The fixed copy runs the same behavioral assertions with origin-bearing
records. Fixture setup adapts only to the changed record/context construction;
it cannot stamp output origins or suppress old events itself. Record and review
any baseline/fixed instrumentation difference separately from the real fix.
A failing assertion demonstrates this dependency queue alias under a controlled
trace, not OS raw-XID reuse or a reproduced native IME bug.

Additional cases: missing context discards without state change; live B's
Enabled/Start/Update/End/Disabled flow remains intact; stale A Start/Update/End
all fail before mutation, testing both initial composing-state values without
claiming those isolated state fixtures establish a native interleaving;
constructor callbacks retain their initial origin;
failed replacement cannot accept A records; input-method reconstruction cannot
reuse old context identity. Repeat reuse without growing historical state.
Weak origin references must remain alive while a queued record owns them and
expire once producers, live context state and that record are released.
An unregistered-allocation fixture tests controlled Rust ownership/queue drops,
not native constructor failure or XIC cleanup; it must be labeled accordingly.

The fixture does not create a server-backed XIC or claim to execute native
constructor/reconstruction behavior. Review their production wiring separately;
report any pure allocation/registry checks as such. If invoking the real registry
requires a display-backed ImeInner, do not substitute a fixture map and call it
native registry coverage. The callback/channel/drain test remains useful at its
stated boundary. Independent review must inspect the exact baseline test and
behavior-preserving extraction before execution, separately from the fix.

## Baseline, archive consumer and verification

Use the exact pristine 0.30.13 archive identified in the broader staging plan.
`upstream/` is immutable after extraction. `sources/x11-baseline/` changes only
test registration and any behavior-preserving helper extraction. Preserve its
expected failing run. `sources/x11-experiment/` contains the reviewed correction.
No cached source, original manifest/lock or prior snapshot is edited.

Package each independently into `packages/{baseline,experiment}/`; SHA-256 the
archives and extract into separate consumers. Run private producer tests from
those actual archive extractions. Also compile a minimal standalone Rust
consumer resolving the exact package through its private offline package source
to check no public API change. Never use a path dependency to edited source.
Record all disposable checksum/lock substitutions as experimental, not published.

Use pinned Rust, capped commands, offline Cargo, separate targets/Cargo homes,
one Cargo job, NEXTEST_TEST_THREADS=4, and short scratch Yori homes. Never
change HOME/CODEX_HOME. Missing offline dev dependencies/tools are blockers,
not permission to install, download or mutate existing caches. Run focused
tests, applicable check/clippy/fmt and independent whole-patch review; preserve
red and green logs separately. Newly written helpers/modules obey app standards;
do not increase upstream over-limit functions by embedding more inline logic.

No native server/display is required for this focused callback/channel test.
No native runtime is started under this design. Provenance tooling, if needed,
is typed Rust and remains under `target/native-toolkit/tooling/`.

## Explicitly remaining after a successful experiment

- Raw X events before XFilterEvent/context lookup/token assignment; the proposed
  Xlib/XCB creation-sequence boundary is unverified and deferred, not implemented.
- Full native window identity, late window-scoped commands, other backend
  attribution, native XIC callback lifetime proof and cross-window composition.
- Inherited native-constructor failure-path allocation retention, cleanup
  authority and FFI callback-data quiescence; the queue tests do not solve them.
- Cold first composition and the existing failed native input evidence.
- A compliant shipping package, separate dependency adoption, independent
  native verification and owner activation approval. B5 supplies none of these.

Report separately: source-derived hypothesis, controlled baseline reproduction,
disposable corrected behavior, and remaining shipping requirements. Passing this
test cannot lift B4's native UI hold or resume Preview. The bounded producer
design and exact baseline are approved; baseline red is retained. The exact
revised candidate was independently approved, archived and passed ten focused
headless tests once. Check passed; four matching baseline/candidate Clippy
warnings mean no clean warning-denied gate, and existing vendor formatting
differs from Yori's configuration. See the evidence record for commands, source
identity and remaining native obligations. Independent review accepted the
bounded evidence; the separately approved changed-closure formatting correction
also passed its own archive identity, check and ten-test run. Neither altered the
original tested source. The separate verification record awaits final review.
