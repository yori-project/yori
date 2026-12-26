# XIM experiment preparation and evidence

Date: 2026-12-20. Scope: [M10e B5](../gates/M10e.md), DEV TEST ONLY.
The [bounded design](agent-handover-xim-channel-experiment.md) and
[independent approval](agent-handover-native-experiment-review.md) control this
record. No production adoption, native runtime or app activation is implied.

## Inputs and isolation

The authentic winit 0.30.13 archive is retained under
`target/native-toolkit/upstream/`; its SHA-256 is
`a6755fa58a9f8350bd1e472d4c3fcc25f824ec358933bba33306d0b63df5978d`.
`provenance/inputs.sha256` records unchanged production manifest/lock hashes.
Pristine extraction and existing cache remain untouched. A copied private
registry seed contains authentic available archives/index data. Experimental
registries replace only the selected archive checksum as described below;
the original cache/index and pristine seed remain unchanged.

Commands use pinned Rust 1.99.1, offline Cargo, one build job, four nextest
threads and distinct short scratch Yori homes. HOME/CODEX_HOME are unchanged.
No target is shared with another worktree. The scratch location is recorded in
`target/native-toolkit/provenance/preflight-scratch.txt`.

## Availability results, not regression results

All paths below are relative to `target/native-toolkit/`.

| Command / scope | Result | Retained evidence |
|---|---|---|
| Pristine extracted package, locked offline metadata | Blocked: inherits app workspace without membership | `logs/pristine-metadata.stderr` |
| Independent disposable workspace containing pristine package, offline metadata | Blocked: uncached optional sctk-adwaita | `logs/pristine-workspace-metadata.stderr` |
| Exact published-version X11 consumer, unfiltered offline metadata | Blocked: unavailable r-efi 7.2.0 for another target | `logs/consumer-metadata.stderr` |
| Same consumer, locked offline Linux-filtered metadata | Passed | `logs/consumer-linux-metadata.json` |
| Same consumer, locked offline check, one job | Passed, 21.23s | `logs/consumer-linux-check.log` |
| Same consumer, package rustc `--lib -- --test` | Failed: dependency metadata supplied where test link requires rlibs | `logs/pristine-test-compile.log` |
| Same consumer, package rustc `--lib --crate-type bin -- --test` | Compiled, 2.00s; not executed | `logs/pristine-test-bin-compile.log` |

The successful commands use the consumer's authentic package resolution;
neither removes package dependencies nor edits its manifest. They do not prove
the standalone upstream package's dev/example/all-platform resolution works.
No missing package was installed/downloaded and no blocked command is reported
as a passing build.

Successful compile recipe, from the owned worktree with the recorded scratch
environment and private Cargo home:

```text
cargo +1.99.1 metadata --offline --locked --filter-platform x86_64-unknown-linux-gnu --manifest-path target/native-toolkit/preflight-consumer/Cargo.toml --format-version 1
cargo +1.99.1 check --offline --locked -j 1 --manifest-path target/native-toolkit/preflight-consumer/Cargo.toml
cargo +1.99.1 rustc --offline --locked -j 1 --manifest-path target/native-toolkit/preflight-consumer/Cargo.toml -p winit --lib --crate-type bin -- --test
```

The package selector addresses the actual dependency in a disposable consumer,
not a changed feature resolution for the Yori workspace. Only regular selected
X11 dependencies are resolved here; unused upstream dev/example dependencies
are not claimed verified. No original manifest adaptation was required.

## Approved baseline: red reproduced once

`sources/x11-baseline/` adds two tests invoking actual Start/Draw/Done callbacks
with valid fixture-owned client data and the real channel. The positive control
preserves fresh preedit order. The regression queues A text, retires A, queues
B text at the same raw ID, then drains FIFO. No channel reordering, native XIC
registration, display connection or OS ID reuse is simulated as proven fact.

The original drain is mechanically extracted into `ime/events.rs` and called by
the actual EventProcessor. No filtering or origin correction exists in baseline.
`provenance/baseline-instrumentation.diff` contains the complete five-file delta;
its SHA-256 is
`491c637ad5bc0d5a69fbb6c6bde261a7787545bb330dbe0a9f7720d04c2707a9`.
The test file is 114 lines; the extracted helper is 31. Existing vendored files
remain over-limit upstream debt; the event-processing function shrinks.

