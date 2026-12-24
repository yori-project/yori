# Independent review: native fork app scenario

Date: 2026-12-20. Status: **S-182 evidence review complete; Linux stand-ins only**.
Scope: [S-182 design](native-fork-app-scenario.md) under
[locked M10c](../gates/M10c.md), its app-person assertions and app-owned typed
fixtures. Lorentz owns implementation; findings are coordinated through the
parent. No production changes or other feature investigation are authorized.

## Checkpoint and disposition

Initial source checkpoint: 2026-12-20 04:21 UTC. These were integration
gaps, not claims that the actively changing scenario is finished or that its
runtime has failed. Inspect the completed diff and prerequisite test results
before permitting an actual app scenario. This initial checkpoint withheld
runtime approval; the final disposition below supersedes that hold.

The compiler-output and shell-startup concerns are source-corrected:
`crates/app-scenarios/scenarios/native_fork/fixtures.rs:5` places compiled
output under the harness target directory, not the world root.
`crates/app-scenarios/scenarios/native_fork/fixture/main.rs:24` recognizes
both bash argv0 forms; `fixture/arguments.rs:25` admits the precise scratch
integration rcfile invocation without reading that file. Arbitrary shell
commands remain rejected. Their runtime compatibility is not yet verified.

The reviewed checkpoint also separates command name from catalog identity:
`crates/app-scenarios/scenarios/native_fork/mod.rs:21` pairs claude with
claude-code and passes the latter to readiness checks. Codex uses codex for
both. The parent-reported Claude readiness mismatch is source-corrected at
this checkpoint, not runtime-verified.

## Initial integration findings (resolved at final review)

### P2: Establish independent scratch folders for the two cases

`crates/app-scenarios/scenarios/native_fork/mod.rs:29` starts both sources with
Program::Default; no case-specific folder is established before the neutral
source token. `fixture/main.rs:47` execs in the inherited working directory,
while line 62 creates the fixed source-proof name with create_new. Thus two
sources in the default folder collide, and the existing capture-proof also
contaminates the second case's ordinary-startup assertion at `mod.rs:38`.
Create and select distinct scratch folders for the cases, and assert each
source's observed folder before Fork. Parent has relayed this; builder fixing.

### P2: Assert private sessions from authoritative listing facts

`crates/app-scenarios/src/person/at_app/native_fork.rs:74` checks ready/program
and observed mark, but `listed` at line 107 only matches identities. No privacy
assertion protects the source or destination. A passing ready marker cannot
prove the design's private-session requirement. Require known private facts
for both exact sessions, scoped to their machine; missing information must
not count as false/shared-off. Parent has relayed this; builder fixing.

### P2: Check executable selection before the action, not only afterward

`crates/app-scenarios/scenarios/native_fork/mod.rs:36` reads the source proof,
but does not check its executable before clicking Fork at line 40.
`fixtures.rs:53` verifies both executables only after the child starts.
Copying the expected binaries (`fixtures.rs:19`) does not itself assert that
the destination lookup selects them. The design explicitly requires this
preflight so a wrong lookup cannot launch a real provider before the test
reports failure. Establish the scratch source executable and destination
selection boundary before Fork, without evaluating arbitrary shell commands
or consulting real profiles. This is a missing safety precondition, not an
observation that an external program has actually run.

#### Accepted way to establish the fixture selection boundary

The parent reports the fresh process-machine harness clears its environment,
sets HOME to scratch and sets PATH to the scratch .bin followed by /usr/bin
and /bin. Under that explicit harness contract, controlled first-match
selection is sufficient; no public daemon executable-discovery query or new
production API is required. This is fixture safety, not inferred daemon
authority or a general executable-resolution guarantee.

Before the menu action, verify the named scratch copies are executable regular
files rather than symlinks and match the reviewed compiled fixture; verify the
source's actual loaded executable where permitted. The scratch directory and
copies must stay controlled for this case. The selected typed shell preserves
that PATH, reads no profiles and admits only the exact capture payload, whose
environment emission uses an absolute system utility. With these conditions,
the first executable match is the fixture, not a provider elsewhere on PATH.
Merely checking a source proof or inspecting the invoking reviewer's PATH is
not a substitute for the documented machine-environment contract.

This accepts the proposed precondition on its merits, not a claim that the
final scenario implements or has verified it yet. No protected daemon
environment inspection is needed; denied process inspection must remain denied,
without relaxing host protections. If required evidence is unavailable, report
that limitation rather than manufacturing a successful check. Final runtime
approval remains held until the completed fixture delta is reviewed.

### P2: Count listed terminal identities, not visible panes

