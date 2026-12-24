# B6 corrected candidate: native evidence

DEV TEST ONLY. This records the bounded experiment approved in
[the typing design](agent-handover-typing-experiment.md), with the independently
reviewed [sender correction](agent-handover-typing-sender-evidence.md).
Production sources/dependencies, E1 and other tracks remain unchanged.

## Frozen inputs and build prerequisites

All artifact paths below are relative to `target/native-toolkit/typing/`.
The eligible consumers are `candidate-private-trace` and `candidate-private`.
Their actual registry archives, complete source inventories, disposable lock
hashes and selected-source checks are in the sender evidence. Earlier compiler
failures and privacy-ineligible artifacts remain preserved; none was run natively.

- Corrected traced full-workspace library check: **PASS, 4m 13s, exit 0**.
- Corrected traced full smoke no-run build: **PASS, 6m 12s, exit 0**.
- Corrected plain full smoke no-run build: **PASS, 6m 43s, exit 0**.
- Plain `cargo clippy --locked --offline --workspace --all-targets -j 1 -- -D warnings`:
  **PASS, 4m 18s, exit 0**.

Build outputs and real exit records are in `evidence/candidate-private-build/`
and `evidence/candidate-private-plain-build/`; Clippy is `workspace-clippy.log`.
This checks the app workspace with the actual packaged native dependency. It is
not a claim that all upstream toolkit lint debt has been eliminated. The focused
included-source tool/test Clippy modes also pass; selected-source tests remain
20 traced and 14 plain. No unrelated full unit suite was run for this experiment.

Linked corrected traced app SHA-256:
`c4eac77720980158971f8eb6174f014ae8941299a3cc06f9d8a5ead12e93b63f`.
Linked plain app SHA-256:
`77fe98ff088ce7175333353a1934e4aa9134de379eb67a01fae4264f3e069c4c`.
Frozen backend SHA-256:
`ea1cb308944bebe5d5bb65131ec308a373532260b378f1927d24000dcdd192b3`.
Each build retains `linked-binaries.sha256`; the traced smoke binary is also
hashed. No installed agent or provider is invoked.

## Corrected diagnostic X11: one invocation

After explicit independent P1 closure and coordinator approval, the one
corrected diagnostic invocation **passes in 3.89s**, exit zero: one selected
test, 83 filtered out. This is the fourth named native invocation overall, not
a rerun replacing any of the three retained baseline/diagnostic results.

Evidence directory: `evidence/candidate-private-diagnostic-x11/`.
`commands.md` retains the exact capped recipe and isolation environment;
`runtime.log`, `exit-status`, `started-at` and `finished-at` retain the result.
Private Cargo/native caches, an owned target, offline Cargo/jobs 1, four nextest
threads and fresh short scratch homes were used. Invoking HOME/CODEX_HOME are
unchanged. The recipe owns its Xvfb; the unchanged smoke owns its separate
display/session bus/Fcitx instance and source shell. No extra delay, warm-up,
input injection workaround or assertion change was introduced.

The unchanged smoke verifies **exact clipboard `にほん` twice**, first after
opening the review and then after closing/reopening it and returning focus.
It also verifies the source receives exactly `x`, not review input. Its original
warm-up still precedes the test: this is post-reset first-input evidence, not
truly cold initialization. The pristine X11 baseline failed at the first commit
with `nいほん`; its later assertions were not reached or retroactively claimed.

Both retained PNGs are composition screenshots taken before the commit; they
are not themselves screenshots of the exact clipboard assertion:

- `shots/smoke-handover_native_ime-native-composition.png`
- `shots/smoke-handover_native_ime-native-composition-after-focus.png`

Each is 44,107 bytes with SHA-256
`98ff8f9db282ebc933a6b6a05ac7be6a58eab53d72047ded58e5de5a122441e2`.
Visual inspection shows Japanese preedit with no stray Latin prefix. The two
identical PNG hashes are retained as produced, not replaced with fabricated
different frames. The exact committed string is established by the smoke's
unchanged clipboard assertions, not inferred from these preedit images.

## Trace completeness and ordering

`trace/trace-179587.txt` is 37,166 bytes, SHA-256
`4ca87bb2f9e4a179ad0e4a1aae13e387da802cd79e1f5ed96f869b9ba18234ba`.
All **1,486 records** are consecutive, zero through 1,485; the footer agrees and
says `overflow=false`. No pending file remains. `trace-completeness.log` and
`artifacts.sha256` retain these checks. The final trace was flushed at app exit.

Representative reset sequence, retained in `reset-order-excerpt.txt`:

```text
379 Callback Disabled Begin
380 Request SendAttempt Allow(true)
381 Request Sent Allow(true)
382 Callback Disabled End
385 Request ApplyBegin Allow(true)
386 Request ApplyEnd Allow(true)
389 Callback Enabled Begin
390 Callback Enabled End
429 KeyBegin pressed=true allowed=true
430 KeyEnd filtered=true
```

