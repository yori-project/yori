# E1 XIM candidate independent review

Status: **Bounded E1 review closed: final Linux queue evidence accepted**.
2026-12-20. Quality, native and shipping holds remain. Historical checkpoints
below culminate in acceptance of the separately verified formatting revision.
Scope: handover [M10e B5](../gates/M10e.md), isolated development test only.
Reviewed against the [bounded design](agent-handover-xim-channel-experiment.md),
[implementation obligations](agent-handover-native-experiment-review.md) and
[evidence record](agent-handover-xim-experiment-evidence.md).

## Original artifact and rejection

Originally reviewed `target/native-toolkit/provenance/candidate-vs-baseline.diff`,
now retained as `provenance/candidate-rejected-cleanup-vs-baseline.diff` under
`target/native-toolkit/`, SHA-256:
`19c4bc49e635d251e6b9490db0b8cb33925480bbfe25c32aeff0154ad68d9d24`.
Recomputing the complete baseline-to-experiment tree diff produced that same
hash. The twelve changed/added files are confined to the approved X11 IME
directory and EventProcessor; no manifest, public event API or other backend
change appears in this delta.

**Do not treat this exact candidate as approved for green execution.** The
queue correction has no blocking finding from this source review, but the new
native constructor cleanup has an unresolved ownership precondition (C1).
Separate/defer that cleanup in a newly identified candidate, or establish its
ownership contract and review the revised implementation before proceeding.
This does not require solving native lifetime safety to run queue-only tests;
it requires not silently approving a new native destruction path along with
those tests. No production adoption or UI activation is approved.

Source coordinates below are relative to the reviewed experimental package's
`src/platform_impl/linux/x11/`; they identify inspected code, not external
documentation or executed native evidence.

## C1: constructor cleanup lacks live-resource authority

`ime/context.rs:359` introduces `checked_ic`. After a nonnull XIC result,
any `xconn.check_errors()` error causes unconditional `XDestroyIC` at line 365.
The Box is then released by the constructor's early return at line 210.
Keeping the Box alive during this call addresses synchronous callback storage,
but does not itself establish that this particular XIC remains destroyable.

`xdisplay.rs:173` only takes the connection's stored error. It does not perform
an IM-liveness check, identify the error as belonging to this construction, or
prove native callbacks can no longer reach the data. In contrast,
`ime/inner.rs:59` deliberately conditions destruction on `is_destroyed`.
`ime/callbacks.rs:181` explains why destruction after server-side IM loss must
be avoided; its destroy callback marks the IM destroyed and can replace it.
The candidate's constructor has no corresponding ownership evidence after
returning from `XCreateIC`.

This is a missing safety justification for a newly introduced branch, **not**
a reproduced double-free, a proved native reentrant trace, or a claim that
nonnull-plus-error necessarily denotes a dead XIC. The inspected source does
not establish either that such destruction is always safe or that native
reentrancy cannot invalidate the assumed ownership. A snapshot Boolean alone
would not establish ownership across IM replacement either.

The named failed-initialization test at `ime/context/tests/lifecycle.rs:94`
allocates callback data, calls Start, drops the Box and drains. It never calls
`ImeContext::new`, `checked_ic`, `XCreateIC` or `XDestroyIC`. Its Weak assertions
cover Rust allocation/queue retention, not this native error branch. The
evidence record correctly acknowledges that limit; passing the test cannot
discharge C1.

Actionable separation: retain the origin-bearing callback/channel change but
restore the baseline constructor's native error/ownership behavior for the
bounded queue experiment. Record its inherited failure-path allocation leak
explicitly; do not claim failed-native-initialization reclamation is fixed.
Removing only `XDestroyIC` while retaining automatic Box release is not an
acceptable separation: a returned XIC could still retain the callback pointer.
Preserve the rejected artifact and submit the revised delta/hash for review.
The coordinator must record this narrower completion claim; it does not waive
the eventual constructor obligation.

Alternatively, review a concrete ownership-aware cleanup design that covers
nonnull error, native IM destruction/replacement and callback-data quiescence.
Tests must exercise the actual cleanup decision/ownership path, with native
reachability claims separately evidenced. No native calls or broader lifecycle
rewrite are authorized by this review.

## Queue correction and production wiring

