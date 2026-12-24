# Disposable first-commit scheduler candidate

DEV TEST ONLY. The [experiment](agent-handover-typing-experiment.md) and its
[independent design review](agent-handover-typing-experiment-review.md) authorize
disposable implementation and focused tests. Exact-code/package review is still
required before native execution. Production, E1, baseline evidence and the
frozen app/smoke/backend are unchanged.

## Implementation boundary

All artifact paths are relative to `target/native-toolkit/typing/`. Candidate
toolkit source is `sources/candidate-trace/winit-0.30.13/`; it starts from the
settled trace-only source, not the separate lifetime experiment.

`x11/ime/service.rs` owns the actual two queue receivers and persisted phase.
`x11/ime/admission.rs` owns the actual native admission loop. The processor
executes dequeued entries; `x11/native_drain.rs` binds that loop to native polling,
processing, exit state and the existing ping. One 64-entry budget covers the
entire drain, including its final iteration when there is no native event.

Yield requires a buffered item and therefore implies pending. Exactly 64 consumed
entries with both queues empty reports Quiescent, without a continuation flag or
spurious wake. Phase remains Callbacks across callback exhaustion, so a request
enqueued by a callback cannot overtake an older callback. Exit is checked before
service, after each callback and before native dequeue. No event is fetched and
put back; GenericEvent cookie ownership stays in the original native processor.

The existing wake sender and peekable receiver move to `x11/channel.rs`.
Both IME channels use that wake sender. `x11/polling.rs` extracts the original
poller/ping registration, before IME construction but without dispatching it;
locale setup still precedes IME initialization. `has_pending` includes both
queues. Wayland and public APIs are unchanged.

Trace request, callback and key records retain their observation meanings.
Request and callback phase spans now describe budgeted service, which can yield
or alternate before a native cycle. Empty phases need not emit separate spans.
No text, keycodes, coordinates or native identities are added to the trace.

## Focused checks

The standalone typed package-verification tool has a scheduler test target.
It includes the candidate's actual channel, service, admission and trace source;
only native dispatch/callback side effects and the request type are adapters.
These tests are not a real X server or proof of actual Japanese composition.

`evidence/candidate-build/focused-setup-fixed.log`: **17 passed** in 0.01s,
with four test threads. Eleven scheduler/wake cases cover reset feedback before
native admission, exact 64, callback-only exhaustion, FIFO across yields,
callback-generated request phase boundaries, bounded feedback, callback exit,
already-exiting admission, one budget across pre/post native work, actual
calloop request-only and callback-only ping delivery with no X events, and a
failed send that preserves its value without waking. Six recorder cases cover
bounded structural records, payload exclusion and publication failures.

The first focused invocation had **16 passed, 1 failed**: the retained recorder
publication test could not create its child directory because the new test-only
output parent had not been created. `focused.log` retains that failure. Creating
the required parent fixed setup; no assertion or implementation was changed.
No native invocation was consumed by these unit checks.

`evidence/candidate-build/clippy.log`: tool and all test targets pass offline
clippy with warnings denied. Focused new implementation modules and the driver
fixture pass the configured 60-line/5-parameter/complexity-10 measurements.
Original oversized vendor files shrink rather than acquire new size debt.

Native missing/destroyed-context behavior has not been executed by these tests.
The existing Ime setters' destroyed-context guards remain unchanged; request
and lifecycle handlers retain their missing-object/composition branches.
No absence/lifetime guarantee is inferred from queue-adapter tests.

## Commands and build boundary

Run from the restored handover worktree with pinned Rust, short scratch Yori
homes from `evidence/candidate-build/homes`, private `cargo-homes/tooling`,
`NEXTEST_TEST_THREADS=4`, `CARGO_NET_OFFLINE=true`, `CARGO_BUILD_JOBS=1` and
`YORI_SCCACHE=0`. `YORI_SCHEDULER_SOURCE` selects the candidate's X11 folder;
`YORI_TYPING_TRACE_DIR` selects a fresh existing unit-output directory.

```text
scripts/capped.sh cargo test --locked --offline --manifest-path <tooling>/Cargo.toml --test scheduler -j 1 -- --test-threads=4
scripts/capped.sh cargo clippy --locked --offline --manifest-path <tooling>/Cargo.toml --all-targets -j 1 -- -D warnings
```

The first offline test resolved the tool's new test-only pinned calloop/tracing
dependencies; subsequent commands use that tool lock. No production manifest
or lock changes. Candidate package, consumer, registry and native cache are
separate copies. Native runtime remains held, including after compilation.