The independent reviewer and parent approved this exact baseline before
execution. The actual disposable archive SHA-256 is
`b58f1d8f8391e67dcc9280102aa8341d58c25cc73e51d57f23dd5e5f787642a6`.
`packages/baseline/archive.sha256` and `logs/baseline-package.log` retain it.
Fresh extraction was byte-compared with reviewed source before compilation;
the compiler's package source was compared with that extraction afterward.
`logs/baseline-compiled-source-identity.log` is empty because the comparison
passed. `provenance/baseline-compiled-manifest.txt` records the compiler input.

The typed `tooling/` packager constructs a new isolated local registry. It
copies authentic cached metadata/archives; only winit 0.30.13's checksum is
replaced by the actual experimental archive hash, with the same substitution
in the disposable consumer lock. The before/after metadata records are retained
in `packages/baseline/winit-record.{before,after}.json`. No dependency declaration,
feature, original index/cache, package manifest or production lock is changed.
This local registry is explicitly experimental, not a published replacement.

Locked offline Linux metadata passed; package test-binary compilation passed
in 34.44s. Exact commands and logs are `logs/baseline-compile.commands`,
`logs/baseline-metadata.json` and `logs/baseline-compile.log`.
Discovery (`logs/baseline-discovery.command`, `.log`) found exactly the two
reviewed `xim_channel_` tests. Execution occurred once:

```text
<consumer>/target/debug/deps/winit-<artifact> xim_channel_ --nocapture --test-threads=1
```

The exact artifact path is retained in `logs/baseline-test.command`; output is
`logs/baseline-test.log`; `logs/baseline-test.exit` is **101**. Result: **one
passing live-control test and one expected failing stale-text regression**.
The failure explicitly prints `old-a` emitted into raw recipient 61 before
`fresh-b`, at the reviewed old-text assertion. This is actual callback/channel
behavior under the controlled trace, not merely a compilation failure, native
XID reuse, native XIC registration or a demonstrated desktop leak.

No unchanged baseline retry was run. Candidate source and fixture delta are
separate and require exact independent review before candidate tests. Raw-event
attribution, cold IME, public window identity, other platforms and shipping
remain outside this evidence.

## Approved candidate checkpoint

The complete candidate is staged only in `sources/x11-experiment/`. Its exact
revision was independently approved before execution; the results follow below.
`provenance/candidate-vs-baseline.diff` separates correction and
fixture adaptation from the reviewed instrumentation; SHA-256:
`d679308f8f9cdcb1957a09dc2cef268f804916143549a1ae25833643ebf5efab`.
The full pristine-to-candidate diff is `provenance/candidate-vs-upstream.diff`,
SHA-256 `d85bad29ffdaf5b8f9e66d6fdcf100471c1ee8471e92a83a471cc30e3b3e52b1`.

Production wiring, not a fixture-only predicate:

- ImeInner now owns `Contexts`, which owns the original single HashMap and
  the exact current-origin comparison. Replacement/reconstruction uses this
  same registry, without a second map or retired history.
- EventProcessor calls Ime's destroyed-state/current-context check for each
  record through the production drain. The RefCell borrow ends before state
  mutation/output; the next record repeats the check after any output callback.
- Context-owned callback data allocates origin before native registration;
  Start/Draw/Caret/Done and creation Enabled/Disabled all use its typed sender.
  Raw-only records are no longer a channel variant.
- Constructor native ownership/error behavior is restored to upstream: convert
  Box into a raw pointer before native calls and recover it only after both
  success checks. Origin initialization is the only constructor change. No new
  native destruction or automatic error-path callback-data release remains.
  The inherited early-return allocation leak, possible native retention and
  ownership/quiescence obligations are not solved by this queue experiment.

Fixture delta preserves the baseline's exact old-text and fresh-output oracle;
it adds the actual registry lookup and uses the production callback-data
constructor. Added tests cover stale producer kinds with both composing states,
missing/empty registry entries, Unicode caret and complete live event ordering,
replacement from an output callback, controlled late End, atomic registry
replacement, pending-token retention and reclamation across 256 replacements.

Tests construct real registry/context structs but no XIC or ImeInner display
connection. The unregistered-allocation fixture explicitly drops owned pending
callback data; it does not execute a native constructor or its error paths.
Its Weak-reference checks do not prove reclamation of leaked native-constructor
data or safe release of callback storage retained by an XIC.
Atomic-registry replacement is not a native input-method reconstruction test.
The late-End order uses valid fixture callback storage but is not claimed
native-reachable. Constructor/destruction/reconstruction remain source-wiring
evidence separately from executed callback/channel/registry coverage.

