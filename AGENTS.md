# Yori, the app: rules for agents

This repository is Yori's desktop app, `yori-app`. Read `docs/README.md`
and `docs/product.md` before your first change, then the docs your task
touches.

## Before you start

0. **Check the gate.** Work only on a milestone whose gate in `docs/gates/`
   is **Locked** by the owner. No locked gate, no code (see
   `docs/stage-gates.md`). If the gate doesn't answer something you need,
   stop that piece of work, add the question to the gate's "Open during
   build" section, and ask the owner. Never assume.
1. Pick a task within that gate from `docs/roadmap.md`. One task, one
   branch, one pull request.
2. **Design it first.** Write `docs/designs/<task>.md` from
   `docs/designs/TEMPLATE.md` (states, formats, messages, promises, how it
   fails) and have it reviewed before any code (`docs/stage-gates.md`,
   step 4).
3. Find its scenarios in `docs/engineering/scenarios.md`. Write or extend
   them first and see them fail.
4. Read `docs/engineering/standards.md`, `docs/engineering/testing.md` and
   `docs/engineering/app-testing.md`, and `docs/app-requirements.md` for
   the owner's requirements and the UX rules.

## Hard rules

- **Use the vocabulary in `docs/product.md`** in code, messages and UI.
  New concept → glossary entry in the same pull request.
- **The daemon decides; the app asks.** Never enforce a permission only in
  the app. What each layer owns is D27 (`docs/decisions.md`): the daemon
  has authority, the facts only it knows (sent as structured values, never
  guessed by a client), lasting state and races; the client crate,
  `yori-client`, the shared plumbing; the app the experience. A fact the
  app lacks is a protocol addition, asked of the daemon's repository
  (raised in a gate there first), never an app-side workaround: no
  guessing, timers or polling for what the daemon knows.
- **Roles come from the transport**, never from a message: the app shows
  the role its daemon says, and never decides one.
- **Clean implementation (D12).** Build from these docs. Don't copy code,
  text, names, icons or visual design from other products, and don't name
  other products in code or docs. The agent catalog names each program by
  its own name, with its own mark (D24).
- **Permissive dependencies only (D11)**; bundled fonts are D32's.
- **Never touch the real setup.** Run everything with `YORI_HOME`,
  `YORI_APP_HOME` and `YORI_CONFIG_HOME` set to a scratch directory
  (`mktemp -d /tmp/yori-XXXX`; keep the path short). Start a scratch app
  by running the binary itself, never through the desktop, `open` or
  Finder, which would give it your real homes. Never connect to, signal or
  stop a daemon or an app you didn't start.
- **Docs move with code.** A behaviour change updates the matching doc in
  the same pull request.
- **This repository stands alone.** It uses another repository only as a
  published package, a crate by its name and version or a released
  program, never by a path or link into its files: say what it needs in
  words. Its crates come from crates.io; the daemon is `yori`, the one
  `YORI_BIN` names, else the latest release that has the daemon's part;
  the relay is `yori-relay`, the one `YORI_RELAY_BIN` names, else a
  release's.
- **Cite only what this repository holds**: its own gates, designs,
  roadmap tasks and decisions. A record that isn't here is restated in
  words, with its reason.

## Build and check

```sh
just build          # cargo build
just test           # unit and integration tests, in a capped scope on Linux
just quick          # while working: fmt, clippy and tests for the crates changed since main
just check          # fmt check, clippy -D warnings, tests, cargo deny, what each crate may reach: once before merging
just scenarios      # every scenario with app people, in scratch homes
just scenario run <id> --json   # the runner with any arguments (`just scenario list`)
just app-smoke      # the smoke checks on Xvfb (`wayland`, or `both` on Linux; then a run count and check names)
just app-actor      # the app people's own tests (on the Mac, where `just check` skips them)
just worktree ../yori-<task> <branch> [base]   # a worktree for a task, ready to build at once
```

