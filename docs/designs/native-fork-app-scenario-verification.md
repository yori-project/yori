# Native fork app scenario verification

Status: **S-182 passed; corrected retention verified after cleanup**, 2026-12-20.
Scope: [approved S-182 design](native-fork-app-scenario.md) and its
[independent review](native-fork-app-scenario-independent-review.md).

## Inputs and isolation

Verification uses the disposable `fork-harness-7sQE` snapshot, twelve actual
local crate archives and its private `fork-cargo-home`. The consumer's staged
manifest, lock, archives and index remain unchanged. Only owned scenario,
app-person and read-only privacy-automation source is resynchronized. This is
not a build against the unchanged published lock: released 0.1.27 packages do
not expose all required fork/harness APIs. No publishing or path overlay occurs.

The frozen post-login-capture backend is `fork-backend` in that snapshot:
SHA-256 `ab2956563982a466a2b8fcd7e533b024ccb548cfbc6f4eaedf7df8b74b158358`.
It is copied before runtime; no running service or mutable build output is used.

Every development command uses short scratch YORI_HOME/YORI_APP_HOME/
YORI_CONFIG_HOME, NEXTEST_TEST_THREADS=4 and CARGO_BUILD_JOBS=1. Cargo uses
the snapshot's private CARGO_HOME, CARGO_NET_OFFLINE=true and its own default
target, with CARGO_TARGET_DIR unset. HOME and CODEX_HOME are unchanged.
Compiler artifacts, including standalone fixture binaries, stay under target;
short temporary paths hold only runtime homes/proofs. No provider, profile,
credential-bearing agent or live Yori service has been launched by this phase.

## Prerequisite commands and results

From the disposable consumer, using the environment above:

```sh
scripts/capped.sh cargo check --locked --offline --workspace --all-targets -j1
scripts/capped.sh cargo nextest run --locked --offline --workspace -j1 \
  -E 'test(native_fork) | test(sidebar_privacy) | (package(yori-app-scenarios) & test(/^catalog::/))'
scripts/capped.sh clippy-driver --edition=2024 --deny=warnings \
  --crate-name=app_native_fork_fixture --test \
  crates/app-scenarios/scenarios/native_fork/fixture/main.rs \
  -o target/native-fork-prerequisites/parser-tests
scripts/capped.sh target/native-fork-prerequisites/parser-tests --test-threads=4
scripts/capped.sh cargo clippy --locked --offline --workspace --all-targets -j1 -- -D warnings
scripts/capped.sh cargo nextest run --locked --offline --workspace -j1 \
  -E 'package(yori-app) & test(model::state::)'
scripts/capped.sh cargo nextest run --locked --offline --workspace --lib -j1 \
  --no-fail-fast -E 'package(yori-app)'
```

- Initial all-target check passed in 5m08s (`fork-happy-check.log`). This
  precedes the final set/preflight/helper corrections; final-source checks
  remain required.
- Standalone fixture parser: **3 passed**, warnings denied
  (`fork-happy-standalone-parser.log`). Covers exact source/fork argv, wrong or
  absent IDs, picker/extra arguments, bash/-bash, exact scratch rcfile form,
  and every token mutation of the supported login-capture payload.
- Packaged native-fork/catalog/privacy selection: **11 passed**, 1323 skipped,
  in 0.324s (`fork-happy-parser-tests.log`). Includes four identity-set/privacy
  regressions, three fixture parser tests, three catalog checks and the app's
  private/shared/cached serialization regression. This uses the corrected
  source, not the earlier all-target-check checkpoint. First test compilation
  took 5m44s in the fresh target.
- Final-source workspace/all-target check passed in **10.11s**
  (`fork-happy-final-check.log`); warnings-denied workspace/all-target Clippy
  passed in **55.89s** (`fork-happy-clippy.log`).
- Full `model::state` selection: **5 passed**, 1277 skipped in 1.267s
  (`fork-happy-state-tests.log`), including the existing schema-key assertions,
  not only the new privacy-field test. No source change was needed.
