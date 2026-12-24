# Native fork application verification

Gate [M10c](../gates/M10c.md); [design](fork-conversation.md).
This records local verification, not release readiness.

## Source and package provenance

The restored fork worktree is based on
`55c845e4dae89a8ca216f36a11a7d66cea378878`, with its reviewed uncommitted
feature changes preserved. The verification copy is the fork app in disposable
snapshot `yori-BmHq`. Both the saved snapshot HEAD and restored HEAD match.

The approved workflow uses real local crate archives and registry index records
in a disposable Cargo home. No path dependency, publication, production lockfile
change or shared Cargo-cache replacement was used. The default published
0.1.27 API still lacks native fork; these results do not claim it builds this
feature. Shipping needs the supporting published client/protocol and daemon.

The snapshot's relevant archive SHA-256 checksums are:

| Archive | Checksum |
|---|---|
| yori-client-0.1.27.crate | d1b09c6a38008cb30a3b59a62264170a679aeed9a7f170fdcbf68f52c3cce034 |
| yori-proto-0.1.27.crate | bd64f83f63d7c2744465f1e8d3d9d6532b9df5fa93ff946343c6f20ad871b731 |

After the first test run, checksum-based `rsync -anrci` comparisons of all
`crates/app/src/` and the changed S-102 pane-menu scenario produced no output
against the verification copy. At that checkpoint only verification docs had
changed after the copy. The later UI review corrections below require source
resynchronization and new checks. Restored manifests and Cargo.lock have no diff.

## Commands and results

Commands ran from `/tmp/yori-BmHq/fork` with these isolated settings; HOME and
CODEX_HOME were not changed:

```sh
export CARGO_HOME=/tmp/yori-BmHq/fork-cargo-home
export YORI_HOME=/tmp/yori-BmHq/fork-home
export YORI_APP_HOME=/tmp/yori-BmHq/fork-app
export YORI_CONFIG_HOME=/tmp/yori-BmHq/fork-cfg
export CARGO_NET_OFFLINE=true NEXTEST_TEST_THREADS=4 CARGO_BUILD_JOBS=2
unset CARGO_TARGET_DIR
scripts/capped.sh cargo check --locked --offline --workspace --all-targets
scripts/capped.sh cargo nextest run --locked --offline --workspace -j2 \
  -E 'package(yori-app) & (test(model::workspace::) | test(model::commands::) | test(model::pane::) | test(bridge::run::terminals::) | test(bridge::run::unconnected::))'
scripts/capped.sh cargo clippy --locked --offline --workspace --all-targets -j2 -- -D warnings
```

- Check passed without diagnostics in 3m12s: `fork-check.log` in the snapshot.
- All 560 selected tests passed in 91.136s; 716 were filtered out:
  `fork-tests.log`. Initial test compilation took 544m39s under host memory
  pressure, not a feature-performance measurement.
- Workspace/all-targets Clippy passed with warnings denied in 52.37s:
  `fork-clippy.log`.
- Restored-source `cargo fmt --all -- --check` and `git diff --check` passed.

The tests include captured menu source identity after focus/listing/machine
changes, useful definite refusal, transport uncertainty without retry, exact
confirmed destination attachment before listing, repeated rebuilds and older
listings, eventual listing preserving pane/tab/focus, and closure before either
confirmation or listing without reopening or retargeting.

The confirmed-before-listing regression failed at the second rebuild before its
fix. Earlier isolated model checks passed 553 tests but are superseded by the
packaged app tests above. Unit/model tests do not prove real UI interaction.

## Review and remaining evidence

The whole app diff was reviewed and every touched file counted in
`target/fork-touched-line-counts.txt`. All touched source files are at most 400
lines. Existing client.md debt decreases from 5060 to 5058 lines. Existing
over-complex split_check and typing_command stay unchanged; pane_command's
complexity decreases. No new audited function exceeds the configured limits.

S-102 passed in 2.575s against an immutable checkpoint daemon binary, using
`scripts/capped.sh just scenario run S-102 --json` with the same isolated
environment and one build job. Report:
`target/scenarios/S-102/20261220T024319.418170Z/story.md` in the verification copy.
This covers useful shell-fork refusal and the source remaining usable, not
successful native-agent forking. Shared daemon changes continued afterwards;
this is checkpoint evidence, not final combined-binary acceptance.

Final independent source review accepted exact captured source, typed outcomes,
confirmed-listing retention and the scoped daemon helper refactors. It requested
two app corrections: an Echo row disappearing must not retarget keyboard
selection to Fork, and closing a provisional window must not swallow a definite
refusal's reason. The corrections and their subsequent independent reviews
are recorded below, followed by final packaged runtime results.

The first new UI regression compile stopped on `Disk quota exceeded`, before
running tests (`fork-ui-before.log`). Only this track's disposable app target's
incremental cache was removed, with no active compiler in it; no shared caches,
source trees, credentials or other workers' artifacts were changed. The retry
uses one build worker and the same locked offline package inputs.