- `ime/client_data.rs:12` allocates a private Arc origin before callback
  registration. Start, Draw, Caret and Done use its typed sender; context
  creation's Enabled/Disabled uses that same origin. No raw-only fallback
  remains in this channel. Outstanding records keep the allocation alive, so
  allocation identity cannot alias a replacement while those records exist.
- `ime/inner.rs:24` owns `Contexts`, the actual single context map, not a
  fixture-side shadow. `ime/contexts.rs:12` compares the current context's
  origin. `ime/mod.rs:118` also rejects a destroyed IM; EventProcessor at
  line 103 invokes that production path on each record.
- `ime/events.rs:10` checks before composing-state mutation or output. The
  production RefCell borrow finishes before the output callback. Every record
  produces at most one output; the next record is checked afresh after the
  callback returns. No second output or post-callback state mutation exists
  within a record, so an additional same-record check is unnecessary here.
- Successful context creation queues its status before map insertion, but
  registration completes before the drain. Normal remove/recreate changes
  origin; reconstruction constructs fresh contexts before replacing the map.
  These are source-wiring observations, not native execution proofs.

## What the staged tests actually cover

The original two behavioral oracles remain intact. Fixture construction now
uses the production callback-data constructor and `Contexts::is_current`;
it does not independently decide which origin should pass. The tests still
invoke real callbacks and consume the real producer channel/drain.

Callback data remains Box-owned through each direct invocation. Draw retains
its CString, XIMText and callback payload through the synchronous call; Caret
also retains its payload. Null XIM is unused by these functions, and fixture
XIC is never passed to native operations. No callback runs after freeing its
client data. This validates the fixture's storage lifetimes, not native XIC
registration or the platform's callback scheduling.

Added source-level coverage includes stale kinds with both composing states,
absent/None map entries, live status/preedit/caret order, 256 replacements and
Weak-reference reclamation. `ime/context/tests/reentrant.rs:4` replaces the actual
registry from the output callback and requires subsequent old records to be
rejected. Its separate late-End case retains valid old callback storage while
interleaving callbacks: a controlled robustness trace, not observed OS reuse.

The registry tests do not construct display-backed ImeInner or execute Ime's
destroyed-state guard. Atomic map replacement is not native IM reconstruction;
an absent/None entry is not execution of a failed native constructor. Preserve
these distinctions in any green report. Production wiring is reviewed source,
whereas these fixtures execute only the bounded callback/channel/registry path.

## Evidence and remaining gates

Read retained baseline output: one expected stale-text assertion failure and
one passing live control, exit 101. This demonstrates the controlled queue
alias, not a desktop leak or native XID reuse. Candidate tests were not run by
this reviewer; no corrected runtime result is claimed.

After the revised exact candidate is accepted, verify archive-extracted source
identity and test discovery before the capped offline focused run. Keep the
original red log, candidate results and any compile failures distinct. Packaging
tool checks are not checks of candidate native code.

Raw-event attribution, other window queues, global composition across different
live contexts, native callback lifetime, first-input behavior, shipping D21
adoption and owner UI activation remain outside this bounded result. No Wayland
or Preview investigation, Fork changes, builds, tests, native launch, cache edits
or external contact occurred in this review. Only this review document changed.

## Revised exact checkpoint: headless execution approved

Reviewed the complete revised `provenance/candidate-vs-baseline.diff` under
`target/native-toolkit/`, SHA-256:
`d679308f8f9cdcb1957a09dc2cef268f804916143549a1ae25833643ebf5efab`.
The live baseline-to-experiment tree diff independently matches that hash.
The preserved rejected tree also reproduces the original reviewed hash after
restoring only its original path labels in the diff. Comparing those trees
shows exactly two changed files: native constructor ownership/error handling
and the allocation-fixture test's name. Queue correction, production lookup,
per-record/post-callback checks and all behavioral assertions are unchanged.

**Approve packaging, compiling and running this exact revision's ten focused
`xim_channel_` tests through the isolated archive consumer. No blocking finding
remains for that bounded headless experiment.** This is permission to obtain
evidence, not a claim that compilation or tests have passed.

C1 is resolved by removing the new cleanup, not by proving it safe:

