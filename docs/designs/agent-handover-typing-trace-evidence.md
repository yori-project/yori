# First-commit trace preparation

DEV TEST ONLY. The [typing experiment](agent-handover-typing-experiment.md) and
its [independent review](agent-handover-typing-experiment-review.md) govern this
record. Production, the frozen app/smoke/backend, baseline evidence and E1 stay
unchanged. Independent exact-diff review approves one diagnostic X11 invocation
after final archive identity/build checks. No scheduler correction is part of
this patch.

## Instrumentation semantics

All paths below are relative to `target/native-toolkit/typing/`. Modified toolkit
sources live only in `sources/trace/winit-0.30.13/`. The ordinary request channel
is wrapped without changing its receiver or result. Each event loop allocates
one `Arc` recorder, shared by its existing sender clones and processor access.
There is no global recorder and no per-window history.

The recorder stores at most 4096 fixed-size enum values and an overflow flag.
It retains the oldest records; overflow never replaces them. The buffer mutex
is held only while appending, never across send, native filtering or app
callback execution. Recording adds allocation/locking overhead: this observer
effect is not evidence of identical timing to the pristine run.

| Record | What was actually observed |
|---|---|
| `Request SendAttempt` | Immediately before the original channel send |
| `Request Sent` | Original send returned success; not proof of application |
| `Request SendFailed` | Original send returned its error unchanged |
| `Request ApplyBegin/ApplyEnd` | Existing request handler entered/returned |
| `Request MissingIme` | Existing no-IME-object branch skipped this request |
| `Phase Cycle/Requests/Callbacks Begin/End` | Boundaries of existing processing |
| `Callback <kind> Begin/End` | Around the original app callback, once |
| `KeyBegin pressed/allowed` | Key event kind and existing permission sample |
| `KeyEnd filtered` | Existing `allowed && XFilterEvent` result, evaluated once |

Requests contain only `Position` or `Allow(bool)`. Callback kinds are Enabled,
Disabled, Preedit, Commit or Keyboard. No text, keycode, coordinates, window ID,
clipboard, input path or arbitrary event Debug output is recorded. No callbacks
or requests are fabricated, coalesced, reordered, additionally read or peeked.
Processing remains native X event, existing request drain, existing lifecycle
drain. The existing lifecycle mapping and composition guards are unchanged.

`ApplyEnd` does **not** mean native enable succeeded: the setter may return for
a destroyed context or ignore a recreation error. `KeyBegin allowed` is the
actual original filtering decision; false can mean absent/destroyed context,
not solely an explicit disabling request. A separate extra native probe is not
added. `KeyEnd filtered=false` with allowed=false means filtering was skipped.

A Sent(true) record before a key, with no intervening handling of that request,
supports pending-enable ordering. A later Apply(true) alone does not. Send
observations do not assert atomic order against unrelated concurrent producers.
The windowed smoke has one app window, but records intentionally lack identities
and input contents. Distinguishing review-cycle input from warm-up may therefore
remain ambiguous. Report ordering support rather than exact causal attribution
if the trace cannot identify the failed review interval unambiguously.

## Completeness and retention

The compile-time output directory is `evidence/diagnostic-x11/trace/`, created
fresh for the planned single diagnostic invocation. No app environment variable
is injected through the harness. Final recorder destruction writes to a
create-new `trace-<pid>.txt.pending`, with sequence numbers, a version header
and `END records=N overflow=<bool>`. After writing, flushing and syncing succeed,
a no-clobber hard link publishes `trace-<pid>.txt`; the pending name is removed.
The completed name cannot appear merely because buffered writes were attempted.
No per-event disk I/O or wakeup is added.

An absent completed file, sequence/count mismatch, overflow=true, pending-only
file or teardown/write error is inconclusive. A second recorder in the same
process cannot overwrite the first: publication fails explicitly. This smoke
uses one event loop; the diagnostic is not a general multi-loop recorder.
Errors report only the I/O error kind. Retain stderr and partial files; never
rerun to obtain a desired trace. Graceful harness cleanup asks the app to quit
before its bounded wait/kill fallback; forced termination may still prevent
recorder destruction. Missing output does not justify modifying that behavior.

## Package and verification boundary

`tooling/` is a standalone typed staging tool. It creates an actual `.crate`
archive from the dependency copy, updates only the copied sparse-index checksum
and disposable consumer lock, and leaves registry package identity/dependencies
unchanged. The consumer gets a distinct private Cargo home, native caches and
target. No path dependency, publication, global cache change or production lock
edit is used. An altered archive under the original version is explicitly a
local diagnostic input, never a released/published package claim.

`tooling/recorder_tests.rs` compiles the actual recorder source with a minimal
request-type adapter matching the original signature. These are isolated
recorder/channel tests, not native-typing or full toolkit test evidence. Six
cases cover bounded overflow, content-free formatting, payload/FIFO preservation,
send failure, write failure, and no-clobber/missing-directory errors. The full
consumer build separately compiles the actual native adapter and unchanged smoke.

Preparation encountered no missing package. An initial formatting command was
invoked above the worktree and selected an unconfigured stable formatter; it
failed before formatting. Running from the worktree selects the installed pinned
1.99.1 toolchain; no component was installed.

