use crate::person::native_fork;
use crate::prelude::*;
use anyhow::ensure;
use std::path::Path;

#[cfg(test)]
#[path = "fixture/arguments.rs"]
mod fixture_arguments;
mod fixtures;

struct NativeCase {
    command: &'static str,
    catalog_id: &'static str,
}

struct NativeSource {
    terminal: Terminal,
    ids: (u64, u64),
    pane: native_fork::NativePane,
    proof: fixtures::Proof,
}

#[doc = "S-182: the actual Fork conversation menu starts native Codex and Claude stand-ins from exact saved IDs in new private tabs, in the same folder, while both originals stay responsive."]
#[scenario(id = "S-182", tags = ["app", "protocol"])]
async fn the_fork_menu_starts_native_children_and_keeps_the_sources(world: &mut World) -> Result<()> {
    ensure!(cfg!(target_os = "linux"), "this native app fixture requires Linux; no Mac window is opened");
    let shell = fixtures::compile(world).await?;
    let machine = world.machine("studio").shell(&shell).await?;
    fixtures::install(&machine, &shell)?;
    let (alice, observer) = observers(world, &machine).await?;
    for case in [
        NativeCase { command: "codex", catalog_id: "codex" },
        NativeCase { command: "claude", catalog_id: "claude-code" },
    ] {
        fixtures::preflight(&machine, &shell)?;
        native_case(&alice, &observer, &machine, &case).await?;
    }
    native_fork::evidence::retain(&alice, &shell.with_file_name("evidence")).await
}

async fn observers(world: &mut World, machine: &Machine) -> Result<(Person, Person)> {
    let observer = world.person("observer").owner_on(machine).await?;
    let alice = world.person("alice").on(machine).app().await?;
    alice.opens_app().await?;
    Ok((alice, observer))
}

async fn native_case(alice: &Person, observer: &Person, machine: &Machine, case: &NativeCase) -> Result<()> {
    let source = start_source(alice, observer, machine, case).await?;
    alice.right_clicks_the_pane_of(&source.terminal, false).await?;
    alice.picks_from_the_pane_menu("Fork conversation").await?;
    let child = native_fork::child(alice, &source.pane, case.catalog_id).await?;
    fixtures::check_pair(machine, case.command, &source.proof)?;
    native_fork::ping(alice, &child, "child").await?;
    native_fork::ping(alice, &source.pane, "source").await?;
    native_fork::unchanged(alice, &source.pane, &child).await?;
    ensure!(observer.ids_of(&source.terminal).await? == source.ids, "source IDs changed after forking");
    fixtures::check_pair(machine, case.command, &source.proof)
}

async fn start_source(alice: &Person, observer: &Person, machine: &Machine, case: &NativeCase) -> Result<NativeSource> {
    let session = format!("{}-source", case.command);
    let expected_folder = fixtures::source_folder(machine, &session)?;
    let terminal = observer.start(machine, &session, Program::Default).await?;
    let (session_id, terminal_id) = observer.ids_of(&terminal).await?;
    alice.opens_session(&terminal).await?;
    alice.sees(&terminal, "fixture shell ready").await?;
    alice.types(&terminal, &format!("source {}\r", case.command)).await?;
    let source = native_fork::source(alice, case.catalog_id, terminal_id, machine.name()).await?;
    ensure!(source.session == yori_proto::id_address(session_id), "source session identity changed");
    let proof = fixtures::source_proof(machine, case.command, Path::new(&source.folder), &expected_folder)?;
    Ok(NativeSource { terminal, ids: (session_id, terminal_id), pane: source, proof })
}
