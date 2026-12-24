# T10e.1 verification record

Development checkpoint, 2026-12-20. This is evidence, not stage sign-off.
The [design](agent-handover.md), [S-181 specification](agent-handover-scenarios.md)
and [gate](../gates/M10e.md) retain the required acceptance scope.

## Isolation

Commands use a short private scratch root (`scratch` below), distinct
`YORI_HOME=$scratch/h`, `YORI_APP_HOME=$scratch/a`,
`YORI_CONFIG_HOME=$scratch/c`, `NEXTEST_TEST_THREADS=4` and this worktree's
own default target directory. No publishing, installation, service changes,
credential changes, provider calls or other checkouts are involved.
The fixture catalog contains only a local stand-in, never an actual provider.

The command environment never changes HOME or CODEX_HOME. Review later
found that the existing smoke harness internally assigns scratch HOME to
its subprocesses. Further smoke execution was held and this boundary was
surfaced to the coordinator. On 2026-12-20 the coordinator instructed
proceeding with packaged smoke after that clarification request. The
existing harness's child-only scratch isolation is retained; command HOME
and CODEX_HOME are unchanged, with no new override behavior added.

## Baseline and preparation checks

With the environment above:

```sh
scripts/capped.sh cargo check --workspace --locked --offline -j 4
scripts/capped.sh cargo check --workspace --locked -j 4
scripts/capped.sh cargo check --workspace --tests --locked --offline -j 4
scripts/capped.sh cargo nextest run --workspace --locked --offline -j 4 \
  --no-fail-fast -E 'package(yori-app) & test(/handover/)'
```

- Initial offline check failed: locked 0.1.27 dependencies were not cached.
- The subsequent online workspace check passed (1m47s).
- Tests written before the preparation module failed to compile as expected.
- Preparation workspace/tests check passed (39.50s); missing public docs were fixed.
- A first regression run caught an incorrect test expectation about the reused
  editor's trailing-newline normalization. The expectation was corrected to
  compare the actual original buffer, not an invented representation.
- The subsequent focused preparation run passed all 18 tests (0.785s).
  These cover actual truncation/exact bounds/control removal, Unicode,
  multicursor/undo, context once, source identity/private availability,
  late clipboard answers across windows, content privacy and AltGr input.

```sh
CARGO_BUILD_JOBS=4 YORI_BIN="$released_yori" YORI_SMOKE_SHOTS="$scratch/shots" \
  scripts/capped.sh scripts/app-smoke.sh x11 1 handover::handover_preparation
```

This pre-integration preparation smoke passed (one test, 3.13s) against the
installed released daemon, using only scratch daemons and an ordinary
fixture shell. Screenshots were retained: `reviewed-brief`,
`long-line-start`, `long-line-tail`. Visual review caught overlapping wide
Unicode glyphs; measured grapheme layout replaced the earlier cell-only
rendering. Those screenshots do not verify the revised renderer or checked
launch/delivery. The smoke harness owns cleanup of its app/daemon/holders
and display server; no unrelated process was signalled.

## Published dependency checkpoint (before staging)

After wiring the approved three-call API:

```sh
scripts/capped.sh cargo check --workspace --tests --locked --offline -j 4
```

Fails against the published 0.1.27 client with four errors: missing
`yori_client::agent_handover`, `observe_handover_source`, `start_handover`,
and `paste_handover`. Disposable packaged dependencies are authorized,
but are not available to this check yet. No manifest/path-dependency
workaround is committed. Integrated tests/clippy cannot honestly be claimed
passed until that dependency is supplied.

`scripts/capped.sh cargo deny check` passed: advisories, bans, licenses
and sources all report `ok`. It reports duplicate-version warnings in the
unchanged dependency graph; these were not suppressed or changed here.