## Settled-source archive checkpoint

The reviewed full toolkit diff SHA-256 is
`48e7e27110dba68463899a19808884a2003824adc7d4a6ccda3e0369d4407f12`.
The complete source inventory file SHA-256 is
`253ec8b45b05608b0c179a7f33e18afd91e0f9f96315d83387611e90c8c5dc0d`.
Both are retained under `evidence/trace-build/`; the source remains frozen at
that reviewed checkpoint.

The final actual archive `inputs/winit-trace-final-0.30.13.crate` has SHA-256
`a9a592975c84ddfd09216b2f905eaa64d85176c9d774205356bce0796132beff`.
It is staged into **new** `cargo-homes/trace-final`, `consumers/trace-final` and
`native-cache/trace-final` copies, without modifying either earlier extraction.
Its disposable lock SHA-256 is
`69eaf5541f40ed5404491e10631b103865384c9fff1f0609b93940daa1a3db7f`.
The sole difference from the baseline lock is winit's archive checksum; the
manifest and frozen app-source inventory match. Offline locked metadata passes.
The actually Cargo-selected extraction verifies every reviewed inventory entry;
`evidence/trace-final-build/package-source-drift.log` is empty after excluding
Cargo's extraction-marker/checksum files. Archive and cache archive hashes match.

Six recorder tests pass against the **extracted final package**, compiled with
warnings denied. Staging-tool clippy with warnings denied passes separately.
The six tests still use the documented minimal request adapter; they are not
native execution. Final full workspace smoke compilation passed in 5m27s,
exit 0, in `evidence/trace-final-build/build.log`. The final app SHA-256 is
`f65561d5e7706a2fb9a748a7dec6a1db0f780816d38694c2bc8736c879776d3a`.

The preliminary archive is preserved as `inputs/winit-trace-0.30.13.crate`,
SHA-256 `17bb385d1efc696a4eed1c65db208c6a5b886e1ca304f9924b8332e7aaf33201`.
It predates the completed-file publication correction and is **ineligible for
runtime**. Its distinct consumer/build log remains under `consumers/trace` and
`evidence/trace-build/`; no success there replaces the final build requirement.
The preliminary no-run workspace smoke build passed in 5m32s, exit 0. Its log
and exit record are preserved; no native process was launched from it.

## Single diagnostic outcome

The approved unchanged X11 smoke **failed once in 12.73s**, exit 1, at the same
first native Japanese commit. One test ran, 83 were filtered out. The retained
failed PNG was visually inspected and shows `nいほん`, ten bytes. Later reopen,
focus-return and final source-isolation assertions were not reached. No retry
occurred and no scheduler correction was present.

All artifacts below are under `evidence/diagnostic-x11/`:

- `runtime.log`, `exit-status`, `commands.md`, timestamps and recorded scratch homes.
- `shots/failed.png`: 42260 bytes, SHA-256
  `a3afd8bd244af3cc0951f27fe3bef4f92a0aee0495e30d99e01d461e77b2ad5e`.
- `trace/trace-17550.txt`: 17672 bytes, SHA-256
  `6e817e1886c3fff278457de957900dd8e47f5fa694354ab2fd79b3cd7303e6d9`.
- `trace-completeness.txt` and empty `sequence-drift.log`: valid header,
  contiguous sequences 0–717, matching END count 718, overflow=false, one
  completed file and no pending file. Publication and removal confirm recorder
  write/flush/sync and pending cleanup completed; no recorder teardown failure
  is inferred away from an incomplete file. The harness retains a failure log
  tail, not the full app stderr after cleanup.
- `selected-source-verified.log`, `app-source-verified.log`, post-run source
  verification and matching before/after app/backend hashes. Frozen inputs remain
  unchanged. `cleanup.log` records removed owned world and absent recorded app
  PID; the smoke recipe returned through its own bounded cleanup/display trap.

### Actual sequence and interpretation

`late-enable-excerpt.txt` preserves the surrounding records. Sequence 318 is
Requests End. Disabled callback begins at 320; its Allow(true) send attempts at
321 and **succeeds at 322**, before callback end 323 and cycle end 325. The next
cycle samples **pressed=true, allowed=false at 327**, records filtered=false
at 328, and delivers Keyboard at 329–330. Only then does Requests Begin at 331
lead to Allow(true) handling at 332–333 and Enabled delivery at 336–337.

This is actual enqueue-completion-before-unfiltered-key evidence, not an
inference from later application alone. It directly demonstrates the proposed
late-enable scheduling defect in this run. Handling return still does not prove
native enable, but subsequent key samples do report allowed=true. The trace
contains only one pressed-key sample with allowed=false.

The trace deliberately has no keycode/text/window identity. The leading `n`
mapping and exact review-versus-warm-up attribution are therefore an inference
from the unchanged smoke's ordered input and matching PNG, not an independently
logged literal key. Keep that limitation separate from the observed ordering.
Three of six named native invocations are now consumed. Candidate implementation
remains held pending review of this evidence and the concrete design checkpoint.