- Full app-library selection after first S-182: **1206 passed, zero skipped**
  in 209.420s (`fork-happy-app-lib-tests.log`). This was started before the
  retention issue was raised and completed without interruption. It covers
  the unchanged production app, not corrected screenshot retention or the
  separate app integration/smoke binaries.
- Restored source formatting and `git diff --check` pass. The installed
  quality hook's lizard checker reports no warnings for all new scenario,
  fixture and app-person functions at complexity10/60lines/5parameters
  (`fork-happy-complexity.log`).
- All touched files counted in `target/fork-touched-line-counts.txt`.
  New files are below 400 lines. Existing documentation debt is unchanged:
  scenarios.md remains 976 lines; client.md remains 5058 (5060 before fork).
- Consumer/restored crate content and symlink comparison is empty
  (`fork-happy-source-drift.log`). No package/manifests/lock were resynchronized.

## Review corrections and remaining evidence

The final set regression rejects adding an orphan and deleting an original
even when total count increases by exactly one. Missing, malformed, duplicate,
cached and incomplete listing fields fail readiness. Pane/tab counts remain
separate. The source and destination each require the public shared=false fact.
The explicit folder and loaded native source proof are checked before Fork;
both executable copies are regular, executable, non-symlink and byte-identical
to the compiled fixture before each case. Controlled harness PATH, not daemon
environment inspection, establishes the destination first-match safety boundary.

Helpers split proof writing, source setup, readiness facts and identity
collection without changing fixture behavior. No unsupported shell form was
added to accommodate arbitrary remote commands.

The packaged public harness source was checked for the default-start cwd
contract: protocol `Person::start` constructs Create with cwd explicitly set
to the machine's per-session folder, and that folder is created at
`<machine-home>/folders/<session-name>`. Program::Default changes the command,
not that cwd. The scenario's explicit expected folder matches this contract;
the fixture deliberately inherits it and native proof must agree before Fork.

## First runtime result and retention limitation

Independent settled-source review approved the isolated Linux attempt. With
the frozen backend above, `just scenario run S-182 --json` passed on the
first attempt in **4.514s**, one job (`fork-happy-s182-first.log`). The recipe
built its normal runner/app binaries in 1m23s and 1.61s. No failed attempt was
discarded. The later, separately approved retention-correction run is below.

The retained report is in the consumer's
`target/scenarios/S-182/20261220T062826.643880Z/`: `story.md` and `summary.txt`.
Its 31 steps show both Codex and Claude cases: native observation before the
actual Fork menu, exact original/child identities, private complete terminal-ID
sets, separate tabs, same folder, and both processes acknowledging input.
Executable/folder/argv proof assertions also completed. These are stand-ins,
not installed providers. The first pass remains valid assertion evidence.

The requested final screenshot was directed into the world's temporary root,
which successful cleanup removes. The public pass-report writer intentionally
keeps only story and summary; it has no scenario-level successful-artifact
registration. `RunOptions::before_cleanup` is available to programmatic callers,
but the existing CLI recipe creates default options with no hook. Moreover,
`keeps_a_shot` discards the shot reply body, unlike `takes_a_shot`, which checks
its `ok` result. No screenshot or final-state JSON is retained from this run;
creation of that screenshot cannot now be independently verified.

The owned S-182 scratch root was removed, the recipe exited successfully and
no process command line matched that root, its native fixture directory or
the frozen backend afterward (inspection commands excluded). Nothing outside
the harness's owned run was signalled. The already-started app-library suite
completed successfully as recorded above.