New regression cases cover source observation before context, explicit
single dispatch/no brief argv, unknown start, deliberate-only retry after
definite paste refusal, unavailable destination, preserved reinspection,
exact returned IDs across windows and StartUncertain mapping. New smoke
cases use a raw PTY stand-in to compare exact bracketed bytes without Enter
and check original-tab usability; overlay keyboard/IME/wheel isolation and
long Unicode edit/copy are also covered in executable smoke tests. These
new cases are **not run yet** against the integrated API.

## Remaining gates

- Repeat checks, units and smoke against the final packaged snapshot.
- Checked-delivery smoke with the corrected direct native fixture.
- Real scratch-daemon refusal/race scenarios in S-181. Stand-in results must
  remain distinct from installed-agent interoperability, which is unrun.
- Native macOS/Windows manual input matrix is unrun on this Linux host.
- Final independent full-diff review after tests stabilize; owner workflow review.

`cargo fmt --all --check` and `git diff --check` passed at an intermediate
checkpoint; rerun after final changes. A subsequent new nested smoke module
path initially failed formatting resolution and was corrected with explicit
module paths, consistent with the smoke root's path-based modules.
Whole-diff review and `wc -l` are repeated as implementation proceeds.
All new source/docs files are below 400 lines. Existing large smoke code is
unchanged except its module registration; unrelated formatter churn was
removed. Existing oversized workspace construction and IME dispatch are
not enlarged: privacy state belongs to the machine, and overlay IME handling
is a focused helper. Large client/scenario docs remain untouched.

## Independent review corrections

The independent app review's two P1 findings have focused implementation
changes, pending integrated execution and re-review:

- `model/handover/protocol.rs` retains the destination's exact IDs;
  `workspace/handover/operations.rs` refuses Show/Paste after a live pane is
  rebound to another terminal or session. Model regressions cover both
  replacements, missing panes and unchanged-target success.
- `ui/handover/composition.rs` owns pending IME per window/generation and
  resets on context changes through the existing IME lifecycle. Unit cases
  cover close/hide/reinspection, empty preedit, reopen and focus loss. Smoke
  cases exercise composition Enter/Escape, close/reopen and hide-to-inspect,
  compare the clipboard and raw PTY bytes, then prove deliberate input works.

The repeated capped workspace check still fails on the same four absent
published-client API symbols. Capped workspace all-targets clippy with
`-- -D warnings` also stops on those errors, not a passing lint gate.
The coordinator also identified a shared confirmed-start-before-listing
lifecycle defect. The focused confirmed-place correction was adapted here
from the parallel app lifecycle diff, with coordinator authorization. The
handover regression covers subsequent rebuilds, older listings and eventual
listing while preserving exact target IDs/tab and the original source;
the final Show/Paste checks remain bound to those IDs. Execution is pending
the staged package, not claimed passed.

## Disposable package verification in progress

The coordinator supplied real `.crate` archives, a plain app source copy and
an isolated Cargo home after the combined public API stabilized. Only owned
app source/docs corrections are synchronized from this worktree; the copy's
staged manifest/lock and package checksums remain intact. Production manifests
and lockfiles are unchanged. With `snapshot` naming that disposable root:

```sh
cd "$snapshot/handover"
env -u CARGO_TARGET_DIR CARGO_HOME="$snapshot/handover-cargo-home" \
  CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=2 NEXTEST_TEST_THREADS=4 \
  YORI_HOME="$snapshot/handover-home" YORI_APP_HOME="$snapshot/handover-app" \
  YORI_CONFIG_HOME="$snapshot/handover-cfg" \
  scripts/capped.sh cargo check --workspace --all-targets --locked --offline -j 2
```

This all-targets check passed in 3m16s. Focused nextest passed all 50
selected tests in 5.433s with the same environment and
`cargo nextest run --workspace
--locked --offline -j 2 --no-fail-fast -E 'package(yori-app) &
(test(/handover/) | test(/pane_menu::/) | test(/tabs::start_tests/) |
test(/model::state::tests/))'`. This run covers exact destination rebinding,
confirmed-before-listing lifecycle, uncertain start, source authority,
context/editor bounds and the initial IME cases. It predates the native
reset correction below. Updated source then passed all 52 selected tests
in 7.647s (35.37s incremental compilation), including all six composition
regressions. No backend executable or real-provider
interoperability is assumed from package compilation or unit tests.
The initial source synchronization command failed because a zsh special
variable shadowed command search; no copies were made by that attempt.
It was corrected using a non-special filename variable in bash.