## Settled source submitted for review

Retained under `evidence/candidate-build/`:

- Full pristine-to-candidate `toolkit.diff` SHA-256:
  `23020c53264dc69cf8d86eed4a35bc7a0d4aa1c42b5c48e108bbe2c6ea2deb4a`.
- Trace-to-candidate `scheduler.diff` SHA-256:
  `b18e1086a2187585986dbae8f0330dff75c2cc80233e0afd92957b9387094439`.
- Complete `toolkit-source.sha256` inventory SHA-256:
  `aff52b064a3d2736c9e79c565a9c7fdcb3d46aff30b93276d646b83e1ab54128`.

Actual archive `inputs/winit-candidate-trace-0.30.13.crate` SHA-256:
`14d496991876cd62512890f9f5ab226a5082a09130cbd38f1337cbe0e7ffc973`.
It is a local modified package, not a published release or path override.
The new `consumers/candidate-trace/Cargo.lock` SHA-256 is
`69f12c16dc31ea87eb5261c6e88211bb2519f7d5b6af13acaeefe36158d67d98`.
Its private registry and native cache use the matching `candidate-trace` name.

Offline locked metadata passes. Full workspace smoke **compilation only** ran
as `scripts/capped.sh cargo test --locked --offline --workspace --test smoke
--no-run -j 1`; `build.log` and `build-exit-status` preserve its outcome. This
first candidate compile failed with two E0310 diagnostics: the extracted
lifecycle delivery helper needs the original callback's `Message: 'static`
bound. Exit status is 101. No native run was attempted from this archive.

The Cargo-selected extraction matches every source inventory entry and the
complete tree comparison is empty (`package-source-verified.log` and
`package-source-drift.log`). The frozen consumer source inventory passes;
`lock.diff` contains only the local toolkit checksum change. Backend, smoke and
recipe hashes match the recorded immutable inputs (`frozen-inputs.sha256`).
All 17 focused tests also pass against that selected extraction in
`extracted-focused.log`, with a distinct test-only trace output directory.

The complete scheduler diff was self-reviewed. `line-counts.txt` records every
modified source/tooling/doc file; new implementation modules are 23–177 lines,
and new test sources 39–202. Existing vendor `x11/mod.rs` is 967 lines and
`event_processor.rs` is 1849, both smaller than pristine. The generated tool
lock is exempt. Focused rustfmt and complexity outputs are retained as
`fmt.log` and `complexity.log`; neither reports a finding. No unrelated vendor
formatting pass was applied.

## Uninstrumented extraction prepared for separate review

The coordinator requested a removal-only preparation while exact candidate
review/build proceeds. `sources/candidate/winit-0.30.13` is a new copy of the
settled traced candidate. The settled traced source/archive/consumer are not
modified. No uninstrumented package or consumer has been built or run yet.

The prepared delta removes only diagnostics:

- Delete recorder implementation/tests and its module registration.
- Keep the same wake sender for requests, without the recorder wrapper. The
  channel constructor still creates the same FIFO channel and clones the same
  existing ping; the send result remains the wake sender's result.
- Remove trace-only phase reads/records, request records and callback wrappers.
  The service loop still checks exit, consumes one budgeted item and invokes
  the same request/lifecycle handler or returns the same progress result.
- Restore the original single `allowed && filter_event` expression and direct
  callback calls; never filter or deliver an event twice.
- Gate the read-only phase accessor to tests now that runtime diagnostics no
  longer read it. This is the only service-module delta; the state machine,
phase state, budget and pending detection are unchanged.

Channel, native adapter, poller setup and admission modules compare byte-for-byte
equal (`evidence/candidate-plain-preparation/scheduler-identity.txt`). The service
comparison contains only that test-only accessor attribute (`service.diff`).
Existing native Ime setters and lifecycle mapping are unchanged. There is no
second scheduler implementation, app adjustment or E1 integration.

The same eleven scheduler/wake cases pass against the plain source, with
`--no-default-features` on the standalone test tool to omit recorder-only cases.
The plain tool/test clippy run passes with warnings denied; logs are
`evidence/candidate-plain-preparation/focused.log` and `clippy.log`. No native
process is involved in these checks. The tool's default feature still runs the
separate recorder tests against traced source.

Review the complete removal-only diff and source inventory in
`evidence/candidate-plain-preparation/`. After approval, package this exact source
as a new actual archive and use new private `candidate` consumer, Cargo home,
native cache and target. Reverify frozen app/smoke/backend and the sole disposable
lock-checksum delta; compile offline/locked/capped with one job. No trace output
environment variable or recorder remains in that source. Only after explicit
runtime approval may the two remaining named plain X11/Wayland smokes run once
each, unchanged, with retained screenshots, status and owned cleanup evidence.

## Type-bound-only build correction

The failed source/archive/extraction and logs remain unchanged. A new source
snapshot `sources/candidate-trace-final/winit-0.30.13` adds only `Message:
'static` on lifecycle delivery and its service caller, plus formatter wrapping.
There is no scheduling change. The uninstrumented preparation carries those
same bounds; its removal-only comparison now uses the corrected snapshot.

