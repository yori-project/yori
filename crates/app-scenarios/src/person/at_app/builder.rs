//! Making an app person: their app at the machine they are at, not yet
//! open, on the run's display, in a window of the default size or one they
//! ask for.

use super::as_added::AppClient;
use crate::apps::AddsApps as _;
use anyhow::{Result, bail};
use std::sync::Arc;
use yori_scenario::{Machine, Person, PersonBuilder};

/// A person who uses the app: `w.person("alice").on(&laptop).app()`.
pub trait AppPersonBuilder<'w> {
    /// They use the real app (`yori-app`) at the machine they're at
    /// (`on`): its `YORI_HOME` is that machine's home, so it is that
    /// machine's app, with its key and the machines it dials. It isn't
    /// open yet: [`AppSteps::opens_app`](super::AppSteps::opens_app) opens
    /// it. At most three app people in a run. The same
    /// person may be at the command line too, or use the app on another of
    /// their devices (`w.person("alice").on(&desktop).app()` after her
    /// laptop's): each is a person of that name.
    fn app(self) -> impl Future<Output = Result<Person>> + Send;

    /// Their app's window is `width` × `height` logical pixels (at most
    /// 1280 × 900) instead of the default 960 × 640, for a story whose
    /// splits need the room: `w.person("alice").on(&laptop).sized(1280, 900).app()`.
    fn sized(self, width: u32, height: u32) -> SizedAppPersonBuilder<'w>;
}

impl<'w> AppPersonBuilder<'w> for PersonBuilder<'w> {
    async fn app(self) -> Result<Person> {
        SizedAppPersonBuilder { builder: self, window: None }.app().await
    }

    fn sized(self, width: u32, height: u32) -> SizedAppPersonBuilder<'w> {
        SizedAppPersonBuilder { builder: self, window: Some((f64::from(width), f64::from(height))) }
    }
}

/// An app person whose window has the size they asked for
/// ([`AppPersonBuilder::sized`]).
pub struct SizedAppPersonBuilder<'w> {
    builder: PersonBuilder<'w>,
    window: Option<(f64, f64)>,
}

impl SizedAppPersonBuilder<'_> {
    /// They use the real app, in a window of the size asked for
    /// ([`AppPersonBuilder::app`]).
    pub async fn app(self) -> Result<Person> {
        let SizedAppPersonBuilder { builder, window } = self;
        let parts = builder.into_parts();
        let (world, name, cli, at) = (parts.world, parts.name, parts.cli, parts.at);
        let steps = world.steps();
        let what = match &at {
            Some(at) => format!("uses the app on {}", at.name()),
            None => "uses the app".to_string(),
        };
        let mut checked = || -> Result<Machine> {
            let Some(at) = at.clone() else {
                bail!("say where {name} is first: `.on(&laptop).app()`");
            };
            if !Person::is_valid_name(&name) {
                bail!("a person's name is lower case letters, not {name:?}");
            }
            if cli {
                bail!("{name} is at the command line (`.cli()`) or in the app (`.app()`), not both");
            }
            if !world.may_add_app_person(&name, &at) {
                bail!("{name} already uses the app on {}", at.name());
            }
            Ok(at)
        };
        let at = checked();
        let at = steps.record(&name, what.clone(), async { at }).await?;
        let app = world.add_app(&name, &at, window).await;
        let app = steps
            .record(&name, format!("has a place for the app's window on the run's display ({what})"), async { app })
            .await?;
        Person::with_added(world, &name, &at, Arc::new(AppClient(app)))
    }
}