Unlike the retained baseline diagnostic, enable application and its lifecycle
callback finish before this next key is admitted. The structural trace contains
no keycode/text or raw window identity; mapping this key to a particular literal
character or review cycle remains inference. Together, actual prior pending
enable/unfiltered-key ordering, the reviewed queue correction and unchanged
native first-input assertions support the late-service explanation without
claiming a content-bearing trace proves a precise character identity.

## Diagnostic cleanup and boundaries

`cleanup.log` records that the exact smoke world visible in the retained image
is removed, traced app PID 179587 is absent, and the recipe returned through its
display trap and smoke cleanup. The empty invoking scratch home root was removed.
No outside process was signalled. No candidate native process is known active.

All frozen app-source entries and production manifest/lock/smoke/recipe hashes
still match after execution (`production-source-after.log` and
`production-boundary-after.log`). Pre-runtime package, selected-source, linked
binary and frozen app checks also passed and remain beside the run.

The independent [verification review](typing-verification-review.md) accepts
the diagnostic trace, images, assertions and package/build identities. The
coordinator concurs and releases the two already scoped plain invocations.

## Final uninstrumented native results

Both use the exact reviewed `candidate-private` archive and linked app named
above, with no trace instrumentation and no additional behavior change. Each
uses its prepared command once, fresh short scratch homes and a separate owned
display/IME environment. Both retain their first outcomes; neither was retried.

| Backend | Result | Test count | Evidence directory |
|---|---|---|---|
| X11 | **PASS, 4.79s, exit 0** | 1 passed, 83 filtered | `evidence/candidate-private-x11/` |
| Wayland | **PASS, 2.86s, exit 0** | 1 passed, 83 filtered | `evidence/candidate-private-wayland/` |

Each directory retains `commands.md`, `runtime.log`, `exit-status`, start/end
timestamps and prepared/runtime/after identity checks. Both run the unchanged
smoke through both review iterations, exact clipboard `にほん` assertions and
the final source-only `x` assertion. Wayland is a regression check: its pristine
baseline already passed, so this is not presented as fixing a Wayland failure.

Each directory retains the two original pre-commit composition PNGs under
`shots/`, with the same filenames as the diagnostic. Visual inspection of each
backend's first image shows Japanese preedit without the stray Latin prefix.
Within each backend the two PNGs are byte-identical, as produced; committed
clipboard correctness is established by assertions rather than image inference.

| Backend | Size of each PNG | SHA-256 of each PNG |
|---|---|---|
| X11 | 44,077 bytes | `0075bd6606858816af0d15f39d139aaa4ca5f4349985ce49f225a350d9899298` |
| Wayland | 43,787 bytes | `d17c99f1345af62e88abdd89c6e0d3b95ac1a964e293408b5ae97a7f4d995a8c` |

Each `artifacts.sha256` records exact paths and hashes. No plain trace was
expected or generated. Both owned smoke worlds visible in the PNGs are removed;
no running app command matches the exact private consumer binary path. Each
recipe returned through its cleanup trap and smoke cleanup. Empty invoking
scratch roots and the empty corrected build/check roots were removed. These
observations are retained in each `cleanup.log` and the plain build's
`scratch-cleanup.log`; no unrelated process was signalled or directory removed.

After both runs, prepared source/package/lock/linked-app/backend identities still
match. Production source inventory and manifest/lock/smoke/recipe checks pass;
the frozen consumer source inventory and actual archive/cache checks pass too.
The per-run `after-*`, `production-*-after.log` and `frozen-consumer-after.log`
records retain those results. Workspace Clippy was not repeated unnecessarily.

## Final bounded disposition

The six named native invocations are now complete, with every first outcome
preserved: pristine X11 failed, pristine Wayland passed, uncorrected diagnostic
X11 failed, corrected diagnostic X11 passed, plain X11 passed and plain Wayland
passed. Earlier compile failures and the privacy correction history also remain.
No new native invocation is planned or authorized by this evidence record.

**Reproduced:** real post-reset X11 first input yielded `nいほん` rather than
`にほん`; structural diagnostic evidence exposed a pending enable before an
unfiltered key. **Disposable correction verified:** the reviewed bounded queue
service/wake/admission change, with the original private send-error contract,
passes the unchanged native assertions with and without tracing; plain Wayland
regression also passes. Structural records support the ordering explanation
without proving literal-key attribution or sole causality.

**Not shipping:** production sources/manifests/locks and native activation are
unchanged. This is not an integrated toolkit release or a production dependency
decision. Missing/destroyed native-context behavior, full native lifetime safety,
truly cold initialization, stress reliability and macOS/Windows remain unverified
or outside scope. E1 is separate and not integrated. Final independent review
of the two plain outcomes is [accepted and closed](typing-verification-review.md#final-plain-evidence-and-closure);
all experimental sources remain held.
