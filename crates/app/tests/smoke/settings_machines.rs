//! The settings tab's Machines section, on the
//! smoke suite's own framework (`smoke.rs`): `settings_machines` draws the
//! section with this machine and the four kinds of machine (one owned and
//! direct, starred, with an SSH address and a port; one offline; one that
//! only shares a session), in dark and light; its fields take keys,
//! Escape puts a name back, a rename to another machine's name is refused
//! in the daemon's words, and the remove question opens and cancels. In a
//! wide window (1440 px) the cards go in two columns. In the narrowest
//! window (640 px) the sidebar makes room for the panes and
//! the section list is a menu, opened by its button and picked from by
//! click and by keys, every setting's words drawn whole. With
//! `YORI_SMOKE_SHOTS` set it keeps the section's shots for the owner, the
//! narrowest window last.

use super::*;

/// The Machines card of `name`, as `state` says it.
fn card<'a>(s: &'a Value, name: &str) -> Option<&'a Value> {
    s["settings"]["machines"]["cards"].as_array()?.iter().find(|c| c["name"] == name)
}

/// Click the middle of the button labelled exactly `label`.
fn click(app: &Smoke, label: &str) {
    let s = app.state();
    let Some(b) = s["buttons"].as_array().and_then(|b| b.iter().find(|b| b["label"] == label)).cloned() else {
        panic!("no button {label:?}: {:?}", yori_automation::state::labels(&s));
    };
    app.click_rect(&b["rect"]);
}

/// Scroll the Machines section until the button labelled `label` is
/// wholly in the window, then click it, wherever the cards' heights put it:
/// towards it while it is drawn cut, down while it isn't drawn, and back
/// to the top once the section's end is reached without it.
pub(super) fn scroll_to_and_click(app: &Smoke, label: &str) {
    let page = page_anchor(&app.state());
    let scroll =
        |rows: i64| app.input(json!([{"type": "scroll", "x": page.0 + 10.0, "y": page.1 + 300.0, "rows": rows}]));
    let mut was = None;
    let b = wait_until(WAIT, &format!("{label} in view"), || {
        let s = app.state();
        let bottom = s["window"]["height"].as_f64().unwrap();
        let at = s["settings"]["machines"]["scroll"].clone();
        match yori_automation::state::button(&s, label).map(|b| (b.clone(), rect(&b["rect"]))) {
            Some((b, (_, y, _, h))) if h >= 20.0 && y >= 0.0 && y + h <= bottom => return Ok(b),
            Some((_, (_, y, _, _))) => scroll(if y < bottom / 2.0 { -3 } else { 3 }),
            None if was.as_ref() == Some(&at) => scroll(-400),
            None => scroll(3),
        }
        was = Some(at.clone());
        Err(at)
    });
    app.click_rect(&b["rect"]);
}

/// Where the section list's Machines is, or, narrow, the section button:
/// a place in the page to scroll it from.
fn page_anchor(s: &Value) -> (f64, f64, f64, f64) {
    ["Settings: Machines", "Settings section: Machines"]
        .iter()
        .find_map(|label| yori_automation::state::button(s, label))
        .map(|b| rect(&b["rect"]))
        .unwrap_or_else(|| panic!("no section list or button: {:?}", yori_automation::state::labels(s)))
}