**One integration test binary for each crate.** Every file in a crate's
`tests/` is a module of `tests/main.rs` (the app's root is
`tests/smoke.rs`): a new test file needs its `mod` line there, or it
isn't built. A test's name starts with its file's, so one file's tests
are `cargo nextest run -E 'package(yori-app-scenarios) &
test(/^catalog::/)'` (`docs/engineering/testing.md`, "One test binary
for each crate").

**One worktree per task, made with `just worktree`.** It refuses a folder
that exists and starts a new branch from `base` (main when left out).
Every worktree keeps its own `target/` (never share `CARGO_TARGET_DIR`
between them: cargo goes by file times, and a shared one builds stale),
but what doesn't depend on the checkout is shared, so a new worktree's
first build compiles only this repository's own crates: libghostty-vt,
which `yori-vt`'s build makes, in `~/.cache/yori/ghostty-vt`, the pinned
Zig in `~/.cache/yori/zig`, and, with sccache installed, compiled
dependencies.

**Sharing the machine with another builder:** set
`NEXTEST_TEST_THREADS=4` (each, on 12 CPUs) so your tests don't take every
CPU; the heavy tests already take several slots each
(`.config/nextest.toml`; `docs/engineering/testing.md`, "Sharing the
machine", and `docs/engineering/app-testing.md`, "Sharing the machine").

There are no CI or nightly workflows: before merging, `just check` once,
and the scenarios and smoke checks the task touches once; every suite
(the full scenario set and every smoke check too) runs in the
coordinator's soak (`docs/engineering/testing.md`, "Where tests run").

The scenario runner runs each scenario in scratch homes; how to write and
run one is the `yori-scenario` crate's guide, and the app's own part is
`docs/engineering/scenarios.md`, "Running".

**One build.** Every recipe and test runs what `just check` built, so
straight after it `just scenarios` and `just app-smoke` compile nothing,
and after an edit only what changed. That holds only while every cargo
command asks for the same thing: select the whole workspace and pick with
`--bin`, `--test` or a nextest filter (`-E 'package(yori-app) & …'`),
never `-p` (it resolves features for that package alone and builds
everything it reaches again), and run the scenario runner through `just
scenario`, not `cargo run -p yori-app-scenarios`. A new dev-dependency
feature goes in `yori-app-scenarios`' `[dependencies]` too, so the
plain build matches the test build crate for crate
(`docs/engineering/testing.md`, "One build").

`cargo fmt --all` fixes formatting. The toolchain is pinned in
`rust-toolchain.toml`; cargo-deny, cargo-nextest and just, at the pinned
versions, come from
`cargo install --locked cargo-deny@0.20.2 cargo-nextest@0.9.151 just@1.45.0`.
sccache is recommended (`cargo install --locked sccache`): with it, every
cargo command compiles through it (`.cargo/config.toml`'s
`build.rustc-wrapper`; `YORI_SCCACHE=0` turns it off, and a
`RUSTC_WRAPPER` you set wins), so compiled dependencies are shared by
every worktree. It never shares this repository's own crates between
worktrees: sccache keys a Rust compile on the checkout's absolute path.
Don't set `CARGO_INCREMENTAL`, or any other `CARGO_*` variable, in a
recipe: sccache hashes them into every key, and every dependency then
misses. cargo-sweep is recommended too (`cargo install --locked
cargo-sweep@0.8.0`): `just check` first deletes the build files nothing
has read for two days (`just sweep`).

Don't run `just install` while developing: it installs the app into your
real places (its launcher in `~/.local/share` on Linux,
`~/Applications/Yori.app` on macOS) and asks your real app whether it
runs. To try it, point every place at scratch (the same command on Linux
and macOS):
`s=$(mktemp -d /tmp/yori-XXXX); YORI_HOME=$s/home YORI_APP_HOME=$s/app YORI_CONFIG_HOME=$s/cfg XDG_DATA_HOME=$s/data just install_dir=$s/bin apps_dir=$s/Applications install`.
An install with only some places moved, or with any of them at (or
inside, or linked to) a real default place, is refused before anything is
written, and says why: the app checks its own folders, and the `yori` it
installs its home and the install folder, both in one run. Start the scratch app with the same variables,
running the binary itself (`$s/bin/yori-app`, or
`$s/Applications/Yori.app/Contents/MacOS/yori-app`). When you're done,
quit it and stop the scratch daemon it started
(`YORI_HOME=$s/home yori stop`).

## Done means

Tests, the task's scenarios and the smoke checks it touches pass, once: a
test that passes only some runs is fixed, never repeated into passing
(`docs/engineering/testing.md`, "Where tests run"), `just check` is clean,
docs are updated, and the pull request says what changed for users and
lists the scenarios that prove it. A change to keys, layouts or input
methods also runs the manual cases of `docs/engineering/input-matrix.md`.
Commit messages: lowercase conventional commits, one line.

## Agent skills

### Issue tracker

Issues live in GitHub Issues (`yori-project/yori`, via `gh`); gates and
the roadmap still decide what gets built. See
`docs/agents/issue-tracker.md`.

### Triage labels

The five default labels: `needs-triage`, `needs-info`, `ready-for-agent`,
`ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: the glossary is `docs/product.md` (Vocabulary) and
decisions are `docs/decisions.md` (D-numbered). See
`docs/agents/domain.md`.