Final changed-file lengths are retained in `provenance/experiment-final-line-counts.log`.
New source/helper modules remain below 400 lines. The existing vendored event
processor remains over-limit upstream debt and is shorter than pristine; its
changed process_event also shrinks. Existing six-argument context construction
is not expanded. No app production source, public event API, raw-X attribution,
other native backend or typing experiment is changed.

Packaging tooling's offline all-target Clippy with denied warnings and formatter
check both passed (`logs/packaging-tool-clippy.log`, `logs/packaging-tool-fmt.log`).
These validate the small packaging tool, not candidate native code or tests.

## C1 revision and retained rejection

The [candidate independent review](agent-handover-xim-candidate-review.md)
blocked the earlier `19c4bc49…8d9d24` candidate: its new unconditional
XDestroyIC lacked resource-liveness authority. The parent concurred and directed
scope separation, not broader native lifecycle work. This is technical review,
not a new owner approval or acceptance of that behavior for shipping.

The rejected source is retained in `sources/x11-rejected-cleanup/`; its complete
diffs are `provenance/candidate-rejected-cleanup-vs-{baseline,upstream}.diff`.
The revision changes only the constructor's ownership/error path and removes
checked_ic, plus renames the allocation/queue fixture to avoid claiming native
failed-initialization coverage. The exact two-file revision is
`provenance/candidate-cleanup-removal.diff`, SHA-256:
`4f079072f27eba91ea43a092cd2c72ebc4705cdbf742c6ac7c2aa49d11f87164`.

The queue/registry correction and behavioral assertions are unchanged. Revised
fixture formatting passes; whitespace inspection reports no diagnostic. The
revised complete candidate received independent approval before execution.
No baseline retry or candidate test was run during the revision itself.
Native constructor cleanup and callback-data retention remain explicit shipping
obligations; successful-context fixture reclamation cannot discharge them.

## Approved archive: green executed once

