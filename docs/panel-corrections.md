# Post-registry panel review on dev

20 December 2026 · [Locked scope](gates/M10f.md) · [Reviewed design](designs/panel-corrections.md)

All results use unpublished source. The test publisher, registry
authority, policy clock, storage key, GitHub replies, version numbers
and update are synthetic. No trust inputs were provisioned.

## What failed first

- An Apple silicon default library build failed a compile-time assertion
  that panel support was off. Cargo test unifies the harness through dev
  dependencies. Only standalone default package builds test that boundary.
- The new Rust verifier rejected the original Notebook fixture after
  changing the source. Removing the guest probe dependency also changed
  the Mac Results link identifier. A separate source export reproduced
  all five guest outputs. One-at-a-time changes to source, the update
  executable and libiconv stub were each rejected. Restoring all three
  inputs made the comparison pass again.
- An empty edit dismissed a draft warning and broke paste. Equal length
  edits left a composition alive. A slow reply lost typing without
  warning. Further review reproduced an empty commit consuming cancellation
  and continuation text entering the next record.
- Closing a draining worker blocked for the entire two-second test stall.
  The worker now owns the final queue drain under the lease. The app
  retains join handles from spawn and waits on one six-second deadline
  after closing all windows. A stuck system call or forced exit can
  still lose undurable changes.
- A full capture had no clear first-row failure. The guest now shows
  **Capture failed** and retains the original draft, all other records
  and trash. Undo only reclaims an untouched generated blank. The test
  restarts and sends a fresh, different capture after Undo. It also
  verifies the exact card and lane after reopening.
- A damaged policy candidate disappeared on the second read. Tests cover
  repeated failures, corrupt copies, matching recovery, interrupted
  refresh, conflicting generations, lock contention and signed blocks.
- The observer predicate missed an uppercase private fragment. The first
  later-marker attempt was consumed by the focused panel. S-090 now
  deliberately hides it, sends a new terminal marker and checks the
  observer snapshot containing it for private fragments. It also proves
  the exact controlled basename on the other machine.

## Fixture provenance

Use Linux x86-64 with Rust 1.99.1, the locked sources, both Rust targets,
and reviewed cross-link stubs. In the guest run `just check fixtures`.
The default release optimisation is s. The synthetic update builds
the same sources with z. The independent app probe uses its own Cargo
workspace. From the app root set GUEST to the absolute reviewed guest
export and run

```sh
(cd crates/app/panels/probe && just fixtures "$GUEST/target/MacOSX.sdk")
cargo run --locked -p yori-app --example verify-panel-fixtures -- "$GUEST"
```

The app fixture README documents exact Zig 0.17.0 stub reconstruction.
Use fresh build outputs. The verifier pins the guest and probe source
trees and compares actual outputs against the app fixtures. It never
runs the supplied guest. These digests record the 20 December test.
For the current probe pins use the app fixture verifier.

| Input | SHA-256 |
|---|---|
| Guest source and recipes | 58d2dbade1d90e397d33c5c022cba7babbec57dc06c1266f8d73dee77f7a3e10 |
| Probe source and recipes | 471207644086d079e768a2ca0a977fe83097fc0104550b012777aa2317417731 |
| Notebook Linux | ef64e4b82231d5b64dac47382c590a040fe00b94915ac5e8cde2b9e1ab1ccbbe |
| Notebook Mac | 26a25c56a55287bece3c92f79dc35cb9b03dc89b2785e769f2653a4657bbda43 |
| Results Linux | c76be961886db3cec4e07f88459b252d9b40d4e5b4e20b6061c39624f89e90b8 |
| Results Mac | 411198c56f4ab7bca626e03fc96c5c1014a3e2292e17742a487f30f7a6bc6a9e |
| Synthetic update Linux | 446bf5cce5b1932d01ad5315959959164256509041534118706e0ea2cb674792 |
| Probe Linux | 8e8228a7d544e3fa018121cf45934d272a1ccfb2b09112d2aa7f9c48658f5aac |
| Probe Mac | 56e1dc3a7ff891fbd633ef83d7311e7788d8fecc551407ee9b3d37bbe70bc2f4 |

## Verification

The standalone guest passed 20 tests plus format, lint and dependency
checks. The registry passed eight default tests and the separate offline
staging rehearsal with a throwaway authority. Its source was unchanged.
The Mac target passed standalone checks with and without panels plus
all-target Clippy on the Linux cross builder.

The final app `just check` passed 1,292 tests with 67 skipped. The
dependency audit passed with the same 29 duplicate-version warnings
as the baseline. A previous overlapping build caused 29 missing-binary
test failures. Subsequent runs separated compilation from test execution.
The standalone feature-off X11 check passed with no IP connect or sendto
calls in the trace. The Wayland and X11 smoke runs each passed 11 cases.
S-090 passed against the unmodified released Yori 0.1.27 executable
with SHA-256
`f0090518987e7ae19e1fbb1bea340b98b71918b59e930f9a796e93be7fa5fa7a`.

