//! Quick actions: what a person has the app do with one press, kept in
//! `actions.toml` and placed where they want it.

use crate::prelude::*;

/// Alice, in her app on `laptop`.
async fn alice_at_her_app(w: &mut World) -> Result<(Machine, Person)> {
    let laptop = w.machine("laptop").await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    Ok((laptop, alice))
}

/// S-195: quick actions written by hand in the file show at once; one bad entry costs only itself, a broken file changes nothing, and the file is never written unasked.
#[scenario(id = "S-195", tags = ["app"])]
async fn quick_actions_written_by_hand_show_at_once_and_a_bad_file_costs_nothing(w: &mut World) -> Result<()> {
    let (_laptop, alice) = alice_at_her_app(w).await?;
    let defaults = ["builtin:open-editor", "builtin:new-terminal", "builtin:favourite-agent"];
    alice.sees_quick_actions(&[]).await?;
    alice.sees_placed("pin", &defaults).await?;

    let checks = "# Mine.\n[[action]]\nid = \"checks\"\nlabel = \"Run checks\"\nkind = \"snippet\"\nsnippet = \"s\"\n";
    let lists = "\n[surfaces]\nnew_tab_menu = [\"checks\"]\n\n[surfaces.sidebar]\npin = [\"checks\", \"builtin:new-terminal\"]\n";
    alice.leaves_in_the_actions_file(&format!("{checks}{lists}")).await?;
    alice.sees_quick_actions(&["Run checks"]).await?;
    alice.sees_placed("new_tab_menu", &["checks"]).await?;
    alice.sees_placed("pin", &["checks", "builtin:new-terminal"]).await?;
    alice.sees_placed("file", &["builtin:copy-path"]).await?;

    // An entry from a newer version is said with its line, and stays there.
    let newer = "\n[[action]]\nid = \"later\"\nlabel = \"Later\"\nkind = \"hologram\"\n";
    let file = format!("{checks}{newer}{lists}");
    alice.leaves_in_the_actions_file(&file).await?;
    alice.sees_the_problem("actions.toml line 11").await?;
    alice.sees_quick_actions(&["Run checks"]).await?;

    alice.leaves_in_the_actions_file(&format!("{file}\n[[action]\n")).await?;
    alice.sees_the_problem("actions.toml line 19").await?;
    alice.sees_quick_actions(&["Run checks"]).await?;
    alice.sees_placed("pin", &["checks", "builtin:new-terminal"]).await?;

    // Put right, it is read again, comments and all left as they were.
    let mended = file.replace("Run checks", "Run every check");
    alice.leaves_in_the_actions_file(&mended).await?;
    alice.sees_quick_actions(&["Run every check"]).await?;
    anyhow::ensure!(alice.actions_file()? == mended, "reading the quick actions wrote their file");
    Ok(())
}
