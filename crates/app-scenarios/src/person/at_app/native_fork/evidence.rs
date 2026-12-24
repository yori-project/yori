use super::super::{AppSteps as _, TheirApp as _};
use anyhow::Result;
use std::path::Path;
use yori_scenario::Person;

pub(crate) async fn retain(person: &Person, folder: &Path) -> Result<()> {
    std::fs::create_dir(folder)?;
    person.takes_a_shot(&folder.join("native-forks.png"), None).await?;
    person
        .step(format!("retains the final screenshot and public app state in {}", folder.display()), async {
            let state = person.app()?.state().await?;
            let file =
                std::fs::OpenOptions::new().write(true).create_new(true).open(folder.join("final-state.json"))?;
            serde_json::to_writer_pretty(file, &state)?;
            Ok(())
        })
        .await
}