The independent reviewer approved exact revision `d679308f…ebf5efab` in the
[candidate review](agent-handover-xim-candidate-review.md#revised-exact-checkpoint-headless-execution-approved);
the parent concurred. The actual candidate archive is
`packages/experiment/winit-0.30.13.crate`, SHA-256:
`fcfb4340967dafb1524cb93135a9a6c611d30bb1ae6c330ddcb200b5cb797e12`.
Its isolated registry retains both checksum metadata records beside the archive.
No candidate source changed after that approval.

Fresh archive extraction matched the reviewed tree, and the compiler's private
package extraction matched that fresh extraction. The two empty identity logs
are `logs/experiment-archive-source-identity.log` and
`logs/experiment-compiled-source-identity.log`; the combined recorded exit is 0.
`provenance/experiment-compiled-manifest.txt` identifies the compiler input.
Scratch homes are recorded in `provenance/experiment-scratch.txt`. Commands ran
from `consumers/experiment/`, with its private Cargo home, offline resolution,
one build job and no shared target or compiler cache wrapper.

| Check | Result | Evidence under `logs/` |
|---|---|---|
| Locked Linux-filtered offline metadata | Exit 0 | `experiment-metadata.{json,stderr,exit}` |
| Actual archived library compiled as test binary | Exit 0, 31.60s | `experiment-compile.{commands,log,exit}` |
| Test discovery | Exactly ten focused tests | `experiment-discovery.{command,log,exit}` |
| Focused execution, once | **10 passed, 0 failed, 8 filtered**, 0.01s, exit 0 | `experiment-test.{command,log,exit}` |
| Offline consumer check, one job | Exit 0, 15.71s | `experiment-check.{log,exit}` |
| New helper/test-file formatter check | Exit 0 | `experiment-focused-fmt.{command,log,exit}` |

The compile recipe is `cargo +1.99.1 rustc --offline --locked -j 1 -p winit
--lib --crate-type bin -- --test`; the discovered artifact ran with
`xim_channel_ --nocapture --test-threads=1`. Commands retain exact artifact paths.
No display-backed test, native server, daemon or app was started. There are no
remaining E1 processes to stop; scratch evidence is preserved.

## Quality results and limits

**The warning-denied Clippy gate is not clean.** The initial Cargo Clippy
invocation exited 0 but did not analyze the dependency: the verbose dispatch
log reports it fresh. It is not used as lint evidence. The subsequent explicit
pinned `clippy-driver` compiler invocation analyzed the actual archived library
and tests; commands, verbose output and exits are retained in
`logs/{baseline,experiment}-clippy-driver.{command,log,exit}`. Both exit 0 but
report four warnings because Cargo's dependency warning cap remains effective
despite requested `-D warnings` and `--cap-lints forbid`.

Both analyses report the same three `manual_filter` diagnostics in unchanged
`common/xkb/compose.rs` and one `iter_kv_map` on the unchanged window-map loop
in `event_processor.rs`. `logs/{baseline,experiment}-clippy-diagnostics.normalized`
retain warning blocks with only private package paths and the shifted loop line
normalized. `logs/clippy-diagnostics-comparison.log` is empty, comparison exit 0.
No candidate-specific diagnostic was observed; no suppression or unrelated fix
was applied. Baseline Clippy was analysis only, not a repeated baseline test.

Formatter checks on the existing vendored files fail for both baseline and
candidate under the Yori formatter configuration (exit 1):
`logs/x11-{baseline,experiment}-existing-files-fmt.log`. These report respectively
1,098 and 1,056 lines of formatting differences, not equal diagnostic sets.
The new helper/test files pass separately. The candidate log also flags our new
lookup closure at `event_processor.rs:103`; not every difference is inherited.
Whole-package formatting is not claimed clean. The separate correction below
does not rewrite unrelated vendor formatting.

Independent final review accepted the source identity and bounded red/green
evidence, without waiving the changed-region formatting issue. The controlled callback/channel fix is established
at its tested boundary only. Raw-X pre-attribution, native callback retention,
constructor failure cleanup, full window identity, cold typing and other native
platforms remain unverified here. B4 native UI hold and B5 DEV TEST ONLY scope
remain unchanged; this result is not shipping or activation approval.

## Separate approved format-only revision

The tested source and archive remain unchanged. A separate copy under
`format-revision/sources/x11-experiment/` applies only the formatter's lookup
closure replacement via apply_patch. No behavior, fixture or other code changes.
The complete tiny delta is `format-revision/provenance/format-only.diff`, SHA-256
`c2c263337b14c6a98ea399f04f3b0c48d665f09a3d0e41596554ca64b5d70e46`.
The complete baseline-to-revised-source diff is retained beside it, SHA-256
`d44c4067339b6fbd159aef6fb8fba2e32addb314b8025de2f79e9ab5bccd716d`.

The pinned formatter check confirms this changed closure no longer differs;
the whole existing file still fails on unrelated regions, retained in
`format-revision/logs/event-processor-fmt.{log,exit}`. The file shrinks from
1,871 to 1,866 lines. Prior archive/diff identities are rechecked and preserved.
The independent reviewer and parent approved this exact revision before its
separate archive verification. Original accepted results are retained, not
overwritten or repeated into passing.

The separate archive is `format-revision/packages/experiment/winit-0.30.13.crate`,
SHA-256 `dbc57c1ebd62a7e82046a51aede26e72e20c79d47f56c1950f7c2f688305d444`.
The unchanged typed packager used copied authentic inputs, a new private registry
and the same documented checksum-only substitution. Its fresh extraction matched
reviewed source; the compiler's selected package source matched that extraction.
Both identity comparisons exit 0 with empty logs. The complete final source diff
still hashes to approved `d44c4067…bccd716d`; original source/archive and production
manifest/lock identities remain unchanged in `format-revision/provenance/final-identity.sha256`.

All following logs are under `format-revision/logs/`:

| Verification | Result | Retained log / command |
|---|---|---|
| Archive packaging and locked Linux metadata | Both exit 0 | `package.log`, `package.command`, `metadata.json`, `compile.commands` |
| Fresh archive and compiled source identity | Both exit 0 | `archive-source-identity.log`, `compiled-source-identity.log` |
| Actual archived library/test compilation | Exit 0, 32.31s | `compile.log`, `compile.commands` |
| Discovery and one focused execution | **10 passed, 0 failed, 8 filtered**, exit 0, 0.01s | `discovery.{command,log}`, `test.{command,log}` |
| Offline consumer check, one job | Exit 0, 15.73s | `check.{command,log}` |

Each command/comparison also retains its `.exit` file. Scratch homes remain
recorded in `format-revision/provenance/scratch.txt`; the consumer owns its Cargo
home and target. No further E1 process remains running. No native runtime ran.
Clippy was not repeated for this semantic-identical formatting change: the prior
four-warning analysis remains the evidence, not a new or warning-clean gate.
The changed closure is formatter-compliant; unrelated vendor formatting remains.
This separate verification is ready for final evidence review; all native/UI
holds and constructor failure-path obligations remain unchanged.