- `ime/context.rs:189` again transfers the Box to a raw pointer before native
  calls; `:210` and `:212` retain the upstream early-return checks; ownership
  is recovered only on success at `:218`. Origin-bearing initialization is
  the sole constructor difference from baseline. Neither `checked_ic` nor
  a new `XDestroyIC` call remains in this file. Error paths do not newly free
  callback data that a native XIC might retain.
- The inherited early-return leak now also retains the origin allocation.
  It is explicitly unresolved, not bounded by the successful-fixture Weak
  checks. Restoring upstream behavior is not an endorsement of native safety.
- The renamed unregistered-fixture-allocation test describes its actual
  Rust allocation/channel exercise. No assertions were weakened or removed;
  it still does not execute native construction, failure or destruction.
- The revised design/evidence explicitly retain native failure ownership,
  quiescence and reclamation as outstanding obligations. No new native
  lifetime mechanism or native invocation is part of this approval.

Before execution, verify the packaged/extracted source bytes against this
reviewed tree and retain archive identity plus discovery of all ten focused
tests. Use the approved pinned offline consumer route, one Cargo build job,
separate disposable package/cache/target locations and scratch Yori homes;
do not mutate the original cache or production manifests/lockfiles. Preserve
the baseline's one expected failure/one pass and retain candidate results
separately, including any failure rather than retrying unchanged into success.

The expected green result would establish only the controlled producer-channel
correction and its fixture registry/lifetime properties. Native OS reuse,
display-backed registration/reconstruction, constructor cleanup, cold typing,
all-platform identity, shipping adoption and UI activation remain unverified
or excluded. No candidate build/test or native launch was run by this reviewer.
Only this review document was updated; Preview and Fork remain untouched.

## Final evidence checkpoint: bounded result accepted

