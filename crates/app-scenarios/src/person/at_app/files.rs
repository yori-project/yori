//! Opening a machine's file in a viewer tab, and asking to where that is
//! refused.

use crate::person::at_app::AppSteps as _;
use crate::person::at_app::TheirApp as _;
use anyhow::Result;
use yori_scenario::Machine;
use yori_scenario::Person;

/// An app person opening a machine's file in a viewer tab.
pub trait AppFileSteps {
    /// Open `path` (relative to its home) of `machine` in a viewer tab
    /// (`file.open`; `viewer`).
    fn opens_file(&self, machine: &Machine, path: &str) -> impl Future<Output = Result<()>> + Send;

    /// Ask to open `path` of `machine` in a viewer tab, without expecting it
    /// to open (a machine they aren't an Owner of): what the app said is
    /// its `message`, for `sees_message`.
    fn tries_to_open_file(&self, machine: &Machine, path: &str) -> impl Future<Output = Result<()>> + Send;
}

impl AppFileSteps for Person {
    async fn opens_file(&self, machine: &Machine, path: &str) -> Result<()> {
        self.does("file.open", &[machine.name(), path]).await
    }

    async fn tries_to_open_file(&self, machine: &Machine, path: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("tries to open {path} on {}", machine.name()), async {
            // Refused is what's expected; the step checks nothing itself.
            let _ = app.run("file.open", &[machine.name(), path]).await;
            Ok(())
        })
        .await
    }
}
