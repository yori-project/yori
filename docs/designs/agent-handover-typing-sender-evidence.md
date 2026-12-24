# Disposable IME send-error contract correction

DEV TEST ONLY. The [candidate review](typing-candidate-review.md) approves the
narrow IME-only wrapper design. Earlier candidate archives are preserved and
ineligible for runtime; their build outcomes remain in
[the candidate evidence](agent-handover-typing-candidate-evidence.md).
Exact revised-code/package review and full build success still precede native
execution. Production, E1, frozen app/smoke/backend and other tracks are untouched.

## Correction and production wiring

Paths below are relative to `target/native-toolkit/typing/`. New source copies
are `sources/candidate-private-trace/winit-0.30.13` and
`sources/candidate-private/winit-0.30.13`. Neither replaces an earlier copy.

`x11/ime/sender.rs` owns a small IME-only wrapper and the actual request/lifecycle
sender aliases. It delegates send once to the unchanged generic WakeSender,
then maps a failed value directly into the real `std::sync::mpsc::SendError`.
No intermediate error is formatted, logged or swallowed. Manual Clone delegates
to the same channel/ping and introduces no payload Clone or Debug bound.

The event-loop constructor now creates its lifecycle sender with the actual
`ImeEventSender` wrapper. The traced request constructor uses the actual
`ImeRequestSender` alias and returns the same standard SendError through its
recorder wrapper. The plain request alias/constructor uses that identical wrapper
directly. Native callback `expect` calls and setters remain unchanged, while
their failed-send diagnostics again omit the payload as before this experiment.
Ordinary user/redraw senders retain the original EventLoopClosed API.

Queue service, native admission, callback mapping, polling/pending and wake rules
are not changed by this correction. Trace/plain copies share the same sender
module. Changed import/module regions are ordered without formatting unrelated
vendor code. Native code still carries the reviewed lifetime bounds.

## Regression evidence

The request recorder's failure test was first strengthened to require an actual
`mpsc::SendError<ImeRequest>` before changing the sender implementation.
`evidence/candidate-private-build/type-contract-baseline.log` preserves the
expected compile failure E0308: the old wrapper returned EventLoopClosed instead.
Exit 101 is in `type-contract-baseline-exit`. This is a type-contract regression
failure, not a native first-commit run or a fabricated IME callback panic.

After the correction, **20 focused tests pass** in 0.01s (31.87s including the
new test-only public library build), in `focused.log`. These retain the eleven
scheduler/wake cases and six recorder cases, with three actual sender cases:

- Actual lifecycle alias: successful clone/send delivers FIFO, a real calloop
  ping wakes with no X event, disconnected send returns its original text/ID
  payload as standard SendError, and no new ping appears after failure.
- Actual request alias: non-Debug request values retain FIFO, clone and successful
  wake; failure returns the original request without a further wake.
- A payload with neither Clone nor Debug still permits sender clone and standard
  error formatting, returns its intact value, and produces zero wakes on failure.

The tests compare actual Debug, alternate Debug and Display against standard
SendError formatting, not a fake redacted error. They also assert that the old
generic sender's failed lifecycle error exposes the invented preedit sentinel in
Debug/alternate Debug. The test tool now imports **the real public winit
EventLoopClosed type** from its authentic pinned registry archive; its former
minimal error-type adapter is removed. That independently verified archive
SHA-256 is
`a6755fa58a9f8350bd1e472d4c3fcc25f824ec358933bba33306d0b63df5978d`.

Request/event payload types in the test harness remain minimal typed adapters;
sender aliases, wrapper, trace implementation, queue/admission helpers and the
standard error itself are real included source. Full native consumer compilation
is still needed to verify all production construction sites. No test invokes an
extern-C callback to catch a panic, opens an X window or contacts a provider.

## Verification inputs and commands

The source selection variable points at the new source or actual Cargo-selected
extraction. The tool has its own private Cargo home, target and pinned lock;
adding the authentic public library for its error type changes no app manifest.
All commands use fresh short scratch Yori homes, offline Cargo, one build job,
four test threads and the capped recipe; invoking HOME/CODEX_HOME are unchanged.

```text
scripts/capped.sh cargo test --locked --offline --manifest-path <tooling>/Cargo.toml --test scheduler -j 1 -- --test-threads=4
scripts/capped.sh cargo clippy --locked --offline --manifest-path <tooling>/Cargo.toml --all-targets -j 1 -- -D warnings
```