`crates/app-scenarios/src/person/at_app/native_fork.rs:91` calls panes.len()
the terminal count; `child` at line 44 requires that count to increase by one.
This proves one displayed pane, not one new daemon terminal. An unintended
extra start without an attached pane would escape the assertion. Compare the
exact machine-scoped terminal identity sets from public listing facts before
and after: one added child, no removed original IDs. Retain the separate pane
and tab identity assertions; those test a different property.

## Positive evidence and limits

- The scenario invokes the real pane context menu through app-person pointer
  input (`mod.rs:39`), not the direct fork command or a client/model bypass.
  `native_fork.rs:29` requires a live focused child in a distinct tab/session/
  terminal on the same machine and folder, with the original identity retained.
- Native resume and fork vectors are exact literal matches in
  `fixture/arguments.rs:11`. Wrong IDs, picker arguments and extra fields
  refuse; readiness and pings contain no UUIDs. The fixture does not fabricate
  daemon metadata or provider history, read profiles or invoke a provider.
- The only shell evaluation is the exact fixed capture payload through
  non-login /bin/sh with ENV/BASH_ENV removed (`fixture/main.rs:34`). Neutral
  startup tokens exec fixed scratch paths. Arbitrary remoteExec forms must
  remain rejected; do not broaden the parser merely to make unrelated helpers
  work. Current scenario source adds no such remoteExec call.
- Proof records and separate source/child pings support continuing processes;
  the current `fixtures.rs:55` also checks live loaded executables. Fixture
  proof is not evidence of actual provider history semantics.
- Parent confirms id_address formats the full u64 as # plus 16 hex digits;
  this is not a short alias. App pane state serializes typed IDs through
  as_str (`crates/app/src/model/state/panes.rs:79`). The encoding concern is
  resolved, subject to machine scoping. The existing original/child comparison
  includes machine identity; source acquisition must also be scoped to the
  expected machine rather than relying on terminal-ID uniqueness across hosts.

No Cargo, fixture process, app, daemon, display or scenario was run by this
reviewer. No compile/test pass or runtime safety acceptance is claimed. Final
approval still needs the completed source delta, parser/catalog verification,
coherent packaged inputs and the recorded post-login-capture daemon identity.
Any subsequent execution must retain isolated Yori homes, the supplied offline
inputs, the private harness display and harness-owned process cleanup. This
Linux stand-in scenario cannot close native Mac/Windows or installed-provider
compatibility requirements. No production code, Preview or handover native UI
was inspected or changed for this assignment.

## Final settled-source review and runtime disposition

2026-12-20, after the implementation-ready checkpoint. **All four P2 findings
are closed at source level. No blocking finding remains in the reviewed
scenario, typed fixtures or narrow privacy-automation delta. Approval is
granted for the isolated Linux S-182 attempt described by the design.** This
is permission to collect runtime evidence, not a claim that S-182 has passed.

### Corrections independently inspected

- **Folders:** `crates/app-scenarios/scenarios/native_fork/mod.rs:62` obtains
  the case-specific expected folder before the public source-start step.
  `fixtures.rs:52` creates/canonicalizes folders under the scratch machine;
  `source_proof` at line 58 requires the fixture's actual cwd to match that
  expected folder before Fork. The documented harness start contract supplies
  that cwd. No marker cleanup hides a collision; create_new remains in use.
- **Private sessions:** `crates/app-scenarios/src/person/at_app/native_fork.rs:180`
  requires matching machine/session and explicit shared=false. Source/child
  readiness, exact identity checks and post-ping verification use this path.
  Missing, null, shared or wrong-machine facts cannot qualify.
- **Complete identity sets:** `native_fork.rs:125` gathers full terminal IDs
  from all listed sessions of the selected machine, checks known listing facts
  and rejects malformed/duplicate IDs. `machine_sessions` at line 140 requires
  the local machine and complete session-row count. `only_child_added` at
  line 150 requires precisely the prior set plus the new child ID; it cannot
  pass by adding an orphan and removing an original. `unchanged` at line 60
  checks that same resulting set again after both pings. Pane/tab counts are
  separate. The four helper regressions include incomplete listing, wrong
  machine, unknown privacy, unopened terminals and same-count substitution.
- **Executable preflight:** `crates/app-scenarios/scenarios/native_fork/fixtures.rs:29`
  verifies both named copies are executable regular non-symlink files matching
  the compiled fixture, before each case (`mod.rs:35`). Source proof invokes
  the actual loaded-executable check at `fixtures.rs:96` before the menu;
  pair checks repeat it after launch and pings. This satisfies the controlled
  harness-PATH boundary accepted above, without a new authority query or
  protected daemon-environment inspection. Errors remain failures.

The actual menu action, distinct child tab/session/terminal, unchanged source,
same machine/folder and independent input checks remain intact. Machine-scoped
source selection is now explicit (`native_fork.rs:35`); command/catalog fields
keep claude separate from claude-code. The fixture still rejects arbitrary
commands and keeps UUIDs inside its strict argv parser. No fallback shell
evaluation, profile read, metadata injection or real-provider call was added.