After that cache cleanup all three new tests failed against the pre-fix app:
Echo completion selected SplitRight in place of disappeared Stop echo, selected
Fork in place of Split down, and discarded the refusal footer when closing the
provisional window. `fork-ui-before-all.log` records the complete baseline:
the earlier retry stopped after the first failing test, so it was rerun once
with `--no-fail-fast` to observe all three failures, not to obtain a pass.
The two corrections were independently design-approved before implementation.

Follow-up review identified the equivalent stale mouse-hit index. Drawn hits
now carry the same action identity and revalidate it against current rows;
port hits remain positional. Final independent read-only review approved all
three corrections and captured source identity. It did not execute tests.
The mouse-hit test was first introduced with the typed API, so no pre-fix
execution is claimed for it.

The intermediate packaged app rerun passed all 563 selected tests in 152.289s
(716 skipped), including the three previously failing regressions. This is
`fork-ui-after.log` in the first snapshot. It predates the final mouse-hit
correction and final archive refresh, so it is not final-source acceptance.

## Final package verification

The final archive snapshot is `final-dmIU`, with separate fork Cargo home and
on-disk build target. Only owned app source and the owned S-102 scenario were
resynchronized; staged manifests, locks and archives were preserved. Source
checksum comparison is empty. The old snapshot remains checkpoint evidence.
Final archive SHA-256 values:

- yori-client: `9569a5f52b319f8069fc5de436d65f288eca74355f9712bec6cf62a9349f3c6d`.
- yori-proto: `10b27b88e6ff62f63ac87855e68954f27a4910193aab33b89ba409dbcc732449`.

Final checks use jobs one, four nextest threads, offline locked Cargo, the cap
wrapper, separate short scratch Yori homes and the copy's own target. No
HOME/CODEX_HOME change, path overlay or production dependency change occurs.

`cargo check --locked --offline --workspace --all-targets -j1` passed in 5m12s
against the final archives (`fork-final-check.log`). Final selected tests,
Clippy and the S-102/X11/Wayland runtime checks passed with the tested frozen
scratch backend. Its SHA-256 is
`ea1cb308944bebe5d5bb65131ec308a373532260b378f1927d24000dcdd192b3`.

The final sequence uses the same isolated environment with `$SNAPSHOT` pointing
to the approved `final-dmIU` directory, `YORI_BIN=$SNAPSHOT/fork-backend` and
the already-cached relay binary. Each line runs only after the preceding line
succeeds:

```sh
scripts/capped.sh cargo nextest run --locked --offline --workspace -j1 --no-fail-fast \
  -E 'package(yori-app) & (test(model::workspace::) | test(model::commands::) | test(model::pane::) | test(bridge::run::terminals::) | test(bridge::run::unconnected::) | test(ui::panemenu::))'
scripts/capped.sh cargo clippy --locked --offline --workspace --all-targets -j1 -- -D warnings
scripts/capped.sh just scenario run S-102 --json
scripts/capped.sh just app-smoke x11 1 opens tabs
scripts/capped.sh just app-smoke wayland 1 opens tabs
```

A CPU-rendered scene regression also verifies that the actual drawn Split down
hit keeps its action after Echo finishes, rather than only testing selection
helpers. It was added to the restored source and copied before final test
execution; final test enumeration includes it. The copy's source checksum
comparison is empty when directory timestamps are excluded.

Final results in the snapshot root:

- `fork-final-tests.log`: 567 passed, 714 skipped, 155.252s; includes the
  actual drawn-hit regression and all three previously failing UI cases.
- `fork-final-clippy.log`: workspace/all-targets, warnings denied, 55.08s.
- `fork-final-check-after-tests.log`: workspace/all-target recheck after the
  rendered-hit test addition passed in 8.66s. Restored-source formatting and
  both restored worktrees' `git diff --check` passed; file counts refreshed.
- `fork-final-s102.log`: passed in 2.658s; report in the verification copy at
  `target/scenarios/S-102/20261220T030846.779807Z/story.md`. Steps 18–23 use the
  actual Fork conversation menu action, see useful shell refusal without a
  provisional pane, then type into the unchanged source. This is not a
  successful native-agent fork UI test.
- `fork-final-smoke-x11.log`: opens/tabs, 2 passed, 3.08s, one Xvfb run.
- `fork-final-smoke-wayland.log`: opens/tabs, 2 passed, 3.15s, one headless run.

The final independent read-only review approved the current keyboard/mouse
action binding and refusal-window correction as well as captured source
identity. Its output is `/tmp/yori-fork-ui-pointer-review.txt`; no production
code changed afterwards. Only the actual rendered-hit test was added later.
This review is separate from the earlier confirmed-pane lifecycle approval.
The runtime harnesses cleaned up their scratch services. A final process check
found no app, daemon, holder or agent process matching this frozen backend or
the final S-102/S-182 run paths; no existing service was signalled.

No native installed agent/provider was launched. The backend currently refuses
macOS checked launches because loaded-executable identity is unavailable; Mac
fork support is incomplete, not established by these Linux checks.
