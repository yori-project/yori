//! A run's apps: the display server they open their windows
//! on, started with the first, and who uses an app where (at most [`APPS`]
//! apps). Kept in the world as an extension, so the display ends with it:
//! stopped when it finishes, killed when it is dropped unfinished.

use crate::display::{APPS, Display};
use anyhow::{Result, bail};
use futures_util::future::BoxFuture;
use std::sync::Arc;
use yori_scenario::{Extension, Machine, World};

/// A run's display and its apps so far.
#[derive(Default)]
pub(crate) struct Apps {
    display: Option<Arc<Display>>,
    /// Who uses each app so far, and on which machine, in the order they
    /// were made.
    users: Vec<(String, String)>,
}

impl Extension for Apps {
    fn finish(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async {
            if let Some(display) = self.display.take() {
                display.stop().await;
            }
            Ok(())
        })
    }

    fn kill_now(&mut self) {
        if let Some(display) = &self.display {
            display.kill_now();
        }
    }
}

/// What a world shows of its apps.
pub trait RunDisplay {
    /// The display server's process id, while one runs.
    fn display_pid(&mut self) -> Option<u32>;
}

impl RunDisplay for World {
    fn display_pid(&mut self) -> Option<u32> {
        self.extension::<Apps>().display.as_ref().and_then(|display| display.pid())
    }
}

/// Adding an app person's app to a world.
pub(crate) trait AddsApps {
    /// Whether an app person called `name` may join at `at`: unless that
    /// person already uses the app there. The same person may be at the
    /// command line too, or use the app on another of their devices.
    fn may_add_app_person(&mut self, name: &str, at: &Machine) -> bool;

    /// A new app for `person` at `machine` (`crate::app`), on the run's
    /// display, which starts with the first.
    async fn add_app(
        &mut self,
        person: &str,
        machine: &Machine,
        window: Option<(f64, f64)>,
    ) -> Result<Arc<crate::app::App>>;
}

impl AddsApps for World {
    fn may_add_app_person(&mut self, name: &str, at: &Machine) -> bool {
        !self.extension::<Apps>().users.iter().any(|(user, machine)| user == name && machine == at.name())
    }

    async fn add_app(
        &mut self,
        person: &str,
        machine: &Machine,
        window: Option<(f64, f64)>,
    ) -> Result<Arc<crate::app::App>> {
        let tracker = self.tracker()?;
        let root = self.root().to_path_buf();
        let apps = self.extension::<Apps>();
        let count = apps.users.len();
        if count >= APPS {
            bail!("a run has at most {APPS} apps");
        }
        let display = match &apps.display {
            Some(display) => display.clone(),
            None => apps.display.insert(Arc::new(Display::start(&root, tracker.clone()).await?)).clone(),
        };
        let yori = yori_scenario::yori_binary().await?;
        let app = crate::app::App::new(person, machine, &root, &yori, count, window, display, tracker)?;
        apps.users.push((person.to_string(), machine.name().to_string()));
        Ok(Arc::new(app))
    }
}
