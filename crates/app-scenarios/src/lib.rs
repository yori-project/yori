//! The app's end of the scenario harness: app people, who use the real app at a
//! machine through its automation socket on the run's own display server, and
//! every scenario with app people, run by `yori-app-scenario`. Everything else
//! (the world, machines, protocol and CLI people, the runner) is the core's,
//! `yori-scenario`.
//!
//! An app person is a core `Person` whose client is the app
//! ([`yori_scenario::AddedClient`]); their own steps are extension traits on
//! `Person`, and the display and the count of apps are the world's
//! extension ([`yori_scenario::Extension`]).

#![warn(missing_docs)]

mod app;
mod app_binary;
mod apps;
mod display;
mod end;
mod font_publisher;
mod older_app;
mod person;
mod prompted_agent;
mod releases;
mod usage_collector;

#[path = "../scenarios/mod.rs"]
mod scenarios;

pub use app_binary::{YORI_APP_BIN, app_binary};
pub use apps::RunDisplay;
pub use end::{end, hooks};
pub use font_publisher::FontPublisher;
pub use person::*;
pub use prompted_agent::{PROMPTED_AGENT, has_the_prompted_agent};
pub use releases::{UsageFactsTold, release_before_usage_ids};
pub use usage_collector::{Answer, Request, UsageCollector};
use yori_scenario::{Scenario, Waiting};

/// Every scenario with app people, in catalog order.
pub fn all() -> Vec<&'static Scenario> {
    yori_scenario::runner::in_catalog_order(scenarios::all())
}

/// The roadmap's tasks that aren't built yet and that a scenario here may
/// wait for, each with what it builds ([`Waiting::unbuilt`]). None now:
/// every task of part 2 is built.
pub const UNBUILT: &[(&str, &str)] = &[];

/// The only scenarios here that may end as pending, each with the tasks
/// its story needs ([`Waiting::may_pend`]). None now: every story of part
/// 2 runs.
pub const MAY_PEND: &[(&str, &[&str])] = &[];

/// Which scenarios here may wait for a later task, as this end's catalog
/// gives them to its worlds and its catalog check.
pub const WAITING: Waiting = Waiting { unbuilt: UNBUILT, may_pend: MAY_PEND };

/// What a scenario file of the app's end needs: `use crate::prelude::*;`,
/// the core's prelude with the app people's steps.
pub mod prelude {
    pub use crate::RunDisplay;
    pub use crate::font_publisher::FontPublisher;
    pub use crate::person::*;
    pub use crate::prompted_agent::{PROMPTED_AGENT, has_the_prompted_agent};
    pub use crate::releases::{UsageFactsTold, release_before_usage_ids};
    pub use crate::usage_collector::{Answer, Request, UsageCollector};
    pub use yori_scenario::prelude::*;
}