The first tool invocation resolves only its new test dependency offline;
subsequent invocations use the lock. The native check/build uses actual local
archives in fresh private registries and consumer copies, never a path patch.
No previous extracted package or archive is edited. Native execution is held
until independent exact-delta/package review and final consumer build checks.

## Frozen package checkpoints

Traced checkpoint, under `evidence/candidate-private-build/`:

- Error-contract delta SHA-256:
  `87e67220c1cc6428c6a1907e21b9b9b8d029c206bef28421ee2503cdd559d860`.
- Complete toolkit source inventory SHA-256:
  `2493953f49c231e4b547cc735f0f4d6bdf3afe00b118f5f9a166fb801335ddba`.
- Actual `inputs/winit-candidate-private-trace-0.30.13.crate` SHA-256:
  `7ccd30d0908eeac3cd08ebe874e54a7a8dbd7818f148ebc9860d87bfb58c47be`.
- Consumer lock SHA-256:
  `782190826753e6a2c1f5770403c27a643b7369de234b77eac3ce98b2fef15e53`.
- Complete tool/test source inventory SHA-256:
  `2c12f494011100b92be6f1989612ae897b1ae0f8080145d464b1e733e0877397`.

Plain checkpoint, under `evidence/candidate-private-plain-build/`:

- Traced-to-plain removal-only diff SHA-256:
  `44415cd567eac5b52bb014471083dbb8afffb1e21411c14d41c6708b043ad943`.
- Complete toolkit source inventory SHA-256:
  `cace136f5712f2f2d3670e59dc22f0989e2b2441747408c2a3cd62f21b4949e3`.
- Actual `inputs/winit-candidate-private-0.30.13.crate` SHA-256:
  `34a5b8622f2c1a31d3afb3b58896ce1419e298f1eea03227615e946f19567723`.
- Consumer lock SHA-256:
  `95a3bcfcc79bbaab58ed0a82b2b45ce59e3cbbd1338c6a70da2cc7e9392f35b5`.

Both actual Cargo-selected extractions pass every frozen inventory entry and
complete-tree comparisons are empty (`selected-source-verified.log`,
`source-drift.log`). Both frozen consumer app-source inventories pass. The
selected traced package passes **20 tests**; the selected plain package passes
**14 tests** (only the six recorder cases are omitted). Both focused tool/test
Clippy modes pass with warnings denied. All previous scheduler assertions remain.

The traced consumer first runs an early full-workspace library check:
`scripts/capped.sh cargo check --locked --offline --workspace --lib -j 1`.
Its outcome is retained in `adapter-check.log` and `adapter-check-exit`.
Only on success does it run the full workspace smoke no-run build in the same
private target. The plain consumer's smoke no-run build runs independently with
its own registry, target, native caches and scratch Yori homes. Each has one
Cargo job and a real retained build exit record. These are build operations,
not native smoke invocations; completion is not assumed before logs report it.

## Independent closure and pre-runtime boundary

The independent [candidate review](typing-candidate-review.md) closes P1 for
the corrected source and tests. The coordinator concurs and authorizes one
corrected diagnostic X11 invocation only after successful full build/link and
frozen-input verification. The plain removal and package identities are also
accepted; its one X11 and one Wayland invocation remain conditional on accepted
diagnostic evidence and successful plain build/link. No earlier candidate is
made eligible by this approval.

The traced full-workspace library check **passes in 4m 13s**, exit zero. This
checks actual native adapter construction, but is not yet linked runtime proof.
Both full smoke no-run builds subsequently pass. The corrected diagnostic X11
passes once; full build, native, trace and cleanup evidence is recorded in
[the native checkpoint](agent-handover-typing-native-evidence.md).

Reverification confirms every frozen production app-source entry, the production
manifest/lock, unchanged smoke/recipe and both frozen consumer source inventories
match. Both actual selected toolkit extractions match their source inventories
and whole-tree comparisons remain empty. Archive/cache, lock and frozen backend
hashes are retained in each build's `input-identity-reverified.sha256`; production
checks are `production-source-verified.log` and `production-boundary-verified.log`.

`settled-line-counts.txt` covers all corrected toolkit files, owned design/evidence
docs and tooling. New source/docs stay below 400 lines; the generated tooling
lock is exempt. Existing vendored event_processor.rs and mod.rs remain over the
limit but shrink. Focused new-module/tooling complexity checks pass with no
warnings (`settled-complexity.log`). No production behavior or dependency changes
are made by these disposable checks.