### Narrow public privacy-automation delta

`crates/app/src/model/state/sidebar_rows.rs:69` serializes the received shared
fact only when listed_role is available. The unavailable-session row at line 95
uses null. This exposes an existing fact without changing permission or launch
decisions. The regression at `crates/app/src/model/state/tests.rs:27` verifies
private, shared and cached/null serialization. The scenario additionally
requires a local complete listing; unknown privacy is not inferred private.
No production file was edited by this reviewer.

### Settled source and prerequisite evidence

The six scenario/fixture/helper files were read and their SHA-256 values
rechecked unchanged during this final review. Their final modification times
are at or before 04:31:33 UTC; this is no longer the earlier mid-edit snapshot.
The parent subsequently confirmed Lorentz's ready checkpoint and directly
read the prerequisite logs. The repository's
[verification record](native-fork-app-scenario-verification.md) records:

- Standalone strict parser: **3 passed**, warnings denied.
- Packaged parser/catalog/privacy/identity-set selection: **11 passed**,
  1323 skipped; final-source all-target check **10.11s** and warnings-denied
  all-target Clippy **55.89s**.
- Formatting, diff and complexity gates passed; restored/consumer source
  comparison is empty. The previous four hook violations have a builder-
  recorded clean complexity gate, not an independent measurement here.

These are builder-recorded results, with direct log confirmation by the
parent; this reviewer did not run Cargo, independently rerun the tests or
inspect the external snapshot logs. The source review is independent. The
identified backend is the post-login-capture binary and packaged inputs in
that verification record, not the older frozen backend.

Approval applies only to this reviewed source and the recorded packaged
inputs: scratch Yori homes, private harness display, controlled fixture files,
no profiles/providers/external calls, and harness-owned cleanup. Preserve any
first failure; a failure is not permission to broaden shell forms, relax host
protections or retry unchanged until passing. Source or fixture changes need
delta review. No actual scenario was launched by this reviewer; installed-agent
history semantics, Mac/Windows support, full soak and stage acceptance remain
unverified. Preview remains paused and outside this assignment.

## First run and durable evidence correction

The parent directly observed the first actual S-182 run pass in **4.514s** for
both cases, in `fork-happy-s182-first.log`. This reviewer has not yet inspected
that log/report. The assertion result remains valid; it does not establish
that a screenshot or final state survived cleanup. The parent also confirmed
all five model-state tests. Full app-library testing is subsequent work, not
claimed passed here.

### P2: Passing-run shot/state retention is incomplete

`crates/app-scenarios/scenarios/native_fork/mod.rs:38` writes the screenshot
under world.root(), the runtime scratch directory. It saves no final state.
`crates/app-scenarios/src/person/at_app.rs:150` requests a shot at the supplied
path but does not register or copy it into durable report storage. The separate
`crates/app-scenarios/src/app/evidence.rs:18` path captures shot/state for a
failed run; its registration at lines 25 and 35 is not invoked by keeps_a_shot.
The documented automatic report evidence is likewise failure-only
(`docs/engineering/scenarios.md`, app-person evidence).

Together with the parent-observed passing report containing only summary/story,
this confirms a retention gap. No retained first-run image/state is claimed.
Whether any scratch image still exists has not been independently checked;
the source provides no durable-success retention guarantee.

### Approved narrow design, not yet corrected-run permission

Save the final screenshot and final JSON state under the app-owned target
directory keyed by the existing fixture compile run ID
(`crates/app-scenarios/scenarios/native_fork/fixtures.rs:5`), outside world.root().
Use the existing shot and state APIs through the scenario/app-person layer;
no production endpoint, harness-wide retention policy or provider integration
is needed. Preserve earlier runs and record the retained artifact locations.

Capture after both cases and their existing final identity/input assertions,
before app/world teardown. Propagate capture, serialization and write errors;
do not substitute cached state, fabricated output or silently skip evidence.
Keep source/destination checks, literal argv validation, profile/network
restrictions, scratch ownership and cleanup unchanged. The retained artifacts
must be checked after cleanup before describing them as durable evidence.

**Design approved on those terms.** Independently review the completed narrow
delta and applicable verification before one corrected-source S-182 run.
Do not retry the unchanged source: the additional run must validate the actual
retention correction, while preserving the first pass as separate evidence.
No implementation or runtime command was executed by this reviewer. Native
Linux stand-ins still do not establish provider history or Mac/Windows support.

## Retention implementation review

**Source delta accepted; no new finding.** Approve one corrected-source S-182
attempt once the parent confirms the final targeted checks pass and the staged
consumer matches this reviewed source. At inspection the verification record
still described packaged check/Clippy as running; their success is not inferred.
This is a changed-source evidence run, not an unchanged retry of the first pass.