The 2026-12-19 independent re-review resolved exact destination binding at
source-review level. Its queued-nonempty-preedit P1 and no-commit
cancellation P2 led to the native
Disabled/Enabled acknowledgement correction is implemented with regressions
for queued nonempty updates and direct commits after cancellation without
an old commit. Smoke injections batch the close/hide click and old queued
events before the native reset acknowledgement, rather than pretending a
commit injected after that boundary is old. These unit regressions pass.
The 2026-12-20 independent re-review resolves both remaining IME findings
at static implementation-review level, with no additional narrow source
blocker. It explicitly does not sign off runtime/native acceptance or
the separately adapted confirmed-start lifecycle change.

Staged `scripts/capped.sh cargo clippy --workspace --all-targets --locked
--offline -j 2 -- -D warnings` found two `manual_clamp` warnings in the new
handover card dimensions. Both were corrected using `clamp`; the follow-up
workspace/all-targets check passed with warnings denied in 46.00s.
No unrelated warning suppressions were added.

Full app library regressions use the same isolated environment:
`scripts/capped.sh cargo nextest run --workspace --lib --locked --offline
-j 2 --no-fail-fast -E 'package(yori-app)'`. The preparation-close test now
calls the real close operation and expects only descriptor Forget, rather
than removing the draft directly. The first full run reported 1223 passed
and one failed in 105.097s: the non-Mac echo regression's exact menu list
needed the new Handover action. That expectation is corrected without
changing echo behavior; the corrected full suite passed all 1224 tests
in 113.946s, before the idle-Disabled smoke correction below. The coordinator has
now supplied the combined backend executable for explicit `YORI_BIN` use.
After the coordinator's instruction to proceed, packaged X11 smoke is
running with the supplied backend and the standard harness's existing
child-only isolation:

```sh
YORI_BIN="$combined_yori" YORI_SMOKE_SHOTS="$snapshot/handover-shots" \
  scripts/capped.sh scripts/app-smoke.sh x11 1 \
  handover_preparation handover_checked_delivery \
  handover_overlay_does_not_send_keys_ime_or_wheel_to_source \
  closed_or_replaced_review_discards_late_ime_commit
```

This uses the same offline Cargo environment and two-job limit above.
Only local fixture shells and the bounded stand-in agent are launched;
no installed provider interoperability is claimed.

The first packaged X11 smoke failed all four cases in 3.74s, exposing two
issues rather than acceptance evidence. The delivery test used a nonexistent
`list --json` CLI command; it now checks the normal `ls` output alongside
the actual stand-in argv. The editor cases exposed idle native Disabled
events unnecessarily creating a quarantine with no pending composition.
Disabled now preserves Idle while pending/canceled compositions still wait
for Enabled. A seventh unit regression covers fresh input after an idle
Disabled event; this narrow correction is sent for independent re-review.
That corrected run still failed all four cases in 3.27s: the Xvfb smoke
never gave the app simulated keyboard focus, so editor IME was not routed
as a focused editor. The fixture now sends the existing focus input event
before opening review. Automation focus uses the same synchronizer as
native focus, including a same-batch focus-loss/return regression. This
does not supply a fake native IME acknowledgement or relax quarantine.
The third X11 run passed all four preparation/input-isolation cases in
the five-test run (12.39s total). Actual Unicode review, horizontal cursor
following and Copy were checked in retained reviewed-brief/long-line-start/
long-line-tail screenshots: wide graphemes no longer overlap and the tail
is reachable. These are synthetic IME injections, not native IME evidence.

