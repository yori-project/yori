//! The agents view: every agent of every machine in one list, most urgent
//! first, with the reading of its rows from the app's state.

use crate::prelude::*;

/// S-073: the Agents view and notifications: every agent most urgent first, its buttons and filters; a notification when one needs you or finishes while you can't see it; `yori agents` lists the same.
// Alice's app on her laptop, which owns studio, and has `build` on Mia's mia-box
// shared with it (as `laptop`, an editor). On the laptop her agent
// finishes a turn she hasn't seen, and a program outside the test catalog
// reports from a shell; on studio, Kai (an editor of `api` from kai-box)
// starts his own agent there, drives it, and it asks permission; on
// mia-box, Mia's agent is idle. The Agents view, opened with
// `agents.view`, lists them most urgent first: Kai's needing her (it says
// he drives, and offers Take: she owns studio), hers finished (Review),
// the reporter working with our generic mark (Open), Mia's idle (Open).
// By machine, this machine first, then studio, then mia-box; "Mine only"
// hides Kai's and Mia's. Her `yori agents --all --json` at the laptop
// lists the same rows in the same order, and `--mine` her two.
#[scenario(id = "S-073", tags = ["app", "network", "cli"])]
async fn the_agents_view_lists_every_agent_most_urgent_first(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    let kai_box = w.machine("kai-box").await?;
    let mia_box = w.machine("mia-box").await?;
    w.pairs(&laptop, &studio).await?;

    // Mia's session on mia-box, shared with the laptop's home.
    let mia = w.person("mia").owner_on(&mia_box).await?;
    let build = mia.start(&mia_box, "build", Program::ReportingAgent).await?;
    mia.attach(&build).await?;
    mia.sees(&build, "fake agent status: answered").await?;
    let invite = mia.invites(&build, Role::Editor).await?;
    let at_laptop = w.person("laptop").cli().on(&laptop).joins_with(&invite, &build).await?;
    at_laptop.detach(&build).await?;

    // On the laptop: her agent's turn ends; a tool outside the catalog reports.
    let ann = w.person("ann").owner_on(&laptop).await?;
    let docs = ann.start(&laptop, "docs", Program::ReportingAgent).await?;
    ann.attach(&docs).await?;
    ann.sees(&docs, "fake agent status: answered").await?;
    ann.types(&docs, "report state=working\r").await?;
    ann.types(&docs, "report state=done\r").await?;
    // Its words, said with its state again (a raw report says none).
    ann.types(&docs, "title Deploy preview built\r").await?;
    ann.sees(&docs, "fake agent titled").await?;
    let tools = ann.start(&laptop, "tools", Program::Shell).await?;
    ann.attach(&tools).await?;
    ann.types(&tools, "printf '\\033]7501;state=working:app=indexer\\033\\\\'; echo reported-$((6*7))\r").await?;
    ann.sees(&tools, "reported-42").await?;

    // On studio: Kai's own agent in her session, which he drives, asks.
    let alice = w.person("alice").on(&laptop).connects_to(&studio).await?;
    let api = alice.start(&studio, "api", Program::Shell).await?;
    let invite = alice.invites(&api, Role::Editor).await?;
    let kai = w.person("kai").on(&kai_box).joins_with(&invite, &api).await?;
    let kais = kai.starts_another(&api, Program::ReportingAgent).await?;
    kai.attach(&kais).await?;
    kai.sees(&kais, "fake agent status: answered").await?;
    kai.types(&kais, "ask permission\r").await?;
    kai.sees(&kais, "fake agent asked: permission").await?;

    let app = w.person("alice").on(&laptop).app().await?;
    app.opens_app().await?;
    app.sees_machine(&studio, MachineState::Direct).await?;
    app.focuses_window(true).await?;
    app.does("agents.view", &[]).await?;
    app.sees_that("sees every agent in the Agents view, most urgent first", |s| {
        view_rows(s)
            == [
                ("needs you".into(), "kai’s agent · kai drives".into(), "Take".into()),
                // Ann's windows are hers: this machine's owners are one person.
                ("finished".into(), "started by you · you drive".into(), "Review".into()),
                ("working".into(), "started by you · you drive".into(), "Open".into()),
                ("idle".into(), "mia’s agent · mia drives".into(), "Open".into()),
            ]
    })
    .await?;
    app.sees_that("sees the reporter outside the catalog with the generic mark, and Mia's where it runs", |s| {
        let rows = all_rows(s);
        rows.iter().any(|r| r["group"] == "working" && r["generic_mark"] == true && r["name"] == "indexer")
            && rows.iter().any(|r| r["group"] == "idle" && r["place"] == "build · mia-box")
            && rows.iter().any(|r| r["group"] == "finished" && r["line"] == "Deploy preview built")
    })
    .await?;

    // By machine: this machine's, then studio's, then mia-box's.
    app.clicks("By machine").await?;
    app.sees_that("sees the agents by machine: laptop, studio, mia-box", |s| {
        let titles: Vec<String> = s["agents_view"]["groups"]
            .as_array()
            .map(|g| g.iter().filter_map(|g| g["title"].as_str().map(str::to_lowercase)).collect())
            .unwrap_or_default();
        titles.len() == 3
            && titles[0].starts_with("laptop")
            && titles[1].starts_with("studio")
            && titles[2].starts_with("mia-box")
    })
    .await?;
    app.clicks("By urgency").await?;
    // Mine only: Kai's and Mia's go.
    app.clicks("Mine only").await?;
    app.sees_that("sees only her own agents with Mine only", |s| {
        let rows = all_rows(s);
        rows.len() == 2 && rows.iter().all(|r| r["mine"] == true)
    })
    .await?;
    app.clicks("Mine only").await?;

    // Her command line at the laptop lists the same agents in the same
    // order, worded by the same client crate: every machine
    // with `--all`, and only hers with `--mine`.
    let agents = |j: &serde_json::Value| -> Vec<(String, String)> {
        let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
        let rows = j["agents"].as_array().cloned().unwrap_or_default();
        rows.iter().map(|r| (text(&r["state"]), text(&r["line"]))).collect()
    };
    let within = Duration::from_secs(30);
    let listed = laptop.yori(&["agents", "--all", "--json"], within).await?.exited(0)?.json()?;
    let states: Vec<String> = agents(&listed).into_iter().map(|(s, _)| s).collect();
    anyhow::ensure!(states == ["needs_you", "finished", "working", "idle"], "yori agents --all: {listed}");
    anyhow::ensure!(agents(&listed)[1].1 == "Deploy preview built", "its line: {listed}");
    let mine = laptop.yori(&["agents", "--all", "--mine", "--json"], within).await?.exited(0)?.json()?;
    let states: Vec<String> = agents(&mine).into_iter().map(|(s, _)| s).collect();
    anyhow::ensure!(states == ["finished", "working"], "yori agents --all --mine: {mine}");

    // Notifications, counted in `state` (a harness
    // build shows none). With the window unfocused, her agent asks
    // permission: one notification, its click goes to its pane.
    app.focuses_window(false).await?;
    ann.types(&docs, "msg Asks to run the database migration\r").await?;
    ann.sees(&docs, "fake agent says").await?;
    ann.types(&docs, "ask permission\r").await?;
    ann.sees(&docs, "fake agent asked: permission").await?;
    app.sees_notification_of(&docs, "needs_you", "docs/1 needs you", "Asks to run the database migration").await?;
    app.sees_notifications_counted(1, 0).await?;
    app.clicks_the_notification_of(&docs).await?;
    app.sees_that("goes to the pane of docs, the notification gone", |s| {
        let focused = s["panes"].as_array().and_then(|p| p.iter().find(|p| p["focused"] == true).cloned());
        focused.is_some_and(|p| p["session_name"] == "docs" && p["shown"] == true)
            && s["notifications"]["clicked"] == 1
            && s["notifications"]["showing"].as_array().is_some_and(|n| n.is_empty())
    })
    .await?;
    // With its tab viewed, a turn ending notifies nothing.
    app.focuses_window(true).await?;
    ann.types(&docs, "y\r").await?;
    ann.sees(&docs, "fake agent was answered").await?;
    app.sees_agent_shown(&docs, "idle").await?;
    app.sees_notifications_counted(1, 0).await?;
    // On another tab, a turn finishing notifies; viewing it withdraws it.
    app.does("agents.view", &[]).await?;
    ann.types(&docs, "go\r").await?;
    ann.sees(&docs, "fake agent done: go").await?;
    app.sees_notification_of(&docs, "finished", "docs/1 finished", "Deploy preview built").await?;
    app.goes_to_the_pane_of(&docs).await?;
    app.sees_no_notification_of(&docs).await?;
    app.sees_notifications_counted(2, 1).await?;
    // Kai's agent, which Kai drives, asking again notifies her nothing
    // (`notify = "mine"`, the default).
    app.focuses_window(false).await?;
    kai.types(&kais, "y\r").await?;
    kai.sees(&kais, "fake agent was answered").await?;
    kai.types(&kais, "ask permission\r").await?;
    kai.sees(&kais, "fake agent asked: permission").await?;
    app.sees_agent_shown(&kais, "needs you").await?;
    app.sees_no_notification_of(&kais).await?;
    // `notify = "off"`: none.
    app.sets_setting("notify", "off").await?;
    ann.types(&docs, "ask permission\r").await?;
    ann.sees(&docs, "fake agent asked: permission").await?;
    app.sees_agent_shown(&docs, "needs you").await?;
    app.sees_notifications_counted(2, 1).await?;
    app.sees_no_notification_of(&docs).await?;
    Ok(())
}

/// Every row of the Agents view, in order (`agents_view.groups[].rows[]`).
fn all_rows(s: &serde_json::Value) -> Vec<serde_json::Value> {
    s["agents_view"]["groups"]
        .as_array()
        .map(|g| g.iter().flat_map(|g| g["rows"].as_array().cloned().unwrap_or_default()).collect())
        .unwrap_or_default()
}

/// Each row's group, who and button, in order.
fn view_rows(s: &serde_json::Value) -> Vec<(String, String, String)> {
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    all_rows(s).iter().map(|r| (text(&r["group"]), text(&r["who"]), text(&r["button"]))).collect()
}