Independent review approved a retention-only correction using existing APIs.
The implemented delta changes only the final evidence call, registers its
focused helper, and saves a checked screenshot plus freshly queried public
state in a create-new evidence directory beside this run's compiled fixture.
The recorded path survives world cleanup. Write/serialization/capture errors
propagate; no cached state or fabricated output is substituted. All launch,
exact-ID, privacy, folder, executable and input assertions are unchanged.
Formatting and the existing complexity checker pass. Corrected-source packaged
workspace/all-target check passed in **3.17s**, and warnings-denied Clippy in
**3.50s** (`fork-happy-retention-check.log`, `fork-happy-retention-clippy.log`).
Source/symlink comparison is empty (`fork-happy-retention-source-drift.log`);
manifests, lock and archives are unchanged. All touched files were recounted;
the new evidence helper is 18 lines and has no complexity-limit warning.
The independent reviewer approved the completed delta and the coordinator
accepted one corrected-source run. The first report and its log are preserved
unchanged.

## Corrected retention run and final disposition

The same capped `just scenario run S-182 --json` recipe passed **once, 4.975s**,
one job, with the frozen backend and private packages above. Runner/app builds
took 3.67s/0.20s. Log: `fork-happy-s182-retained.log`; consumer-relative report:
`target/scenarios/S-182/20261220T063528.058302Z/`. Its 33 steps retain every
assertion from the first pass and add checked screenshot/state capture.
No failed runtime was discarded, and no further run was needed.

Both files survive successful world cleanup under the consumer's
`target/native-fork-fixtures/yori-sIXPN2/evidence/`:

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| `native-forks.png` | 56609 | `3d07cc99db924dca80b03a225875569ce0acf57c1ee778b182f4e26dd013df9d` |
| `final-state.json` | 48070 | `36d705d66ddd614a881c83eb15f63db62dcf580f2fbdc910ff6cbb560a3bce76` |

The PNG decodes as 960×640 RGBA and was visually inspected: both source/child
pairs appear in separate tabs and the sidebar, with the Claude source's neutral
acknowledgement visible. The JSON parses and records five private live sessions
on one machine: the initial home and both distinct source/child pairs, five
distinct terminal IDs, five tabs, correct catalog marks and matching folders
within each pair. Fork commands redact parent IDs. Neither fixture parent UUID
appears in the retained state or either story. The screenshot is a final view,
not proof that hidden tabs are responsive; the story's input assertions provide
that evidence.

The coordinator independently opened the retained PNG and parsed the JSON after
cleanup, confirming the visible pairs, private sessions, distinct identities and
matching per-case folders. Final evidence review is recorded separately by the
independent reviewer; this record does not substitute for that review.

Source checksums captured before runtime still pass afterward
(`fork-happy-retention-source.sha256`). Restored/staged crate content and symlink
comparison is empty before and after (`fork-happy-retention-pre-run-drift.log`,
`fork-happy-retention-post-run-drift.log`). Binary SHA-256 identities:

| Input | SHA-256 |
|---|---|
| `target/debug/yori-app` | `4652f8168e653352a5d005651005f69209b5a83c2dd2f9b337f6646948e5a774` |
| `target/debug/yori-app-scenario` | `590e3aacf92b8f6a8d9c935b09fa85be5de75186b8b8ce7dd6cf9076b6116a98` |
| This run's compiled `bash` stand-in | `c0d8e8f0575aff2e214e08927db9ae784c03c40246c3bbb14c9e046f8f029fc3` |

The backend hash remains the recorded frozen hash. The owned temporary world
root is gone; a separate post-run process inspection finds no matching world,
fixture or frozen-backend process (`fork-happy-s182-retained-cleanup.log`). An
initial combined inspection matched its own command text; the separate check
excludes that false positive. No process was signalled. The initial hash command
used the plural crate name for the runner filename; that nonexistent-path
inspection error was corrected to the recipe's singular binary above, without
rebuilding or rerunning anything. No checks remain running.

Final disposition: Linux actual-menu happy-path and durable evidence retention
are verified with safe native stand-ins; full app-library regression is 1206/1206.
The final source/document count record is `target/fork-touched-line-counts.txt`;
the evidence helper remains 18 lines. No production code changed for retention.
Source is held at this verified checkpoint; no further fork runs are planned.

Linux stand-ins cannot prove installed-provider history
semantics, Mac or Windows support. Existing Mac checked-launch support remains
incomplete. No full workspace soak or manual input matrix is claimed.
