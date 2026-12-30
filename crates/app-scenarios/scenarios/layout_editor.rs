//! Build an agent viewer by pressing the controls in the Settings tab.
use crate::prelude::*;
use anyhow::{Context, ensure};
use yori_app::model::{blocks::LookNumbers, layouts};

const NAME: &str = "watch";

/// S-248: build Agents from Yori in Settings, undo an edit and check the saved file and tree.
#[scenario(id = "S-248", tags = ["app"])]
async fn build_agents(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let alice = w.person("alice").on(&laptop).sized(1280, 900).app().await?;
    open_yori(&alice).await?;
    duplicate_yori(&alice).await?;
    build_row(&alice).await?;
    verify_agents(&alice.layout_text(NAME)?)
}

async fn open_yori(alice: &Person) -> Result<()> {
    alice.leaves_the_usage_setting(UsageSetting::Off).await?;
    alice.opens_app().await?;
    alice.sees_panes(1).await?;
    alice.sees_window_layout("yori").await
}

async fn duplicate_yori(alice: &Person) -> Result<()> {
    alice.does("settings.open", &[]).await?;
    alice.clicks("Settings: Layouts").await?;
    alice.clicks("Duplicate to edit").await?;
    alice.types_in_jump(NAME).await?;
    alice.presses("enter").await?;
    alice.sees_window_layout(NAME).await?;
    alice.sees_button("Back to Settings").await?;
    ensure!(alice.layout_text(NAME)? == layouts::YORIS_FILE);
    Ok(())
}

async fn build_row(alice: &Person) -> Result<()> {
    select(alice, "Block: sidebar").await?;
    edit(alice, "Remove block").await?;
    select(alice, "Block: window").await?;
    add_after(alice, "Add agents").await?;
    add_after(alice, "Add terminal").await?;
    configure_agents(alice).await?;
    finish_over_window(alice).await
}

async fn select(alice: &Person, selection: &str) -> Result<()> {
    press(alice, "All blocks").await?;
    press(alice, selection).await
}

async fn add_after(alice: &Person, block: &str) -> Result<()> {
    press(alice, "Add block").await?;
    edit(alice, block).await
}

async fn configure_agents(alice: &Person) -> Result<()> {
    select(alice, "Block: agents").await?;
    edit(alice, "Increase size").await?;
    edit(alice, "Increase size").await?;
    edit(alice, "Right").await?;
    let before = alice.layout_text(NAME)?;
    edit(alice, "All agents").await?;
    edit(alice, "Undo").await?;
    ensure!(alice.layout_text(NAME)? == before, "Undo did not restore the previous bytes");
    edit(alice, "All agents").await
}

async fn finish_over_window(alice: &Person) -> Result<()> {
    remove_original_window(alice).await?;
    alice.sees_button("Done").await?;
    alice.sees_drawn_line("No panes in this layout").await?;
    undo_window_removal(alice).await?;
    remove_original_window(alice).await?;
    alice.sees_button("Done").await?;
    alice.clicks("Done").await?;
    alice.sees_no_button_like("Done").await?;
    alice.sees_no_button_like("Undo").await
}

async fn undo_window_removal(alice: &Person) -> Result<()> {
    alice.sees_button("Undo").await?;
    alice.clicks("Undo").await?;
    alice.sees_button("Back to Settings").await?;
    alice.sees_no_button_like("Done").await
}

async fn remove_original_window(alice: &Person) -> Result<()> {
    select(alice, "Block: window").await?;
    press(alice, "Remove block").await?;
    alice
        .sees_that("only agents and the picked terminal remain", |s| {
            let blocks = &s["blocks"];
            blocks.as_array().is_some_and(|b| b.len() == 3)
                && blocks[1]["id"] == "agents"
                && blocks[2]["id"] == "picked"
        })
        .await
}

fn verify_agents(text: &str) -> Result<()> {
    let schema = serde_json::from_str(include_str!("../../app/layouts/layout-schema-1.json"))?;
    let file = serde_json::from_str(text)?;
    ensure!(jsonschema::draft7::new(&schema)?.is_valid(&file), "outside schema: {text}");
    let tree =
        |text: &str| layouts::read(text).map(|l| l.tree(&LookNumbers::default())).map_err(|e| anyhow::anyhow!("{e:?}"));
    let agents = layouts::shipped("agents").context("shipped Agents")?.1;
    ensure!(tree(text)? == tree(agents)?, "different tree from Agents in {text}");
    Ok(())
}

async fn press(alice: &Person, label: &str) -> Result<()> {
    alice.scrolls_to(label).await?;
    alice.clicks(label).await
}

async fn edit(alice: &Person, label: &str) -> Result<()> {
    let previous = alice.layout_text(NAME)?;
    press(alice, label).await?;
    alice.sees_button("Undo").await?;
    ensure!(alice.layout_text(NAME)? != previous, "{label} did not change the layout");
    Ok(())
}
