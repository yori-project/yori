//! Program icons for running tools.

use crate::prelude::*;
use serde_json::Value;

/// S-132: running tools show their packaged marks in the pane bar, tab strip
/// and sidebar: `node` shows Node, `python3` running a `.py` script shows
/// Python, `python3` running a `.ts` script shows TypeScript, none appears in
/// Your Agents, and returning to the shell restores `>_`.
#[scenario(id = "S-132", tags = ["app"])]
async fn running_tools_show_their_packaged_marks_in_pane_bar_tabs_and_sidebar(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let (ben, work) = setup_stand_in_tools(w, &laptop).await?;
    let alice = open_app_on(w, &laptop, &work).await?;

    sees_tool_mark(&alice, None).await?;
    run_and_check(&ben, &alice, &work, ToolCase { cmd: "node 30", marker: None, expected: "node" }).await?;
    run_and_check(
        &ben,
        &alice,
        &work,
        ToolCase { cmd: "python3 \"$HOME/proj/app.py\"", marker: Some("running-py"), expected: "python" },
    )
    .await?;
    run_and_check(
        &ben,
        &alice,
        &work,
        ToolCase { cmd: "python3 \"$HOME/proj/app.ts\"", marker: Some("running-ts"), expected: "typescript" },
    )
    .await
}

struct ToolCase {
    cmd: &'static str,
    marker: Option<&'static str>,
    expected: &'static str,
}

/// Start a shell on `laptop` with two tiny Python scripts (`app.py`,
/// `app.ts`). Its `node` is the machine's stand-in for Node.js, first on
/// its `PATH`, so the scenario runs without Node.js installed on the host.
async fn setup_stand_in_tools(w: &mut World, laptop: &Machine) -> Result<(Person, Terminal)> {
    let ben = w.person("ben").owner_on(laptop).await?;
    let work = ben.start(laptop, "work", Program::Shell).await?;
    ben.attach(&work).await?;
    ben.types(
        &work,
        "mkdir -p \"$HOME/proj\" && \
         printf 'import time\\nprint(\"running-py\", flush=True)\\ntime.sleep(30)\\n' > \"$HOME/proj/app.py\" && \
         printf 'import time\\nprint(\"running-ts\", flush=True)\\ntime.sleep(30)\\n' > \"$HOME/proj/app.ts\" && \
         echo ready-tools\r",
    )
    .await?;
    ben.sees(&work, "ready-tools").await?;
    Ok((ben, work))
}

async fn open_app_on(w: &mut World, laptop: &Machine, work: &Terminal) -> Result<Person> {
    let alice = w.person("alice").on(laptop).app().await?;
    alice.opens_app().await?;
    alice.opens_session(work).await?;
    alice.goes_to_the_pane_of(work).await?;
    Ok(alice)
}

async fn run_and_check(ben: &Person, alice: &Person, work: &Terminal, case: ToolCase) -> Result<()> {
    ben.types(work, &format!("{}\r", case.cmd)).await?;
    if let Some(marker) = case.marker {
        ben.sees(work, marker).await?;
    }
    sees_tool_mark(alice, Some(case.expected)).await?;
    ben.types(work, "\x03").await?;
    sees_tool_mark(alice, None).await
}

/// Wait until Alice's app shows `expected` (or `>_` when `None`) in the pane
/// bar, the tab strip and the sidebar terminal row, and never lists a tool in
/// Your Agents.
async fn sees_tool_mark(alice: &Person, expected: Option<&'static str>) -> Result<()> {
    let what = match expected {
        Some(id) => format!("sees {id} in pane bar, tab and sidebar (and not in Your Agents)"),
        None => "sees >_ in pane bar, tab and sidebar".into(),
    };
    alice
        .sees_that(&what, move |s| {
            let no_agents = s["sidebar"]["agents"].as_array().is_some_and(Vec::is_empty);
            no_agents && pane_matches(s, expected) && tab_matches(s, expected) && sidebar_matches(s, expected)
        })
        .await
}

fn pane_matches(s: &Value, expected: Option<&str>) -> bool {
    s["panes"].as_array().is_some_and(|panes| {
        panes.iter().any(|p| {
            p["focused"] == true
                && match expected {
                    Some(id) => {
                        p["program"] == id
                            && p["bar"]["icon"]["kind"] == "mark"
                            && p["bar"]["icon"]["program"] == id
                            && p["bar"]["icon"]["svg"].is_string()
                    }
                    None => p["program"].is_null() && p["bar"]["icon"]["kind"] == "terminal",
                }
        })
    })
}

fn tab_matches(s: &Value, expected: Option<&str>) -> bool {
    let focused_tab = s["tabs"].as_array().and_then(|tabs| tabs.iter().find(|t| t["shown"] == true));
    let Some(tab) = focused_tab else { return false };
    let focus_pane = tab["focus"].as_str();
    tab["kind"] == "terminals"
        && s["panes"].as_array().is_some_and(|panes| {
            panes.iter().any(|p| {
                p["id"].as_str() == focus_pane
                    && match expected {
                        Some(id) => p["program"] == id,
                        None => p["program"].is_null(),
                    }
            })
        })
}

fn sidebar_matches(s: &Value, expected: Option<&str>) -> bool {
    let eq = |v: &Value| match expected {
        Some(id) => *v == id,
        None => v.is_null(),
    };
    s["sidebar"]["sessions"].as_array().is_some_and(|sessions| {
        sessions.iter().any(|sess| {
            sess["name"] == "work"
                && eq(&sess["mark"])
                && sess["terminals"].as_array().is_some_and(|terms| terms.iter().any(|t| eq(&t["mark"])))
        })
    })
}