Independently reviewed the [final evidence record](agent-handover-xim-experiment-evidence.md#approved-archive-green-executed-once),
retained commands, discovery, execution, build and quality logs. **Accept the
bounded Linux XIM callback/channel/registry result.** No blocking discrepancy
was found in the approved source identity or controlled red/green evidence.
This is not acceptance of a clean quality gate or of native window safety.

### Identity and execution

- Recomputed the candidate diff and live-tree diff: both still match approved
  `d679308f8f9cdcb1957a09dc2cef268f804916143549a1ae25833643ebf5efab`.
- Independently hashed the actual archive:
  `fcfb4340967dafb1524cb93135a9a6c611d30bb1ae6c330ddcb200b5cb797e12`.
  Read-only comparison of its members against the approved source passed
  (excluding only the top-level directory name removed by path stripping).
  The compiler's recorded private package extraction also matches the approved
  tree, excluding only Cargo's extraction/checksum bookkeeping files.
- Registry records differ only in checksum; the replacement checksum and
  disposable consumer lock agree with the actual archive. Production manifest
  and lock hashes still match the recorded inputs. Retained source-identity
  logs are empty with recorded exit 0.
- Discovery lists the ten reviewed focused tests, including the renamed
  unregistered-allocation case; the recorded execution selects that same
  binary and filter. Its single retained run reports **10 passed, 0 failed,
  8 filtered**, exit 0. The baseline retains the expected old-text assertion
  failure and passing live control, exit 101. Neither was rerun by this reviewer.
- Locked offline Linux metadata, archived-library test compilation and the
  consumer check have recorded exit 0. These are the selected X11 package
  route, not standalone upstream dev/example or all-platform verification.

### Quality qualifications

The explicit Clippy-driver logs show analysis of both archived library/test
inputs and the same four warnings: three `manual_filter` diagnostics and one
`iter_kv_map`. Their retained normalized blocks compare equal, and the raw
locations/text agree with unchanged code and the shifted loop line. No new
candidate diagnostic is evidenced by these runs. The earlier fresh-dependency
Cargo Clippy result is not evidence of analysis. Exit 0 despite warning-denial
arguments does **not** satisfy the warning-free gate.

The focused new-file formatter record reports exit 0. Existing-file formatter
runs both report exit 1, with different output sizes (1,098 baseline lines;
1,056 candidate lines). Do not describe every formatting difference as inherited:
the candidate log includes the newly modified lookup closure at
`event_processor.rs:103`. The evidence correctly says existing *files*, not
identical unchanged debt. Formatting remains incomplete, including that changed
call site; this review does not waive its eventual correction. No formatter,
linter, compiler or test was rerun during this evidence review.

### Accepted claim and exclusions

The actual packaged producer-channel regression changes from red to green under
the controlled fixture, with positive control, per-record revalidation and
allocation/registry cases passing. It does not demonstrate OS XID reuse,
display-backed XIC registration, native callback quiescence, failed-constructor
reclamation or a fix for cold typing. The restored constructor failure leak
remains unresolved. B4 UI hold, B5 development-only scope and D21 adoption gates
remain intact; shipping and native activation are not approved.

Only this review document changed. No implementation, tests, cache, native
runtime, typing work, Preview or Fork activity was performed.

## Format-only revision: separate verification approved

Reviewed `target/native-toolkit/format-revision/provenance/format-only.diff`,
SHA-256 `c2c263337b14c6a98ea399f04f3b0c48d665f09a3d0e41596554ca64b5d70e46`.
The complete baseline-to-revision diff is
`d44c4067339b6fbd159aef6fb8fba2e32addb314b8025de2f79e9ab5bccd716d`.
Independent live-tree comparisons reproduce both hashes exactly.

The entire revision is one hunk in `event_processor.rs:103`, collapsing the
lookup closure's single tail expression. It preserves the lookup, borrow,
predicate and evaluation order; no state, side effect, assertion, test or
other source changes. The borrow inside `is_some_and` still ends before the
output callback. No semantic difference is introduced by removing this outer
closure-body block. The retained formatter output no longer flags that region;
the existing file still has other formatting failures, not rewritten here.

The prior tested archive still hashes to `fcfb4340…b797e12`, and its source
still reproduces approved diff `d679308f…ebf5efab`. The accepted evidence is
preserved rather than replaced by this formatting revision.

**Approve this exact revision for a separate isolated archive, consumer check
and one focused ten-test verification run under the existing headless limits.**
Before running, verify archived/extracted and compiler-input source identity
against the reviewed revision; retain the new archive hash, discovery, commands,
exits and results separately. This is a distinct formatting-revision check,
not a retry of a failed test or permission to overwrite the prior record.

No new archive/build/test result is claimed by this approval. The four prior
Clippy warnings and remaining vendor formatting are not waived or called clean.
All native-lifetime, constructor-failure, typing, shipping and UI holds remain.
Only this review document changed; no build, formatter, test or native runtime
was executed by this reviewer.

## Final format-revision evidence: E1 review closed

**Accept the separately verified formatting revision and close this bounded
E1 independent-review assignment.** No remaining finding blocks acceptance of
the controlled Linux callback/channel/registry experiment. This closes neither
the broader handover feature nor its native or shipping gates.

Independently recomputed the approved complete source diff:
`d44c4067339b6fbd159aef6fb8fba2e32addb314b8025de2f79e9ab5bccd716d`.
The actual separate archive hashes to
`dbc57c1ebd62a7e82046a51aede26e72e20c79d47f56c1950f7c2f688305d444`.
Read-only archive-member comparison against the reviewed source passed;
compiler-package comparison also passed, excluding Cargo bookkeeping only.
Both retained source-identity logs are empty with exit 0.

Read the separate discovery and execution commands/logs: the same artifact
lists all ten reviewed focused tests and its single retained run reports
**10 passed, 0 failed, 8 filtered**, exit 0. Packaging, locked Linux metadata,
archived-library/test compilation and offline consumer check each retain exit
0. No test, build, formatter or linter was rerun by this reviewer.

The original accepted archive still matches `fcfb4340…b797e12`; original green
and baseline red/control logs remain intact. Production manifest/lock hashes
remain unchanged. The [final evidence record](agent-handover-xim-experiment-evidence.md#separate-approved-format-only-revision)
correctly distinguishes this separate verification from the prior tested
artifact. The changed lookup-closure formatting issue is closed.

Explicit holds: prior Clippy analysis still has four warnings and was not
repeated for the format-only revision; unrelated vendor formatting remains
unclean. Native OS reuse, XIC callback lifetime/quiescence, inherited constructor
failure leakage/cleanup, cold typing and other platforms remain unproved here.
B4 UI hold, B5 development-only scope and D21 shipping-adoption requirements
remain unchanged. No native launch, activation or shipping approval follows.

Only this review document changed; no native, typing, Preview or Fork work was
performed. No further E1 review work is pending for this bounded checkpoint.
