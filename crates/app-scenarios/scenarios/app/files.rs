//! Files on another machine, opened from the app.

use crate::prelude::*;

/// S-055: files on another machine: tree, viewer, binary, cut, read again.
#[scenario(id = "S-055", tags = ["app", "network"])]
async fn files_on_another_machine(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let build = w.machine("build").await?;
    w.pairs(&laptop, &build).await?;
    let bob = w.person("bob").owner_on(&build).await?;
    // A big file is past what a write takes (8 MiB): made by a command.
    let made = bob.runs(&build, &["/bin/sh", "-c", "mkdir -p src && yes line | head -n 2000000 > src/big.log"]).await?;
    bob.sees_it_exit_with(&made, 0).await?;
    bob.writes_file(&build, "src/main.rs", b"fn main() {\n    println!(\"hi\");\n}\n").await?;
    bob.writes_file(&build, "src/logo.bin", &[0, 159, 146, 150, 0, 1, 2]).await?;

    // She opens build's folders in the sidebar: its home, then src.
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&build, MachineState::Direct).await?;
    // Shown, its home is listed at once: no "~ (all folders)" to open. Listed
    // by build's daemon: its rows come once it answers.
    alice.clicks("Show folders on build").await?;
    alice.sees_button("Folder src on build").await?;
    alice.clicks("Folder src on build").await?;
    alice.sees_button("File main.rs on build").await?;
    // A source file, in a viewer tab: highlighted and editable.
    alice.clicks("File main.rs on build").await?;
    alice
        .sees_that("sees main.rs highlighted and editable", |s| {
            s["viewer"]["path"] == "src/main.rs"
                && s["viewer"]["read_only"] == false
                && s["viewer"]["highlighted"] == true
                && s["viewer"]["rows"].as_array().is_some_and(|r| r.iter().any(|r| r == "fn main() {"))
        })
        .await?;
    // A binary file is said to be one (read-only), and a big one cut and read-only.
    alice.opens_file(&build, "src/logo.bin").await?;
    alice.sees_that("is told logo.bin is binary", |s| read_only_flag(s, "binary")).await?;
    alice.opens_file(&build, "src/big.log").await?;
    alice.sees_that("is told big.log was cut", |s| read_only_flag(s, "cut")).await?;
    // A file she changes in a terminal there is read again when she
    // comes back to its tab.
    let t = bob.start(&build, "edit", Program::Shell).await?;
    bob.attach(&t).await?;
    bob.types(&t, "cd && echo '// changed' >> src/main.rs && echo appended-$((40+2))\r").await?;
    bob.sees(&t, "appended-42").await?;
    alice.opens_file(&build, "src/main.rs").await?;
    alice
        .sees_that("sees main.rs read again", |s| {
            s["viewer"]["path"] == "src/main.rs"
                && s["viewer"]["rows"].as_array().is_some_and(|r| r.iter().any(|r| r == "// changed"))
        })
        .await?;
    Ok(())
}

fn read_only_flag(s: &serde_json::Value, flag: &str) -> bool {
    s["viewer"][flag] == true && s["viewer"]["read_only"] == true
}
