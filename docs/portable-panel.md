# Portable panels

[Design](designs/portable-release.md) · [Scope](gates/M10f.md)

A portable panel is one Wasm module that runs on Mac and Linux. Its
author signs the release with their own key and needs no Apple account.
The app interprets it with its own runner, inside the same sandbox,
watchdog and permissions as every panel. See the [desktop build guide](engineering/releases.md#extensions)
for supported packages. Plain Cargo builds have no panels.

To publish or review one, follow the plugin catalogue's
[portable guide](https://github.com/yori-project/plugins/blob/main/docs/portable.md).

## What a person sees

- **Extensions** and a direct GitHub URL work as for a native panel. The
  review page shows **Portable panel** and the source commit in place of
  an Apple team. Permissions start off.
- A release that offers both kinds installs as native where this device
  runs native panels, else as portable. An update keeps the installed
  kind where it can. A move from portable to native, or to another
  publisher key, is refused and the installed release stays.
- A newer portable release may replace a native one signed by the same
  key. The review page asks for that move and what happens to the notes.
  See [moving from a native panel](private-panel.md#move-from-a-native-panel).
- **Saving on this device** works the same on Mac and Linux.
- On Mac, if a verification ticket is missing for Yori's own probe or
  runner, macOS may contact Apple when opening a portable panel. Cached
  tickets need no lookup. The plugin gets no network access.

## Build an app that runs them

The runner is compiled into the app, so nothing beside the app can
replace it. Give its path and its reviewed SHA-256 separately:

```sh
(cd crates/app/panels/portable && cargo build --locked --release --target x86_64-unknown-linux-musl)
export YORI_PANEL_RUNNER="$PWD/crates/app/panels/portable/target/x86_64-unknown-linux-musl/release/panel-runner"
export YORI_PANEL_RUNNER_SHA256=<reviewed digest>
cargo build --locked -p yori-app --bin yori-app --features panels
```

Setting one variable without the other fails the build. With neither, or
with bytes that differ from the digest, a portable panel is refused. A
distribution build also needs the approval key, and on Mac the probe and
a runner signed by the app's team and notarised. See the
[operator guide](../crates/app/panels/README.md).

## Verify

Stage a fixture with the catalogue's `portable-demo`, then run

```sh
just portable-check path/to/fixture
```

For any other plugin, make a fixture with the catalogue's `pack` from the
steps `listed`, `approved`, `updated` and `blocked`, then run

```sh
just portable-lifecycle path/to/fixture
```

It installs the plugin in the app window, types into it, breaks an update
and reopens the kept release, updates, blocks and removes it. It takes
every name from the fixture and leaves pictures in
`target/portable-lifecycle`.

`portable-check` runs the runner's own format, lint, tests and dependency
policy, builds it, pins the fixture and runs each check in a scratch
home: hostile guests in the real sandbox, a full notebook saved and
reopened, changed policy, tampered bytes, offline reopening, blocking
and removal, the app window, and S-090.

### Results on 22 December 2026, x86-64 Linux

The module is Notebook 0.4.0 built from the pinned source on Linux,
digest `0a419c03…`. Debug app, release runner.

| Check | Result |
| --- | --- |
| Open | 51 to 73 ms |
| Save a small edit, 95th percentile | 0.4 to 0.6 ms |
| Save 32 full notes, slowest, 542 KB file | 195 ms |
| Reopen that notebook | 423 ms |
| Endless loop, memory growth, reading twice, work after replying | Stopped and reaped |
| File, socket, clock or random access | Refused before it starts |
| Native Notebook and its notes to portable | Passed |
| S-090 | Passed |
| `portable-lifecycle` with an unrelated checklist plugin, five runs | Passed |

### Apple silicon on 22 December 2026

The same Linux-built Notebook module passed on Apple silicon at
`ad3fe86` and again at `4527bf6`. The latter run used a debug app,
a release runner and a temporary home. Both `just portable-check` and
`just portable-lifecycle` passed.

| Check | Result |
| --- | --- |
| Open through first verified view | 260 ms |
| 1,000 small edits without storage or drawing, 95th percentile | 265 µs |
| Save 32 full notes, slowest, 542 KB file | 139 ms |
| Reopen that notebook | 555 ms |
| Move native Notebook with its notes to portable | Passed |
| Offline reopen, tamper detection and blocking | Passed |
| S-090, private draft across machine switches | Passed in 7.63 s |
| Checklist 1.0.0, failed update recovery, update to 1.1.1, block and removal | Passed |

These runs used local test catalogues.

### Live catalogue on 22 December 2026

The second signed [catalogue](https://yori-project.github.io/panels/catalog.json)
approved [Notebook 0.4.0](https://github.com/yori-project/yori-notebook-plugin/releases/tag/v0.4.0).
Two independent builds matched the public module. The release fingerprint
was `35631d13a1fe6395fc5af1e616ab47ab150345e392f63b93a2ccec5493c9c2f8`.
The desktop stayed unreleased. All checks used temporary app homes.

On Linux the standalone app installed through Discover with no daemon
connected. The displayed fingerprint matched and all permissions started
off. With only storage enabled, a note and its column survived an app
restart. Reopening required granting storage again. Removal deleted the
module and kept the private file with mode 0600.

On Apple silicon the app runtime refused the first launch with no Apple
tickets cached. After fetching both tickets with `codesign --check-notarization`,
the integration test installed the same release, saved and reopened a
note and removed the module. The standalone Mac build also compiled.

After the fix, a [clean Mac](https://github.com/yori-project/yori/actions/runs/51080972402)
confirmed the system check sequence on both signed files. Each local
check returned 3, the identity matched, the first ticket lookup passed
the full requirement and a subsequent local check passed. On Apple
silicon the app verifier also passed with the initial miss simulated
and real checks thereafter. A wrong team failed without a lookup.
The live install test passed again with cached tickets.

[Signing run 8](https://github.com/yori-project/yori/actions/runs/51078147722)
recovered the matching files from Apple silicon builds 4 and 5 after
GitHub could not allocate builders for runs 6 and 7. Both files passed
Developer ID, team, arm64 and notarisation checks. The temporary main
rule and recovery action were removed.

| Signed file | SHA-256 |
| --- | --- |
| panel-runner | `c246d59cdda45cadd721e9e20ef95ce88486257469013fa3819611a2c49ec110` |
| yori-isolation-probe | `20385dcc08e0918d1dfa18b8baa7446f8f6c0c0da6814772844c01881b44bdce` |

## Runtime comparison on 22 December 2026

These runs used a module built on a Mac, digest `bd88ebd4…`. The
interpreter passed both proofs and S-090 on Apple silicon and x86-64
Linux. Ten simultaneous app workers each verified 1,000 synthetic edits
in separate scratch homes on each platform.

| Debug host and release runner | Median open | Median of save p95 |
| --- | ---: | ---: |
| Apple silicon native reference | 246 ms | 87 µs |
| Apple silicon interpreter | 282 ms | 280 µs |
| Apple silicon compiler | 375 ms | 118 µs |
| Linux interpreter | 54 ms | 355 µs |
| Linux compiler | Failed before ready | Unavailable |

Each row uses seven fresh serial workers. Open measures preflight
through the first verified view. Each worker times 1,000 small saves
without storage grants. These timings exclude drawing and human input.

Ten standalone runners after the same workload occupied 37 MiB
interpreted and 176 MiB compiled on Mac, 20 MiB and 81 MiB on Linux.
Summing resident sizes can count shared pages more than once. The
compiler ran outside Linux confinement even under the address limit.
Reproducing the sandbox denials of system randomness and file opens
caused it to abort before ready. The interpreter passed both denials.

The owner chose the interpreter on 22 December 2026. The compiling
runtime stays a separate local comparison.