The fifth case, checked delivery, failed: checked launch returned exact
IDs, created the expected same-host/folder tab, preserved source, and the
stand-in displayed its prompt, but explicit paste received the definite
`TargetUnavailable` refusal. No fallback/retry was introduced. The coordinator
identified the fixture's shell/env wrapper as deliberately unsupported by
native launch verification, not a production contract defect. The fixture now
copies the native Rust test executable and supplies literal catalog arguments
directly; its exact argv is asserted. Production verification is unchanged.
S-181 delivery remains unverified until the corrected fixture passes.

The next unit compilation and first Wayland attempt hit the temporary
filesystem's `Disk quota exceeded` error; Wayland had not started its
compositors or tests. After confirming the failed build had exited, only
this disposable app copy's incremental cache was removed. Package archives,
compiled dependencies, screenshots, logs, other tracks and shared caches
were preserved. `/tmp` then reported 11 GiB available. Verification resumes
without changing Cargo profiles, dependency sources or the target directory.

After cache cleanup, the same four preparation/input-isolation checks passed
on Wayland: four tests, 6.24s, one of one runs, three independent headless
sways. Checked delivery was deliberately excluded pending its daemon
refusal investigation, not reported as passed. Source keyboard/IME/wheel
isolation, close/reopen and focus-round-trip cancellation all pass on both
display backends through synthetic automation input. Native candidate
windows and real IME reset acknowledgements remain acceptance work.

Disposable-package `just app-reaches-its-allowlist app-scenario-end-apart`
passed, proving the app's dependency boundaries remain intact.

Whole tracked diff and new feature modules reviewed again; `git diff --check`
and repository `cargo fmt --all --check` pass. `wc -l` covers every touched
and new file: new source/docs remain under 400 lines. Existing smoke root
is 6677 lines (test exemption), with only the two module-registration lines
changed. Existing long functions remain pre-existing debt; no unrelated
smoke/install formatting changes remain.

The latest app library run passes all 1225 tests in 114.955s, including the
seventh idle-Disabled regression and same-helper automation focus correction.
Workspace/all-targets clippy with warnings denied passes in 50.53s.
These results use the earlier packaged snapshot; the coordinator has supplied
a fresh final archive snapshot for repeat verification without replacing the
earlier evidence or changing production manifests/lockfiles.

Final-snapshot verification uses its private Cargo home, offline locked
resolution, one Cargo build job, four nextest threads and fresh short scratch
Yori homes. Only owned source/docs corrections are synchronized; disposable
manifests, lockfile and registry packages are preserved. All-targets check
passed in 5m13s using `scripts/capped.sh cargo check --locked --offline
--workspace --all-targets -j 1`. Clippy and full app library tests follow.
The earlier snapshot, logs and screenshots remain intact.
The corrected fixture uses a copied native Rust executable, literal test
arguments in its scratch catalog and a scratch-only artifact environment
variable. It never invokes a provider, shell wrapper or `env` wrapper.
Final independent review is requested for this fixture, the idle-Disabled
correction, automation focus synchronization and confirmed-before-listing
lifecycle; the earlier narrow review did not cover all these changes.

The subsequent independent review found a further P1: direct Commit without
Preedit could cross an idle editor context change. The restored implementation
now arms AwaitingDisabled for every context reset, including Idle, and keeps
unsolicited Disabled while Idle distinct. New rejecting regressions cover
close/hide/launch/reinspection, idle focus round-trip and legitimate direct
Commit after Disabled→Enabled. A close-without-Preedit smoke is also written.
The ongoing final-package 1225-test baseline predates this correction and
does not prove it. Native/synthetic lifecycle-state separation is proposed
for independent design review before extending the automation adapter.
No arbitrary fresh text clears quarantine; native IME acceptance remains open.

Final-package all-targets clippy passed with warnings denied in 1m03s,
before the direct-Commit correction. The full library test build continues
with one job; no process or source work was discarded on interruption.