The daemonless panel and registry proofs used one Linux host build
with SHA-256
`fc16f917d102e29ae7977def49e97595afb6474e59c0643b19b17357df4af785`.
Notebook and Results ran in the same process before the restart check.
The controlled proofs exercised paste and stale focus, search, board,
drag and keyboard moves, undo, memory-only mode, approval, withdrawal,
offline recovery, blocked updates and small-window removal.
To repeat with the prepared fixtures, run `just panels-disabled`,
`just panel-demo`, `just panel-proof` and `just registry-proof` separately
from the app checkout in isolated homes. Use the released Yori binary
for S-090. The proof commands use private displays.

Three independent reviews covered the design, implementation, probe,
installer, input, privacy, shutdown and policy changes. Follow-ups
strengthened the default sidebar and shortcut evidence and the policy
recovery tests. They also caught unfocused IME warnings, a stale warning
on entering the URL form, missing worker registration before the first
reply and cancellation while checking signatures.

## Child cleanup and scratch audit

The old Linux test checked only the launcher. A stronger assertion
caught the stalled probe still alive after launcher exit. A second test
stopped the launcher itself and timed out after one second. Both now
pass with the guest pinned before launch and bounded cleanup. The
stopped-launcher case took 0.27 seconds in the full suite. The drain test
preserved the accepted draft. All eight focused tests passed.

Of 43 stalled candidates, six belonged to the current review. Those
six were stopped before the pinning instruction using numeric PIDs
after scope, parent, timing, wait state and executable checks. Their
absence was confirmed, but those signals lacked pidfd protection.

The 37 older candidates included 29 matched to this checkout's test
scopes, timestamps and scratch logs, including pre-registry runs.
The independent reviewer agreed with that attribution. The audit
pinned each candidate by pidfd before rechecking saved start ticks,
parent, systemd invocation, cgroup membership, image digest, read-only
mounts, isolation, blocked state and disconnected input and output.
It signalled only the 29 verified orphans through those descriptors and
confirmed all 29 exits. Eight direct Cargo runs lacked sufficient
attribution. Leave them untouched. Keep machine-specific evidence
private. A live or ambiguous process must never be selected by a
name or executable hash alone. The final inventory after both app
proofs and ten consecutive runs of all three lifecycle regressions
was identical to the post-cleanup inventory. All 30 checks passed,
with zero new orphaned guests or surviving launchers.

Child cleanup remains a merge condition. These checks cover observed
Linux shutdown paths. Forced host death, an uninterruptible kernel wait
and native Mac cleanup are outside that evidence.

## Open limitations

- The manual Linux test `repeated_edits_under_the_lifetime_cap` failed
  on valid turn 4568 after 38.18 seconds with an 8192-byte body and
  32 notes. The final exchange took 2.86 ms. The guest reached five CPU
  seconds and Bubblewrap returned 137. This is distinct from the
  five-second wall deadline on a single exchange. Both limits applied then.
  A second run with the rebuilt guest failed on turn 3753 after 36.56
  seconds, with a 3.53 ms final exchange and the same exit status.
  Ordinary tests exclude this long diagnostic. API 4 cannot establish
  continuity of ephemeral controls, grants or focus across a new guest.
  The later [CPU policy](panel-cpu.md) replaced the lifetime limit.
  No process renewal, automatic retry or transfer replay.
- On 21 December a second late synthetic commit reached a scratch
  terminal. The revised host rejects ambiguous input until an observed
  end and a new composition, with a local recovery instruction. Permission
  callbacks are insufficient. Arbitrarily reordered native input remains
  unattributable with the current window library.
- Wayland matrix case 13 previously timed out waiting for にほん.
  The last marked text was ｎ after the warm-up. The trace does not
  distinguish a late focus change, input method state or lost delivery.
  The case uses a terminal with no panel focused and fails before
  conversion. Keep the original timeout and treat this as unresolved.
- One S-090 run failed before privacy assertions when the viewer
  reported a duplicate attachment on channel 2. The 21 December
  regression reproduced a new attachment before the old pane detached.
  The app now retains the existing attachment for the same machine,
  session and terminal when the owner supplies the first layout.
  No change to the daemon, client protocol or test timeouts.
- Published yori-scenario 0.1.27 still has a private closed milestone
  set ending at M10b. Its raw check rejects M10f and skips coverage for
  unrecognised rows. The app checks the raw disagreement and actual
  locked gates, then retains the in-memory M10a coverage adapter with
  negative tests. Native support needs a shared checker release.
  Local gate validation and fixture-only ad hoc linking follow session
  guidance. The specific adapter and cross-link recipes are builder choices.
- Permanent trash deletion needs a separate decision. Mac sandbox
  enforcement, native shutdown, Keychain, signing and notarisation are
  unverified. Default activation remains blocked. No profile widening,
  credential use, publication, device install or deployment.
