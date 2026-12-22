# Portable panels in a scratch app

[T10f.10 design](designs/portable-panels.md) · [Scope](gates/M10f.md)

This experiment runs a Rust API 4 panel from a reviewed catalogue
revision. The desktop owns the UI, permissions and private storage.
Only the app's runner is a platform executable. The guest is a single
Wasm file for both supported platforms. Default builds stay unchanged.

## Try a reviewed guest

1. Review the source repository, committed submodule, version, scopes
   and locked dependencies. Build the exact commit twice offline in
   clean, credential-free environments. Compare the outputs and record
   the digest. Never build a submission in the signing environment.
2. Obtain a local catalogue fixture from that review. It contains
   `panel-v4.wasm`, `packages.json`, `catalog.json`, `root.json` and
   three signed decisions named `listed.json`, `approvals.json` and
   `blocked.json`. Use separate disposable publisher and policy keys.
   Obtain the root and package list digests from the trusted staging
   step. The harness uses the test clock in the pinned root. Restaging
   creates new keys and requires new pins.
3. Build the [interpreter](../crates/app/panels/portable/README.md)
   for the host. Hash the release binary before placing a copy named
   `panel-runner` in the fixture. Keep all three trusted SHA-256 values
   separate from this directory. Changing the runner requires a new pin.
4. In a separate shell set `fixture` to the absolute directory and
   `root_pin`, `releases_pin` and `runner_pin` to the reviewed lowercase
   digests. Run these commands from the app repository on a private display.

```sh
scratch=$(mktemp -d /tmp/yori-XXXXXX)
export YORI_HOME="$scratch/home" YORI_CONFIG_HOME="$scratch/config"
export YORI_APP_HOME="$scratch/app" YORI_TEST_PANEL="${fixture:?}"
export YORI_PORTABLE_ROOT_SHA256="${root_pin:?}"
export YORI_PORTABLE_RELEASES_SHA256="${releases_pin:?}"
export YORI_PORTABLE_RUNNER_SHA256="${runner_pin:?}"
cargo build --locked --offline --workspace --example panel-try --bin yori-app
target/debug/examples/panel-try target/debug/yori-app portable
```

Choose **Notebook**, **Review release**, then **Install approved release**.
Check the source and permissions. No grants are preselected. Closing
the demo discards the session. The direct URL review uses simulated
release metadata. The live installer only accepts native targets.

## Verify Notebook

Use the same shell with a fresh app home for each ignored test. Run
ordinary tests in a separate shell without the portable environment.

```sh
target/debug/examples/panel-try target/debug/yori-app portable-proof
YORI_APP_HOME="$scratch/policy" cargo test --locked --offline -p yori-app \
  --features harness --lib catalog_install_offline_reopen_and_block -- --ignored
YORI_APP_HOME="$scratch/timing" cargo test --locked --offline -p yori-app \
  --features harness --lib notebook_round_trips -- --ignored --nocapture
scripts/scenario.sh run S-090 --json
```

The UI proof checks discovery, review, installation, denied storage
and moving a card. The policy test checks changed approval, tampered
bytes, offline reopening, blocking and removal. S-090 covers a draft
across machine switches and privacy when another person is viewing.

## Local results on 22 December 2026

Two clean builds produced identical 173,258-byte modules. The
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

Use the interpreter for further trials. Keep the existing sandbox.
This exercise does not qualify a runtime for distribution. Large
private snapshots, production catalogue builds, durable publisher
identity and live delivery remain outside the demonstrated path.
