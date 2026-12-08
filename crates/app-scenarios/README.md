# yori-app-scenarios

Tests only: the app's end of the scenario harness, and
every scenario with app people, run by its own runner, `yori-app-scenario`.

The harness's core is `yori-scenario`: the world of a
run, process machines, protocol and command-line people, waits, reports and
the runner. The daemon's end holds the rest of
the scenarios, and nothing of it is reached from here. This crate adds what is the app's:

- **App people.** `w.person("alice").on(&laptop).app()` is Alice using the
  real app (`yori-app`) at the laptop, driven only through its automation
  socket with the client the app's smoke checks use (`crates/automation`).
  The core holds her app as a client of a kind an end adds
  (`yori_scenario::AddedClient`), so the steps every person takes (opening a
  session, typing, taking control, seeing a screen, pinning) go through the
  app for her; her own steps are extension traits on the core's `Person`
  (`AppSteps`, `TabSteps`, `ShareSteps`, …), brought in by this crate's
  prelude.
- **The run's display.** Apps open their windows on the run's own Xvfb on
  Linux (on the Mac, the logged-in display), at most three a run, kept in
  the world as an extension (`yori_scenario::Extension`), so it ends with the
  world and the watchdog guards it.
- **The app's build, and `yori`.** The runner builds `yori-app` with its
  `harness` feature from this workspace, or takes the one `YORI_APP_BIN`
  names. It builds no `yori`: it takes the one `YORI_BIN` names, else the
  latest joint release's for this system, fetched and checked with the
  release key (or the release `YORI_DAEMON_RELEASE` names;
  `yori-app-scenario fetch yori` prints its path). No run of it starts a
  relay, but `yori-app-scenario fetch yori-relay` fetches the relay
  program the same way (the latest release's, or the one
  `YORI_RELAY_RELEASE` names): `scripts/with-test-yori.sh --relay` sets
  `YORI_RELAY_BIN` to it when unset, for the smoke check that starts one.
  Before its runs it gives the run's release host, which every
  process of a run fetches releases from, what it serves: the release of
  a released `yori` (with its static Linux build when a scenario reaches
  a server), and the latest release for S-120, whose machines update to
  it, under a local `yori` too (so offline `YORI_DAEMON_RELEASE` must
  name a release in the cache). Each app is given `YORI_TEST_APP_RELEASE`, the run's `yori`'s
  version, which a harness build compares its machines with. Its hooks
  (`hooks()`) give its worlds nothing of the daemon's own files, which it
  knows nothing of, so its runs check what the daemon says: once a server
  is installed, that the server's daemon says the version of the build it
  was sent, on its Machines card
  (`sees_the_server_run_the_build_it_was_sent`). A test here that makes
  worlds gives them these hooks first (`tests/main.rs`'s `run_with`).
- **Its servers' build.** Under a released `yori`, a server gets its
  release's static Linux build, which `yori connect` fetches from the
  run's release host. Under a local one it comes only from
  `YORI_SERVER_BUILD`, which must say the version of the run's `yori`:
  the server step fails first, saying so, when it is unset or says
  another. `yori-app-scenario needs` prints `server` when the selected
  scenarios reach a server, Docker answers and `YORI_BIN` is local: set
  the variable then (a daemon checkout's `yori-scenario build server`
  makes the build).
- **One build.** Its manifest holds the One
  build lines for the app's crates (docs/engineering/testing.md, "One
  build").

What a person sees and does in the app, and what `state` says of it, is in
docs/engineering/scenarios.md, "App people"; this crate's scenarios' rows
are its "The app's scenarios" catalog.

## Running

```sh
just scenario list                      # its scenarios
just scenario run S-050                 # one id
just scenario needs S-095               # what its runs here need from the daemon's end: server
just scenario fetch yori-relay          # the relay the app's checks start with YORI_RELAY_BIN unset, its path
just app-actor                          # the harness's own app tests, on the Mac too
```

The runner's arguments and output are the core's, as `yori-scenario`'s
guide says.
Its own tests (`tests/`, one binary) check the actor itself, a killed run
leaving no app or display behind, what `needs` says, and the catalog; on the Mac an app's
window would open on your display, so `just check` skips the ones that
open one and `just app-actor` runs them.

## How to add a scenario

1. Find or add its row in docs/engineering/scenarios.md, "The app's
   scenarios": its id, story, client kinds (`app`, with `cli` or
   `protocol` for the other people in it) and milestone.
2. Write it in `scenarios/`, in the file of its area, as an async function
   with `#[scenario(id = "S-…", tags = ["app", …])]`, its story as the doc
   comment, the row's words. The file starts `use crate::prelude::*;`, which
   brings the core's prelude and the app people's steps. A scenario without
   app people is the daemon's end's:
   one without the `app` tag here fails the catalog test.
3. List its static (the function's name in upper case) in
   `scenarios/mod.rs`'s `all()`; one not listed is dead code, which `just
   check` refuses.
4. A step the app people don't have yet goes in `src/person/`, in the
   extension trait of its area, reading what the app's `state` says; a
   new area gets a trait of its own, re-exported in `src/person.rs`.
5. See it fail, then pass: `just scenario run S-…`. `cargo test` checks
   it against its catalog row (`tests/catalog.rs`).