`crates/app-scenarios/src/person/at_app/native_fork/evidence.rs:6` creates a
fresh directory, obtains a checked screenshot, queries live public app state,
and writes JSON through create_new with serialization/write errors propagated.
Its recorded step contains the retained directory. A preexisting directory or
file fails rather than overwriting earlier evidence; no cached state or success
fallback is used. The helper's SHA-256 at review is
`64d49c2712545573f59d716af8c2f92305aac2e598ae6c15305ae1fe8c0f48dc`.

The checked screenshot API at `crates/app-scenarios/src/person/at_app.rs:215`
requires reply.ok=true and propagates failure, unlike the original helper.
`crates/app-scenarios/scenarios/native_fork/mod.rs:38` calls retention only
after both complete cases, using shell.with_file_name("evidence"). The shell
already resides under this run's own target fixture directory, so evidence
is outside the disposable world root without changing HOME or cleanup policy.
The other wiring change is the focused helper module export.

The scenario's source setup, menu, exact identity/folder/privacy/executable
checks and both pings are unchanged on inspection. Fixture setup, parser,
native process body, identity-set tests and privacy serialization files retain
the hashes from the approved checkpoint. No production change or new runtime
capability is introduced by retention.

The parent directly observed **1206/1206 app-library tests passing in
209.420s**. This independently confirms the builder's recorded result but is
not this reviewer's execution and does not verify retained screenshot/state.
No Cargo or runtime command was run here. Following the corrected run, inspect
the new log/story and both artifacts after scratch cleanup; verify the image
is readable and state is parseable, consistent with the completed cases.
Keep the first report unchanged. Until that evidence is inspected, durable
retention remains a source-corrected requirement, not a demonstrated result.

### Final ready checkpoint

The parent relays Lorentz's settled retention checkpoint: final check, Clippy,
source synchronization and complexity gates pass; no runtime processes remain.
The parent accepts the narrow approach. The reviewed evidence helper hash and
final call were rechecked unchanged. The conditional execution gate above is
therefore satisfied: **approve one isolated corrected-source S-182 run now**,
with the same frozen backend, packages, scratch isolation and cleanup contract.
No further source change is authorized by this approval. Post-cleanup artifact
inspection is still required before claiming durable evidence; preserve the
first pass and distinguish this correction run from it.

## Final evidence disposition

**Accepted: the reviewed Linux S-182 assertion and durable-retention scope is
complete, with no outstanding finding in this review.** The finalized
[verification record](native-fork-app-scenario-verification.md#corrected-retention-run-and-final-disposition)
was independently read against the approved source and retention requirements.
This does not sign off the full fork feature or its unsupported platforms.

The record distinguishes the first assertion pass (**4.514s**, no retained
shot/state) from the single approved corrected-source pass (**4.975s**,
`fork-happy-s182-retained.log`). The corrected report is
`target/scenarios/S-182/20261220T063528.058302Z/`; neither result is represented
as an unchanged retry. Runtime assertions cover both command/catalog cases,
the actual menu, native literal-ID forms, same-machine/folder creation, exact
private terminal sets and independent source/child responses.

Durable artifacts are recorded under
`target/native-fork-fixtures/yori-sIXPN2/evidence/`, outside the deleted runtime
root: a 56609-byte PNG and 48070-byte JSON, each with a SHA-256 in the record.
The parent directly opened the PNG and parsed the JSON after cleanup, confirming
five private live sessions including the initial home and both native pairs,
distinct IDs/tabs, matching folders and the visible Claude source acknowledgement.
The screenshot is not evidence of hidden-tab responsiveness; that comes from
the scenario's separate input assertions. This closes the retention P2 without
retroactively claiming the first run retained images.

The record also preserves parser/catalog/privacy/set gates, final checks and
Clippy, the **1206/1206 app-library pass in 209.420s**, unchanged staged/restored
source checksums and frozen input identities. The parent directly confirmed
the runtime and app-library results. Cleanup evidence records the removed world
root and no remaining matching processes; a self-matching inspection and a
mistyped runner filename are disclosed as corrected inspection errors, not
hidden scenario failures or further runtime attempts.

**Evidence boundary:** this reviewer reviewed source and the finalized record,
not the external raw runtime logs, PNG or JSON directly. Artifact decoding,
JSON contents and post-cleanup existence rely on the parent's first-hand
inspection, independently of the builder's record. No Cargo, scenario, process
inspection, signal or production change was performed in this closing review.
Source is held; no additional fork run is requested.

The demonstrated scope is real Linux app/menu/PTY integration with native
stand-ins and durable artifacts. Provider history semantics, installed-agent
compatibility, Mac/Windows support, the full workspace soak and manual input
matrix remain unverified. No publishing, merging or stage completion is implied.
