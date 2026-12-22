# Panel CPU supervision

[Locked M10f decision](gates/M10f.md) · [Reviewed design](designs/panel-cpu.md) · 21 December 2026

The latest owner decision supersedes the earlier CPU hold. It applies
to Linux and Mac plugins. Default activation remains gated.

## Contract

| Period | Limit | Enforcement |
|---|---|---|
| Startup and each idle interval | 100 ms total user and system CPU | The app samples every 10 ms and at dispatch. Wall time spent asleep does not use the budget. |
| One exchange | Five seconds elapsed | The supervisor and both directions of pipe I/O share an absolute deadline. Partial progress never extends it. |
| Guest lifetime | 3,600 CPU seconds | Soft and hard resource limits plus the supervisor's cumulative check. |

A process starts idle at CPU zero. The first sample must succeed on
the supervising thread. Before a request the worker checks the entire
idle interval. A complete response starts a new idle interval before
validation and persistence. A draft save, wake, elapsed wall time or
failed exchange cannot grant another budget. Unexpected exit, lost
monitoring, accounting regression and missed deadlines stop work.
The app checks for failure before activation and delivery. A stopped
session receives no additional requests. There is no guest renewal,
automatic retry, transfer replay or new permission.

On Linux the clock belongs to the actual sandboxed child. The app
checks the pinned process descriptor on both sides of the clock read.
It signals that descriptor and reaps the launcher separately. On Mac
an independent instance of the app executable runs without a window.
It reads its direct child's total task times, converts Mach ticks
with the host timebase and keeps the independent memory check. It
refuses automatic child reaping and joins supervision before reaping.
The app-owned Mac isolation probe retains its own five-second limit
and clean exit check. The test spinner never substitutes for the probe.

## Stopping while editing

Independent review found a race when the worker saw a stopped guest
while saving a draft or returning from a wait. The first regression
restored the earlier edit even though a later edit was accepted.
A separate regression reproduced a second edit reporting success
after its first enqueue failed.

A session now records a queued draft only after the channel accepts
the save. When supervision stops, the worker closes draft and control
admission under that same lock. It processes accepted saves, revocation
and removal in channel order outside the lock. It discards a pending
submission without contacting the guest. A synthetic encrypted vault
test reopens the persisted data with revocation on either side of the
last save. Storage code outside tests is unchanged.

## Release considerations

Sampling is subject to kernel accounting granularity and scheduling.
A process can cross 100 ms between samples. During a Linux app freeze
only the OS resource limits remain. A controlled Mac test with one
second of CPU allowed stopped an ordinary guest after 1.002 seconds.
A guest ignoring the signal continued until its own three-second stop.
The [Mac supervisor](designs/mac-panel.md#independent-supervision)
therefore runs in a separate session. The desktop can stop responding
without suspending the checks. Disconnect closes the guest even during
a stalled turn. Forcibly killing or suspending the supervisor itself
remains outside this guarantee.

## Apple silicon recheck

Use isolated homes. The native tests create a disposable Keychain,
exercise both packages and run the CPU fixture locally. They require
the host Rust compiler. The long test reads the guest's task time
from outside the supervisor, then verifies both processes are gone.

```sh
cargo test --locked -p yori-app --lib --features harness panel::runtime::mac:: -- --nocapture --include-ignored --test-threads=1
YORI_BIN="$(command -v yori)" just panel-demo
```

On Apple silicon the pinned Notebook completed 17,787 edits in 70.57
seconds, using 6.00 CPU seconds in a single guest. A synthetic idle
spinner ignored the OS signal and exited within 123 ms elapsed,
including supervisor cleanup. An active spinner was stopped even
while its scratch owner was suspended with SIGSTOP. After forcibly
exiting a separate scratch owner, both helper and guest were gone
within 100 ms. These are observations on one machine. The one-hour
threshold was exercised with simulated counters.

The two native packages passed the independent denial probe and
private draft restoration. Deleting a disposable Keychain item
blocked reopening without replacing the key or altering the saved
bytes. Ad hoc signatures failed the distribution check as expected.
S-090 passed with the released daemon. Production notarisation and
installation remain separate checks.

## Linux recheck

Use private scratch homes and the unchanged released daemon for S-090.
Run serially with four nextest threads. The two spin tests require the
static Linux Rust target. They compile only the local portable Rust
fixture into a private scratch folder and run it inside the real
sandbox. It accepts wait, idle, active and stall. No downloadable
package points to it.

```sh
just check
scripts/capped.sh cargo nextest run --locked --workspace --run-ignored all \
  --no-fail-fast --success-output immediate \
  -E 'package(yori-app) & (test(panel::runtime::cpu) | test(panel::runtime::tests::) | test(panel::runtime::launch::) | test(stalled_guest_close) | test(supervisor_stop_preserves_save)) - test(repeated_edits)'
scripts/capped.sh cargo test --locked --workspace --lib repeated_edits_under_the_lifetime_cap -- --ignored --nocapture
just panel-demo
just panel-proof
just registry-proof
```

Before the fix the unchanged long scenario stopped on edit 5,407
after 40.60 seconds. The last exchange took 1.06 ms. Both resource
limits were five seconds. The idle spinner survived a two-second wait.
The active spinner exited before its response deadline. These failures
were observed before changing the supervisor.

The sustained check sends 10,000 valid edits through the pinned Linux
Notebook in one sandbox. It verifies turn numbers and saved titles
and requires measured guest CPU above the previous five-second cutoff.
The short tests exercise both hard and soft limits on the guest and
launcher, denial of file, network and process access, loss of supervision,
a blocked worker, stalls, invalid replies, guest exit, stopped launcher,
retained drafts and cleanup.

## Verification on dev

The Linux workspace gate passed 1,317 tests with 70 skipped. The
dependency checks passed with 29 existing duplicate-version warnings.
All 19 focused checks passed, including the ignored sandbox tests in
the command above. The idle guest waited for 350 ms, answered another
request, then spun until stopped at 103.83 ms of total CPU including
startup. Active spin and parked stall expired after 5.002 and 5.004
seconds elapsed, consuming 4.995 seconds and 3.82 ms of CPU respectively.

The final 10,000 edits completed in 75.00 seconds with 9.255 guest
CPU seconds. Independent Linux kernel readings for the same process
and start time showed user plus system CPU crossing the old cutoff
from 4.98 to 6.50 and then 7.96 seconds. Both CPU limits were 3,600
seconds. The sandbox retained the 64 MiB address space cap, zero core
size, no effective capabilities, no new privileges and seccomp. Both
the guest and launcher exited. The long run used the real pinned
Notebook executable. The adversarial guest was synthetic.

The full workspace passed Clippy with warnings denied for the Apple
silicon target. The standalone guest also passed Clippy for both
targets. These checks compile the code without native Mac execution.
Independent review covered the design, supervision, identity,
shutdown and queue handling. The Mac handoff includes a test-only
CPU reading. Wait for both monitors to join before any child status
check that can reap the guest.

S-090 passed with the unchanged released daemon. The panel and
registry fixture proofs passed on one identical Linux app build.
The panel proof recorded the same host process with zero remote
machines, zero panes and no daemon socket. The fixtures exercise a
controlled catalog and local releases. No live approvals were used.

Five more rounds passed all eight lifecycle and draft checks each.
The idle spinner stopped at 106.31 to 108.09 ms of total CPU in
those runs. The final process inventory matched the initial one.
No new guest or launcher remained. Eight pre-existing processes
were left untouched.
