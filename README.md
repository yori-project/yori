# Yori

Yori runs terminals that keep going on every machine you own, and lets
people work in them together. Close the app and the programs keep
running. Open it on another machine and everything is where you left it.
Share a session and others join it live: one person drives each terminal,
everyone else watches, and control is handed over explicitly.

This repository is the **desktop app**, `yori-app`: the window, the
sidebar, tabs and split panes, terminals drawn in full (colours, styles,
wide characters and emoji), sharing and presence, and the agent catalog.
The app is a view. Each machine's daemon owns its terminals and who may
see them, so quitting the app leaves every terminal running. The daemon
with its command line, `yori`, and the relay are built in repositories of
their own, `yori-daemon` and `yori-relay`.

## What it ships

The app, in each release of Yori: [releases](docs/engineering/releases.md)
says which files hold it. It is built on crates the daemon's repository
publishes on crates.io: `yori-client`, its only way to a daemon,
`yori-proto` and `yori-vt`, the terminal core, whose build fetches
Ghostty's source and the pinned Zig itself.

## Running it

On Linux it needs a display (X11 or Wayland) and Vulkan (on a machine
without a GPU, Mesa's software Vulkan, `mesa-vulkan-drivers`). Its fonts,
JetBrains Mono, Manrope and IBM Plex Sans, are built in; characters they
lack come from the fonts installed (for CJK and colour emoji, say
`fonts-noto-cjk fonts-noto-color-emoji`).

It starts the daemon of `YORI_HOME` if none runs, finding `yori` in
`YORI_BIN`, then `~/.local/bin`, then the login shell's `PATH`. It keeps
its own state in `YORI_APP_HOME` and its settings in `YORI_CONFIG_HOME`.
To try a build without touching your real terminals, point all three at
a scratch folder:

```sh
s=$(mktemp -d /tmp/yori-XXXX)
YORI_HOME=$s/home YORI_APP_HOME=$s/app YORI_CONFIG_HOME=$s/cfg cargo run --bin yori-app
```

`just install` installs it for real: on macOS as `~/Applications/Yori.app`,
on Linux as `~/.local/bin/yori-app` with a launcher and its icon in
`~/.local/share`, so it opens from the desktop's app list. A running app
is never stopped: it keeps the build it started with until you quit and
reopen it, with every tab and pane back.

## Building and checking

The Rust toolchain is pinned (`rust-toolchain.toml`), and rustup fetches
it. You also need just, cargo-deny and cargo-nextest at their pinned
versions:
`cargo install --locked cargo-deny@0.20.2 cargo-nextest@0.9.151 just@1.45.0`.
sccache and cargo-sweep are recommended (`cargo install --locked sccache
cargo-sweep@0.8.0`).

```sh
just build          # debug build
just test           # unit and integration tests
just quick          # while working: fmt, clippy and tests for the crates changed since main
just check          # once before merging: fmt check, clippy, tests, cargo deny, what each crate may reach
just scenarios      # every scenario with app people, in scratch homes
just app-smoke      # the app's smoke checks on a display server of their own (`just app-smoke both`: X11 and Wayland)
```

`just` alone lists every recipe. The scenarios and smoke checks run the
app against a daemon as people do: the `yori` that `YORI_BIN` names, else
the latest release that has the daemon's part, its version in every
report. What runs when, and how tests share the machine, is
[testing](docs/engineering/testing.md); the app's own are
[testing the app](docs/engineering/app-testing.md) and
[its scenarios](docs/engineering/scenarios.md).

## Docs

[docs/README.md](docs/README.md) maps them: what Yori is and its
vocabulary, the app's requirements, the app itself, its architecture,
agents in the app, the roadmap, the decisions, and the engineering
standards. Agents start with [AGENTS.md](AGENTS.md). The project's
contributing guide and security policy are shown on every one of its
repositories: report a security problem privately, never in an issue.

## Licence

`MIT OR Apache-2.0`, at your choice: [LICENSE-MIT](LICENSE-MIT) and
[LICENSE-APACHE](LICENSE-APACHE). What a build ships of others' work
(libghostty-vt and the fonts) is in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
