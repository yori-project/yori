//! The end `yori-app-scenario` runs: every scenario with app people; the
//! app built here, or the build `YORI_APP_BIN` names; `yori` as `YORI_BIN`
//! names it, else a release's, fetched ([`crate::releases`]); and the relay
//! program, `yori-relay`, which no run here starts but its recipes fetch
//! for the app's checks that start one ([`relay`]). It knows
//! nothing of the daemon's files, so its worlds' hooks give none
//! ([`hooks`]): they check what the daemon says. A released `yori` sends a
//! server its release's static Linux build, which the run's release host
//! serves; a local one sends only the one `YORI_SERVER_BUILD` names, which
//! must say its version. This end makes no such build: `needs` says
//! `server` when its runs here would give a server one, for the variable
//! to be set then (the daemon's end's `yori-scenario build server` makes
//! the build).

use crate::app_binary::{YORI_APP_BIN, app_needed, build_app, use_app};
use crate::releases::{daemon_release, runs_a_local_yori, serve_the_runs_releases};
use yori_scenario::runner::programs::{Origin, Program};
use yori_scenario::runner::{End, Need, Release};
use yori_scenario::{EndHooks, server_build_wanted};

/// What this end's runner calls itself, and the end its hooks are.
const RUNNER: &str = "yori-app-scenario";

/// The end `yori-app-scenario` runs.
pub fn end() -> End {
    let yori = Program::yori(Origin::Released(daemon_release()));
    let app = Program {
        name: "yori-app",
        named_by: YORI_APP_BIN,
        needed: app_needed,
        origin: Origin::Built(build_app),
        used: use_app,
    };
    End {
        name: RUNNER,
        catalog: crate::all,
        programs: vec![yori, app, relay()],
        before_runs: serve_the_runs_releases,
        hooks: hooks(),
        needs: vec![Need { name: "server", needed: |scenarios| runs_a_local_yori() && server_build_wanted(scenarios) }],
        builds: Vec::new(),
    }
}

/// The relay program, `yori-relay`, as a release's ([`Release::relay`]):
/// no scenario of this end starts it, so no run has it ready, but
/// `yori-app-scenario fetch yori-relay` fetches it for the recipes whose
/// checks start a relay when `YORI_RELAY_BIN` names none.
fn relay() -> Program {
    Program {
        name: "yori-relay",
        named_by: "YORI_RELAY_BIN",
        needed: |_| false,
        origin: Origin::Released(Release::relay()),
        used: |_| {},
    }
}

/// The app's end's hooks into every world: none of the daemon's files, no
/// shared build and no server build of its own, and which of its scenarios
/// may wait ([`crate::WAITING`]). The runner gives them to its worlds; a
/// test that makes worlds of its own gives them with
/// `yori_scenario::use_end_hooks`.
pub fn hooks() -> EndHooks {
    EndHooks { waiting: crate::WAITING, ..EndHooks::none(RUNNER) }
}
