//! A pinned group and quick actions on two machines.

use crate::prelude::*;

/// S-056: pins, a group and quick actions on two machines.
#[scenario(id = "S-056", tags = ["app", "network"])]
async fn pins_a_group_and_quick_actions_on_two_machines(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    let build = w.machine("build").await?;
    w.pairs(&laptop, &studio).await?;
    w.pairs(&laptop, &build).await?;
    let sam = w.person("sam").owner_on(&studio).await?;
    let made = sam.runs(&studio, &["/bin/sh", "-c", "mkdir -p api web"]).await?;
    sam.sees_it_exit_with(&made, 0).await?;
    let bob = w.person("bob").owner_on(&build).await?;
    let made = bob.runs(&build, &["/bin/sh", "-c", "mkdir -p ci"]).await?;
    bob.sees_it_exit_with(&made, 0).await?;
    let lee = w.person("lee").owner_on(&laptop).await?;

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.sees_machine(&build, MachineState::Direct).await?;
    // Folding studio's row (no tab open there) only hides it: it stays
    // connected, then she unfolds it.
    alice.clicks_machine(&studio).await?;
    alice
        .sees_that("sees studio folded and still connected", |s| {
            s["sidebar"]["machines"].as_array().is_some_and(|m| {
                m.iter().any(|m| m["name"] == "studio" && m["collapsed"] == true && m["state"] == "direct")
            })
        })
        .await?;
    alice.clicks_machine(&studio).await?;
    alice.pins(&studio, "api").await?;
    alice.pins(&studio, "web").await?;
    alice.pins(&build, "ci").await?;
    // She drags one of studio's pins onto the other: a group, which she names.
    alice.drags_pin_onto(&studio, "web", "api").await?;
    alice.does("pin.rename-group", &["studio", "api", "product"]).await?;
    alice
        .sees_that("sees api and web in the group product", |s| {
            s["sidebar"]["pins"].as_array().is_some_and(|p| {
                p.iter().filter(|p| p["group"] == "product" && (p["folder"] == "api" || p["folder"] == "web")).count()
                    == 2
            })
        })
        .await?;
    // From a pin's quick actions: a terminal tab there, and build's
    // most-used agent from the catalog (its stand-in, the only one installed).
    // (Once build has kept the pin: until then, unless build's home was
    // listed first, it is the folder as typed, and its quick actions say
    // it's still being pinned.)
    alice
        .sees_that("sees build keep the pin ci", |s| {
            s["sidebar"]["pins"].as_array().is_some_and(|p| {
                p.iter().any(|p| p["folder"] == "ci" && p["path"].as_str().is_some_and(|f| f.starts_with('/')))
            })
        })
        .await?;
    alice.clicks("New terminal in ci on build").await?;
    // Its agent button shows once build has been looked at (what's installed there).
    alice.sees_button("Start yori-fake-agent in ci on build").await?;
    alice.clicks("Start yori-fake-agent in ci on build").await?;
    alice
        .sees_that("sees two tabs open in ci, one running the agent there", |s| {
            s["sidebar"]["pins"].as_array().is_some_and(|p| p.iter().any(|p| p["folder"] == "ci" && p["tabs"] == 2))
                && s["panes"].as_array().is_some_and(|p| {
                    p.iter().any(|p| {
                        p["program"] == "yori-fake-agent" && p["folder"].as_str().is_some_and(|f| f.ends_with("ci"))
                    })
                })
        })
        .await?;
    // Their sessions show under the pin, not in build's own list, the
    // agent's with its mark.
    alice
        .sees_that("sees ci's sessions under its pin, the agent's with its mark", |s| {
            let Some(pin) = s["sidebar"]["pins"].as_array().and_then(|p| p.iter().find(|p| p["folder"] == "ci")) else {
                return false;
            };
            let sessions = s["sidebar"]["sessions"].as_array().cloned().unwrap_or_default();
            let under = |x: &serde_json::Value| x["pins"].as_array().is_some_and(|p| p.contains(&pin["id"]));
            pin["sessions"].as_array().is_some_and(|u| !u.is_empty())
                && sessions.iter().any(|x| under(x) && x["mark"] == "yori-fake-agent")
        })
        .await?;
    // The editor opens a pin of this machine (the laptop's) in the editor
    // the settings name (its stand-in).
    // Its folder has a space: one argument still.
    let made = lee.runs(&laptop, &["/bin/sh", "-c", "mkdir -p 'my notes'"]).await?;
    lee.sees_it_exit_with(&made, 0).await?;
    alice.pins(&laptop, "my notes").await?;
    alice.sees_button("Open my notes in yori-fake-editor").await?;
    alice.clicks("Open my notes in yori-fake-editor").await?;
    // The editor starts apart from the app: what it noted, once it has
    // (the shell waits for its nth note, at most 10 s).
    let opened = |n: usize| {
        format!(
            "i=0; while [ \"$(cat {f} 2>/dev/null | wc -l)\" -lt {n} ] && [ $i -lt 100 ]; do sleep 0.1; i=$((i+1)); \
             done; sed -n {n}p {f}",
            f = yori_scenario::EDITOR_OPENED
        )
    };
    let read = lee.runs(&laptop, &["/bin/sh", "-c", &opened(1)]).await?;
    lee.was_shown(&read, "/my notes]\n").await?;

    // Build's pin, on another machine: build has no SSH address, so its
    // editor button asks for one; the card takes
    // `alice@build`, and the editor, on the laptop, opens ci's folder on
    // build over ssh: the catalog's remote form, the address and the
    // folder each one argument.
    alice.sees_button("Open ci in yori-fake-editor: needs an SSH address for build").await?;
    alice.clicks("Open ci in yori-fake-editor: needs an SSH address for build").await?;
    alice
        .sees_that("sees the card asking for build's SSH address", |s| {
            s["ssh_card"]["machine_name"] == "build" && s["ssh_card"]["text"] == ""
        })
        .await?;
    alice.types_in_the_card("alice@build").await?;
    alice.presses("Enter").await?;
    alice.sees_that("sees the card close", |s| s["ssh_card"].is_null()).await?;
    let read = lee.runs(&laptop, &["/bin/sh", "-c", &opened(2)]).await?;
    lee.was_shown(&read, "[--remote][alice@build][/").await?;
    lee.was_shown(&read, "/ci]\n").await?;
    alice
        .sees_that("sees ci's editor button ready, asking for nothing", |s| {
            s["buttons"].as_array().is_some_and(|b| {
                b.iter().any(|b| b["label"] == "Open ci in yori-fake-editor")
                    && !b
                        .iter()
                        .any(|b| b["label"].as_str().is_some_and(|l| l.starts_with("Open ci in yori-fake-editor:")))
            })
        })
        .await?;

    // Set again at the command line, in a terminal of the same app on the
    // laptop (the window stays focused): the next click uses it.
    let here = lee.start(&laptop, "here", Program::Shell).await?;
    alice
        .sees_that("sees the laptop's session here listed", |s| {
            s["sidebar"]["sessions"].as_array().is_some_and(|r| r.iter().any(|r| r["name"] == "here"))
        })
        .await?;
    alice.opens_session(&here).await?;
    alice.runs_yori_in(&here, &["machines", "ssh", "build", "ci-box"], "as ci-box from now on").await?;
    alice
        .sees_that("sees build's new SSH address", |s| {
            s["sidebar"]["machines"]
                .as_array()
                .is_some_and(|m| m.iter().any(|m| m["name"] == "build" && m["ssh"] == "ci-box"))
        })
        .await?;
    alice.clicks("Open ci in yori-fake-editor").await?;
    let read = lee.runs(&laptop, &["/bin/sh", "-c", &opened(3)]).await?;
    lee.was_shown(&read, "[--remote][ci-box][/").await?;
    Ok(())
}