That final-package baseline finished: all 1225 library tests passed in
207.893s after a 6m52s build. The direct native fixture independently passed
checked-delivery X11 smoke in 2.73s, proving exact literal argv, same folder,
no initial delivery, exact bracketed bytes without Enter and original source
usability. Both runs predate the latest direct-Commit/lifecycle fixes.

To establish a rejecting regression, only the new composition tests were
copied into the unchanged final-package baseline. The focused nextest filter
`package(yori-app) & test(/ui::handover::composition::tests/)` ran ten tests:
seven passed and three failed in 0.075s. Direct Commit after close routed to
Other; focus round-trip and requested idle reset routed to Editor instead of
Discard. These are the expected pre-fix failures, not acceptance passes.

The reviewed P2 ordering is corrected by retaining the actual Disabled
acknowledgement across context changes, including an initially disabled Idle
context. Native and injected lifecycle/preedit states are separate; both run
the same reset/quarantine implementation. New positive and cross-source
regressions accompany the explicit synthetic lifecycle adapter. Full native
reset emission/order remains unverified. Final source re-review is requested.

The corrected final-package focused run passes all 60 selected tests in
9.458s (46.11s build), including all three formerly failing direct-Commit
cases, acknowledged-disabled reopen/focus return, initially disabled Idle,
and cross-source acknowledgement/preedit isolation. The filter also includes
the new explicit automation lifecycle parser regression. All-targets clippy
passes with warnings denied in 33.28s. The full library run passes all 1232
tests in 208.010s. Six synthetic handover smoke checks per display backend
are running next; none of these results closes the native ordering finding.

The final-package dependency-boundary recipes both pass. `cargo deny check`
exits zero (advisories, bans, licenses and sources report okay), but emits
pre-existing duplicate warnings and staged-index failures checking yanked
status (`invalid type: null, expected a boolean`). Yanked-status coverage in
this disposable registry is therefore incomplete, not a clean deny result.
No registry metadata or repository dependencies were changed to hide it.

The latest independent review accepts native/injected source separation and
the legitimate already-disabled boundary reuse, but finds a distinct P1:
the adapter still emits overlapping false/true requests, allowing Enabled one
to release reset two. A focused serialized-request design is proposed in
[native reset coordination](agent-handover-ime-reset.md), awaiting independent
review before implementation. The passing unit/synthetic checks do not prove
this newly identified callback ordering. No native acceptance is claimed.

The six-check synthetic run finished: Wayland six of six passed in 5.79s;
X11 five passed and the close/reopen composition check failed in 6.32s.
Its screenshot retained the unchanged 17-byte brief and active preedit,
but the clipboard helper returned empty. The X11 runner shares one clipboard
across three concurrent checks; Wayland already gives each a compositor.
Handover clipboard checks now acquire the harness's existing exclusive turn
only when no independent compositor exists. No production input guard or
assertion was weakened. With that isolation correction, all six X11 checks
pass in 11.90s. The failing run and screenshot are retained.

The latest captured long-line tail visibly reaches the Unicode brief's end
with its caret; the start view and exact copy/edit assertions cover the other
end. The checked-delivery review visibly retains task/next steps, original
tab, explicit destination/paste controls, byte bounds and history disclosure.
These are actual app screenshots with synthetic input and a native Rust agent
stand-in, not evidence of provider-agent or native IME interoperability.

After the clipboard isolation correction, all-targets clippy with warnings
denied passes again in 1.32s. Repository formatting and diff whitespace checks
pass. Whole tracked diff and new feature modules were reviewed again, and
line counts regenerated for every touched/new file: source/docs stay below
400 lines, apart from the existing test-root exemption. Existing overlimit
functions are not enlarged. No owned app/scratch runtime processes remained
after the completed smoke harnesses; no unrelated process was signalled.

The subsequent approved serialized-reset implementation, production adapter
regressions, complete 1243-test run and both synthetic/native display results
are recorded separately in [native reset coordination](agent-handover-ime-reset.md).
That record includes the native X11 first-input failure; earlier passing
synthetic evidence must not be read as complete platform acceptance.