/// Whether every row of the section shown is drawn, its name and its
/// words whole (wrapped, never cut).
fn rows_whole(s: &Value) -> bool {
    let whole = |r: &Value| {
        let lines: Vec<&str> = r["drawn"]["help"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        r["drawn"]["label"] == r["label"] && Some(lines.join(" ").as_str()) == r["help"].as_str()
    };
    s["settings"]["rows"].as_array().is_some_and(|rows| !rows.is_empty() && rows.iter().all(whole))
}

/// The settings menu as `state` tells it: whether its button has the
/// keys, whether it is open, and the sections selected and active.
fn menu(s: &Value) -> (bool, bool, Vec<String>, Vec<String>) {
    let menu = &s["settings"]["menu"];
    let options = menu["options"].as_array().cloned().unwrap_or_default();
    let named = |flag: &str| {
        options.iter().filter(|o| o[flag] == true).filter_map(|o| o["section"].as_str().map(String::from)).collect()
    };
    (menu["focused"] == true, menu["expanded"] == true, named("selected"), named("active"))
}

/// The section `id` shown, its first row `first`, and every row whole.
fn until_whole(app: &Smoke, id: &str, first: &str) -> Value {
    let s = app.until(&format!("{id} shown"), |s| {
        s["settings"]["section"] == id && s["settings"]["rows"][0]["label"] == first
    });
    assert!(rows_whole(&s), "{id}'s words cut: {}", s["settings"]["rows"]);
    s
}

/// The pointer away from everything, so no tooltip or hover is in a shot.
fn away(app: &Smoke) {
    let s = app.state();
    let (w, h) = (s["window"]["width"].as_f64().unwrap(), s["window"]["height"].as_f64().unwrap());
    app.input(json!([{"type": "pointer", "action": "move", "x": w - 4.0, "y": h - 4.0}]));
    app.until_drawn();
}

/// Kai, at kai-box, invites this home's person to a session there by a key
/// code, and both confirm: kai-box then only shares sessions with this
/// home ("Shared with you").
fn joins_kai(app: &mut Smoke) -> usize {
    let mut kai = app.new_peer("kai-box");
    let folder = app.root.join("h").join("pairing");
    std::fs::create_dir_all(&folder).unwrap();
    let bob = kai.client();
    let what = StartTerminal {
        session: None,
        folder: Some(folder),
        command: None,
        size: Size::new(80, 24),
        keep: Some(false),
        conversation: None,
    };
    let started = kai.runtime.block_on(async { tokio::time::timeout(WAIT, bob.start(what)).await }).unwrap().unwrap();
    let mut invitation = kai
        .runtime
        .block_on(bob.invite(
            &started.session,
            yori_client::Role::Editor,
            Duration::from_secs(600),
            yori_client::JoinFrom::Networks,
        ))
        .unwrap();
    let code = invitation.code().to_string();
    let at = kai.listening();
    let here = app.client();
    let joining =
        app.runtime.block_on(async { tokio::time::timeout(WAIT, here.join(&code, &at, Some("laptop"))).await });
    let joining = joining.expect("asked in time").expect("asked");
    let asked = kai.runtime.block_on(async { tokio::time::timeout(WAIT, invitation.next()).await }).unwrap();
    let Some(yori_client::InviteEvent::JoinRequest { join, .. }) = asked else { panic!("kai wasn't asked: {asked:?}") };
    invitation.confirm(join, true).unwrap();
    app.runtime.block_on(async { tokio::time::timeout(WAIT, joining.confirm(true)).await }).unwrap().unwrap();
    app.peers.push(kai);
    app.peers.len() - 1
}

/// The section's shots, `label`'s, in the theme shown.
fn shot(app: &Smoke, label: &str) {
    away(app);
    app.keep_task_shot("smoke", label);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn settings_machines() {
    let mut app = Smoke::build("settings-machines", Some("cursor_blink = false\n"), (1100.0, 900.0), &[], false, false);
    // This check's own ssh config (its HOME is scratch): suggestions only.
    std::fs::create_dir_all(app.root.join("h/.ssh")).unwrap();
    std::fs::write(app.root.join("h/.ssh/config"), "Host build-box\n  HostName 127.0.0.1\nHost ci-box\n").unwrap();
    let build = app.add_peer("build");
    let old = app.add_peer("old-laptop");
    app.yori(&["machines", "ssh", "build", "alice@build", "--port", "2222"]);
    joins_kai(&mut app);
    app.launch();
    app.until_ready();
    app.until_machine("build", "direct", WAIT);
    app.until_machine("old-laptop", "direct", WAIT);
    // old-laptop goes away: offline, once the connection's idle timeout
    // (30 s) has passed and a dial (up to 10 s) has failed.
    app.peers[old].stop();
    app.until_machine("old-laptop", "offline", Duration::from_secs(60));
    app.until("kai-box shares pairing", |s| card(s, "kai-box").is_some_and(|c| c["gives"] == "Editor in pairing"));
    let r = app.try_run("machine.star", &["build"]);
    assert_eq!(r["ok"], true, "{r}");

    // Jump anywhere's "Settings: Machines" (`settings.machines`) opens it on Machines.
    app.run("settings.machines");
    let s = app.until("the Machines section", |s| {
        s["settings"]["section"] == "machines" && s["focus"] == s["settings"]["tab"]
    });
    let cards = s["settings"]["machines"]["cards"].as_array().unwrap();
    let names: Vec<&str> = cards.iter().filter_map(|c| c["name"].as_str()).collect();
    assert_eq!(names, ["build", "old-laptop", "kai-box"], "the sidebar's order");
    let b = card(&s, "build").unwrap();
    assert_eq!((b["starred"].clone(), b["ssh"]["port"].clone()), (json!(true), json!(2222)));
    assert_eq!(b["fingerprint"].as_str().unwrap().replace(' ', ""), app.peers[build].fingerprint);
    assert_eq!(b["offers"], json!(["remove"]));
    assert_eq!(card(&s, "kai-box").unwrap()["offers"], json!(["leave"]));
    assert!(card(&s, "old-laptop").unwrap()["meta"].as_str().unwrap().starts_with("offline"));
    assert!(s["settings"]["machines"]["this"]["fingerprint"].as_str().is_some_and(|f| f.len() == 19));
    shot(&app, "dark-machines");
    // Scrolled to its end: kai-box, which only shares a session. Back up
    // by more than the section holds, however tall its cards (each has its
    // relay's section).
    let page = yori_automation::state::button(&s, "Settings: Machines").map(|b| rect(&b["rect"])).unwrap();
    app.input(json!([{"type": "scroll", "x": page.0 + 10.0, "y": page.1 + 300.0, "rows": 40}]));
    let s = app.until("scrolled", |s| s["settings"]["machines"]["scroll"].as_f64().is_some_and(|y| y > 0.0));
    assert!(card(&s, "kai-box").is_some());
    shot(&app, "dark-machines-end");
    app.input(json!([{"type": "scroll", "x": page.0 + 10.0, "y": page.1 + 300.0, "rows": -400}]));
    app.until("back at the top", |s| s["settings"]["machines"]["scroll"].as_f64() == Some(0.0));

    // The name field takes keys; Escape puts the name back, nothing renamed.
    scroll_to_and_click(&app, "Name of build");
    app.until("typing build's name", |s| s["settings"]["machines"]["typing"]["field"] == "name");
    app.type_text("-x");
    app.until("typed", |s| s["settings"]["machines"]["typing"]["text"] == "build-x");
    app.key("escape");
    let s = app.until("put back", |s| s["settings"]["machines"]["typing"].is_null());
    assert_eq!(card(&s, "build").unwrap()["name"], "build");

    // A rename to another machine's name: refused, in the daemon's words,
    // the text kept to fix.
    scroll_to_and_click(&app, "Name of build");
    for _ in 0.."build".len() {
        app.key("backspace");
    }
    app.type_text("old-laptop");
    app.key("enter");
    let s = app.until("refused", |s| card(s, "build").is_some_and(|c| c["said"]["name"]["refused"] == true));
    let said = card(&s, "build").unwrap()["said"]["name"]["text"].as_str().unwrap().to_string();
    assert!(said.contains("already called"), "{said}");
    assert_eq!(s["settings"]["machines"]["typing"]["text"], "old-laptop");
    shot(&app, "dark-rename-refused");
    app.key("escape");
    app.until("put back", |s| s["settings"]["machines"]["typing"].is_null());

    // The SSH address field takes keys too, and its suggestions show.
    scroll_to_and_click(&app, "SSH address for build");
    let s = app.until("typing build's SSH address", |s| s["settings"]["machines"]["typing"]["field"] == "ssh");
    assert_eq!(s["settings"]["machines"]["typing"]["text"], "alice@build");
    app.until("its suggestions", |s| yori_automation::state::button(s, "Use build-box").is_some());
    app.key("escape");
    app.until("put back", |s| s["settings"]["machines"]["typing"].is_null());

    // The remove question opens on the card, and cancels.
    scroll_to_and_click(&app, "Remove build…");
    let s = app.until("asked", |s| card(s, "build").is_some_and(|c| c["asking"]["question"] == "remove"));
    let text = card(&s, "build").unwrap()["asking"]["text"].as_str().unwrap().to_string();
    assert!(text.starts_with("Remove build? This home stops reaching it."), "{text}");
    shot(&app, "dark-remove-question");
    scroll_to_and_click(&app, "Cancel");
    app.until("cancelled", |s| card(s, "build").is_some_and(|c| c["asking"].is_null()));
    scroll_to_and_click(&app, "Remove build…");
    app.until("asked again", |s| card(s, "build").is_some_and(|c| c["asking"]["question"] == "remove"));
    app.key("escape");
    app.until("cancelled by Escape", |s| card(s, "build").is_some_and(|c| c["asking"].is_null()));
    assert!(app.yori(&["machines"]).contains("build"), "nothing removed");

    // Light: the same, drawn.
    let r = app.try_run("theme.switch", &["light"]);
    assert_eq!(r["ok"], true, "{r}");
    app.until("light", |s| s["theme"]["scheme"] == "light");
    shot(&app, "light-machines");
    app.input(json!([{"type": "scroll", "x": page.0 + 10.0, "y": page.1 + 300.0, "rows": 40}]));
    app.until("scrolled", |s| s["settings"]["machines"]["scroll"].as_f64().is_some_and(|y| y > 0.0));
    shot(&app, "light-machines-end");
    app.input(json!([{"type": "scroll", "x": page.0 + 10.0, "y": page.1 + 300.0, "rows": -400}]));
    app.until("back at the top", |s| s["settings"]["machines"]["scroll"].as_f64() == Some(0.0));
    click(&app, "Name of build");
    for _ in 0.."build".len() {
        app.key("backspace");
    }
    app.type_text("old-laptop");
    app.key("enter");
    app.until("refused", |s| card(s, "build").is_some_and(|c| c["said"]["name"]["refused"] == true));
    shot(&app, "light-rename-refused");
    app.key("escape");
    scroll_to_and_click(&app, "Remove build…");
    app.until("asked", |s| card(s, "build").is_some_and(|c| c["asking"]["question"] == "remove"));
    shot(&app, "light-remove-question");
    app.key("escape");
    // The app's own settings are where they were (General).
    click(&app, "Settings: General");
    app.until("General", |s| s["settings"]["section"] == "general");
    shot(&app, "light-general");
    click(&app, "Settings: Machines");
    app.until("Machines", |s| s["settings"]["section"] == "machines");

    wide(&mut app);
    narrow(&mut app);
}

/// A wide window (1440 px): the section's column at its widest, the
/// cards of the machines this home dials in two columns (the
/// `RelayToggle` board), build and old-laptop side by side.
fn wide(app: &mut Smoke) {
    app.relaunch_with_windows(|w| w["width"] = json!(1440.0));
    app.until_ready();
    app.run("settings.machines");
    let name_field =
        |s: &Value, name: &str| yori_automation::state::button(s, &format!("Name of {name}")).map(|b| rect(&b["rect"]));
    let s = app.until("the Machines section, wide", |s| {
        s["settings"]["section"] == "machines"
            && s["window"]["width"].as_f64() == Some(1440.0)
            && name_field(s, "build").is_some()
            && name_field(s, "old-laptop").is_some()
    });
    let (build, old) = (name_field(&s, "build").unwrap(), name_field(&s, "old-laptop").unwrap());
    assert_eq!(build.1, old.1, "side by side: {build:?} {old:?}");
    assert!(old.0 >= build.0 + 360.0 + 12.0, "a card and its gap apart: {build:?} {old:?}");
    shot(app, "light-wide");
}

/// The narrowest window (640 px wide, the sidebar shown), light then
/// dark: the sidebar shrinks to leave the panes 392 px, its chosen width
/// kept, and the section list is a menu whose sections each draw their
/// words whole.
fn narrow(app: &mut Smoke) {
    let written = app.relaunch_with_windows(|w| w["width"] = json!(640.0));
    assert_eq!(written["window"]["sidebar_width"], 260.0, "{written}");
    app.until_ready();
    app.run("settings.machines");
    let s = app.until("the Machines section, narrow", |s| {
        s["settings"]["section"] == "machines"
            && s["window"]["width"].as_f64() == Some(640.0)
            && s["settings"]["menu"]["narrow"] == true
    });
    assert_eq!(s["window"]["sidebar"]["width"], 232.0, "640 − 16 − 392: {}", s["window"]["sidebar"]);
    assert_eq!(s["window"]["sidebar"]["chosen"]["width"], 260.0, "{}", s["window"]["sidebar"]);
    assert!(yori_automation::state::button(&s, "Settings: General").is_none(), "no section list");
    app.until("build listed", |s| card(s, "build").is_some_and(|c| c["state"] == "direct"));
    shot(app, "light-narrow");
    // Its card is below the fold this narrow: scrolled to first.
    scroll_to_and_click(app, "Remove build…");
    app.until("asked", |s| card(s, "build").is_some_and(|c| c["asking"]["question"] == "remove"));
    shot(app, "light-narrow-remove-question");
    app.key("escape");
    app.until("cancelled", |s| card(s, "build").is_some_and(|c| c["asking"].is_null()));

    // The button opens its menu on Machines; Home and Enter pick General,
    // the button keeping the keys.
    click(app, "Settings section: Machines");
    let s = app.until("the menu open", |s| menu(s).1);
    assert_eq!(menu(&s), (false, true, vec!["machines".into()], vec!["machines".into()]));
    shot(app, "light-narrow-menu");
    app.key("home");
    app.until("the keys on General", |s| menu(s).3 == ["general"]);
    app.key("enter");
    until_whole(app, "general", "Language");
    let s = app.until("closed, the button with the keys", |s| menu(s).0 && !menu(s).1);
    assert_eq!(menu(&s).2, ["general"]);
    shot(app, "light-narrow-general");
    // ↓ opens it on General and moves; Escape closes it on the section shown.
    app.key("down");
    app.until("open on General", |s| menu(s).1 && menu(s).3 == ["general"]);
    app.key("down");
    app.until("the keys on Appearance", |s| menu(s).3 == ["appearance"]);
    app.key("escape");
    app.until("closed by Escape", |s| menu(s).0 && !menu(s).1 && s["settings"]["section"] == "general");
    // A click on a row picks it.
    let mut shown = "General";
    let picks = [("appearance", "Appearance", "Theme"), ("terminal", "Terminal", "Terminal font")];
    for (id, name, first) in picks.into_iter().chain([("agents", "Agents & sounds", "Favourite agent")]) {
        click(app, &format!("Settings section: {shown}"));
        app.until("the menu open", |s| menu(s).1);
        click(app, &format!("Settings: {name}"));
        until_whole(app, id, first);
        shown = name;
    }
    // Open, a click elsewhere only closes it, and lets the keys go.
    click(app, "Settings section: Agents & sounds");
    app.until("the menu open", |s| menu(s).1);
    away(app);
    let s = app.state();
    let (w, h) = (s["window"]["width"].as_f64().unwrap(), s["window"]["height"].as_f64().unwrap());
    app.click_rect(&json!({"x": w - 12.0, "y": h - 12.0, "width": 4.0, "height": 4.0}));
    app.until("closed, the keys let go", |s| !menu(s).0 && !menu(s).1 && s["settings"]["section"] == "agents");
    let r = app.try_run("theme.switch", &["dark"]);
    assert_eq!(r["ok"], true, "{r}");
    app.until("dark", |s| s["theme"]["scheme"] == "dark");
    shot(app, "dark-narrow-agents");
    app.run("settings.machines");
    app.until("Machines", |s| s["settings"]["section"] == "machines");
    shot(app, "dark-narrow");
}