`evidence/candidate-final-build/type-bound.diff` SHA-256:
`7518a23e8e7da26836a42c0a6afac40988a3aca960443b91ae4c3fc348257a90`.
Corrected `toolkit-source.sha256` inventory SHA-256:
`ef44fe9c1d83e40a8db673350f69c14720455987dbc8c6e001f617bec96b77d9`.
Actual `inputs/winit-candidate-trace-final-0.30.13.crate` SHA-256:
`48ef35f8bf52c5252c1000dcfa9879e999e4a68d731f05b0419566562d907d3c`.
Its new disposable lock SHA-256:
`ed0ce8944cda7fc5d442e878307ceb8813a972e80ee12f3f389d5da07ae97d91`.

Fresh `candidate-trace-final` consumer, private registry, native cache and target
are used. Offline locked metadata passes; selected source and frozen app
inventories pass with an empty extraction drift check. The replacement no-run
compile passed in **5m40s**, exit 0, recorded in
`evidence/candidate-final-build/build.log` and `build-exit-status`.
`linked-binaries.sha256` preserves the compiled app/backend identities.
This artifact is nevertheless **ineligible for runtime** because of the later
send-error privacy finding below. The earlier failed compile and this successful
but ineligible compile consume no native attempts.

The corrected selected archive's focused tests pass **17/17**; tool/test clippy
passes with warnings denied (`extracted-focused.log`, `clippy.log`). These do
not substitute for compiling the full native adapter/app. The revised plain
removal-only diff SHA-256 is
`ea3d7a6a7e845e428e3ecd0f98473a4ba7d9037c63cc93e64b62229e0ba063e0`;
its source inventory SHA-256 is
`90eb076fb1ef47047de54387264604e7edeb1dd594c19efb8c22c2e39ebf1752`.
They are retained with `-final` filenames under the plain preparation evidence.

## Additional self-review checkpoint before native execution

An IME error-path compatibility concern was found while the corrected build
continues. The original lifecycle sender returns `mpsc::SendError`, whose Debug
representation omits its payload. The candidate's reused `WakeSender` returns
`EventLoopClosed<Value>`, whose derived Debug includes its value. Existing native
preedit callbacks use `send(...).expect(...)`; a disconnected lifecycle receiver
could therefore expose window/preedit contents in a panic diagnostic. Ordinary
user-event WakeSender semantics predate this experiment and are not the issue.

No native attempt has occurred. The frozen selected package is unchanged.
Recommend restoring the original IME send-error contract before runtime with a
small IME-only sender wrapper that delegates enqueue/ping to the same WakeSender
and maps failure back to `mpsc::SendError`. Use it for both IME queue senders;
leave ordinary user/redraw sends and all scheduler/admission code unchanged.
Add actual-wrapper disconnected-send tests for payload return, hidden Debug and
no wake, plus successful callback-only wake. This is an error-preservation
correction, not a new scheduler or lifetime solution. A fresh source/archive
and exact-delta review would be required; no packaged extraction is edited.

Separately, the coordinator requested checking changed import/module regions
before freezing the plain archive. The plain preparation now orders the added
channel/service imports and admission module and wraps the changed import list,
without an unrelated vendor formatting pass. The removal-only diff including
those formatting changes is `remove-diagnostics-formatted.diff`, SHA-256
`21143c513065795d0632e142f06dd6dabce1b9d1ecbebb57ea5b47c4852bc91f`.
Its inventory is `toolkit-source-formatted.sha256`, SHA-256
`8d663bcc1b4c461102a803461b490540624f45fb3b147059ca60d6ad063e2920`.
Earlier reviewed diff/inventory artifacts remain preserved. No plain archive
has been frozen yet pending resolution of the error-path finding.
