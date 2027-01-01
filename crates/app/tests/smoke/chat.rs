//! The `chat` smoke check: a
//! real chat between scratch homes in the real app, on the smoke suite's
//! own framework (`smoke.rs`), as the `history` check is.

use super::*;
use yori_client::Role;

/// A pane bar's chat button, as its name and tooltip say it.
const CHAT_BUTTON: &str = if cfg!(target_os = "macos") { "Chat ⌘⇧C" } else { "Chat Ctrl+Shift+Alt+C" };

/// The chat panel shown, as `state` has it (null while none is).
fn shown(s: &Value) -> &Value {
    &s["chat"]["shown"]
}

/// The chat button of each pane of the tab shown that has one: its
/// count, and whether it is pressed.
fn buttons(s: &Value) -> Vec<(u64, bool)> {
    let buttons = s["chat"]["buttons"].as_array().cloned().unwrap_or_default();
    buttons.iter().map(|b| (b["unread"].as_u64().unwrap_or_default(), b["pressed"] == true)).collect()
}

/// The words of every row the panel shows: a group's bubbles one each.
fn said(s: &Value) -> Vec<String> {
    let rows = shown(s)["rows"].as_array().cloned().unwrap_or_default();
    let mut out = Vec::new();
    for row in rows {
        match row["bubbles"].as_array() {
            Some(bubbles) => out.extend(bubbles.iter().filter_map(|b| b["text"].as_str().map(str::to_string))),
            None => out.extend(row["line"].as_str().map(str::to_string)),
        }
    }
    out
}

/// The note under the bubble that says `text` (null for none), if one does.
fn bubble_note(s: &Value, text: &str) -> Option<Value> {
    let rows = shown(s)["rows"].as_array()?;
    let bubbles = rows.iter().filter_map(|r| r["bubbles"].as_array()).flatten();
    bubbles.into_iter().find(|b| b["text"] == text).map(|b| b["note"].clone())
}

/// `yori <args>` at a scratch home, however it ends: its exit code and
/// what it printed on stdout and stderr.
fn chat_cli(env: &[(String, String)], args: &[&str]) -> (i32, String, String) {
    let out = Command::new(yori())
        .args(args)
        .env_clear()
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .output()
        .expect("running yori");
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (out.status.code().unwrap_or(-1), text(&out.stdout), text(&out.stderr))
}

/// The first 8 hex digits of a home's fingerprint: how `yori chat` names
/// a device.
fn eight(fingerprint: &str) -> String {
    fingerprint.replace(' ', "")[..8].to_string()
}

/// A session's chat in the app. On a scratch peer,
/// studio, this home one of its owners (trusted there by hand, so let into
/// no chat by its record), and studio's own `yori chat` opens the session's
/// chat. The session's pane has no chat button until the app shares it, with
/// Mia, then has it, grey. The app opens the panel from the pane's chat button, pressed
/// then, and waits to be let in;
/// studio lets it in by hand, so studio's own device offers the chat, in
/// the owner's words, and nothing reads until Accept; then the app reads
/// what studio said before, and what it sends studio reads. Kai, a member
/// invited by studio's client while no chat of studio's ran, waits: the
/// app's card for him ("let into the session another way") adds him, and
/// he accepts at the command line. A link in a message opens only with
/// the link's modifier held, as a pane's does. Expanded, the panes keep
/// 360 px. Collapse closes the panel; with the session split in two, Kai's
/// message is an unread count on the session's row and on both panes'
/// chat buttons, and a notification; opened from a chat button it is
/// read, and the count goes on studio, the same person's other client,
/// too; the pressed button closes it again. In a window too narrow for
/// it, opening it says why in the footer. With `YORI_SMOKE_SHOTS` it keeps
/// shots of each: `smoke-chat-*.png`.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn chat() {
    let mut app = Smoke::build("chat", None, (1440.0, 900.0), &[], false, false);
    let studio = app.add_peer("studio");
    let api = app.peers[studio].start_terminal(Some(&["/bin/cat"]), false);
    let studio_env = app.peers[studio].env.clone();
    let mine: Value = serde_json::from_str(&app.yori(&["key", "--json"])).unwrap();
    let mine = eight(mine["fingerprint"].as_str().unwrap());
    app.launch();
    // The window has the focus: what its panel shows is seen.
    app.input(json!([{"type": "focus", "focused": true}]));
    app.until_machine("studio", "direct", DAEMON_START);
    let r = app.try_run("session.open", &[api.session.as_str(), "studio"]);
    assert_eq!(r["ok"], true, "{r}");
    let s = app.until("api's pane focused", |s| focused(s).is_some_and(|p| p["session"] == api.session.as_str()));
    let session = focused(&s).unwrap()["session_name"].as_str().map(str::to_string);
    let name = session.unwrap_or_else(|| {
        let rows = s["sidebar"]["sessions"].as_array().unwrap();
        rows.iter().find(|r| r["id"] == api.session.as_str()).unwrap()["name"].as_str().unwrap().to_string()
    });
    let on = |rest: &[&str]| -> Vec<String> {
        let mut args = vec!["chat".to_string(), name.clone()];
        args.extend(rest.iter().map(|a| a.to_string()));
        args
    };
    // Studio's own device opens the chat with its first message.
    let first = on(&["hello from studio"]);
    studio_says(&studio_env, &first);

    // The pane has the chat button, grey, once its session is shared.
    share_with_mia(&mut app, studio, &api.session);
    app.until("the chat button on api's pane", |s| buttons(s) == [(0, false)]);
    // Opened from it, the panel: this home waits to be let in.
    app.click_button(CHAT_BUTTON);
    let s = app.until("the panel open, this home waiting", |s| shown(s)["standing"] == "waiting");
    assert_eq!(shown(&s)["shows"], "open");
    assert_eq!(buttons(&s), [(0, true)], "pressed while the panel is open");
    assert_eq!(shown(&s)["typing"], true, "the composer has the keyboard");
    assert!(shown(&s)["banner"].as_str().is_some_and(|b| b.starts_with("You wait to be let into")), "{s}");
    app.keep_task_shot("smoke", "waiting");

    // Studio lets it in by hand: its own device's offer, in the owner's words.
    let add = on(&["--add", &mine, "--yes"]);
    let adding = {
        let env = studio_env.clone();
        std::thread::spawn(move || chat_cli(&env, &add.iter().map(String::as_str).collect::<Vec<_>>()))
    };
    let s = app.until("studio's own offer", |s| shown(s)["standing"] == "offered_by_the_machine");
    let card = shown(&s)["cards"][0]["words"].as_str().unwrap_or_default().to_string();
    assert!(card.starts_with("studio is your machine and relays this chat."), "{card}");
    assert!(!said(&s).contains(&"hello from studio".to_string()), "nothing reads before Accept");
    app.keep_task_shot("smoke", "offer");
    app.click_button("Accept");
    let s = app.until("inside, studio's first message read", |s| {
        shown(s)["standing"] == "inside" && said(s).contains(&"hello from studio".to_string())
    });
    assert_eq!(shown(&s)["can_write"], true);
    let (code, _, err) = adding.join().unwrap();
    assert_eq!(code, 0, "studio's --add: {err}");

    // The app writes, studio reads.
    app.click_button("Message");
    app.type_text("hello from the app");
    app.key("enter");
    app.until("sent: ordered, no longer sending", |s| bubble_note(s, "hello from the app") == Some(Value::Null));
    let read = on(&["--json"]);
    let (code, out, err) = chat_cli(&studio_env, &read.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(code == 0 && out.contains("hello from the app"), "studio reads it ({code}): {out}{err}");

    // A link in a message opens as a pane's does: only with the link's
    // modifier held, and in the same place (`links.opened` counts it).
    studio_says(&studio_env, &on(&["the docs: https://example.com/docs."]));
    let url = "https://example.com/docs";
    let s =
        app.until("the link in its bubble", |s| yori_automation::state::button(s, &format!("Open {url}")).is_some());
    let (x, y, w, h) = rect(&yori_automation::state::button(&s, &format!("Open {url}")).unwrap()["rect"]);
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    app.input(json!([{"type": "pointer", "action": "click", "x": x, "y": y, "mods": []}]));
    let s = app.until_drawn();
    assert_eq!(s["links"]["opened"], 0, "a plain click opens nothing");
    let held = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
    app.input(json!([{"type": "pointer", "action": "click", "x": x, "y": y, "mods": [held]}]));
    app.until("the link opened", |s| s["links"]["opened"] == 1 && s["links"]["last"] == url);
    // In a browser tab of Yori's own, which has no chat; closed, the pane is
    // back with its panel open as it was.
    app.until("the browser tab shown, no panel beside it", |s| {
        shown(s).is_null() && s["tabs"].as_array().unwrap().iter().any(|t| t["shown"] == true && t["session"].is_null())
    });
    app.key("cmd-w");
    app.until("the panel again", |s| shown(s)["shows"] == "open" && shown(s)["standing"] == "inside");

    kai_joins_and_writes(&mut app, studio, &api.session, &name, &mine);
}

/// Share the focused pane's `session` (on `studio`) as a person does: a key
/// code made in the Share dialog, mia joining with it, and "Let in". Its pane
/// has no chat button before that.
fn share_with_mia(app: &mut Smoke, studio: usize, session: &yori_client::SessionId) {
    let mut mia = app.new_peer("mia");
    app.click_button("Invite people");
    app.until("the Share dialog, read", |s| s["share"]["session"] == session.as_str() && s["share"]["read"] == true);
    app.click_button("Make key code");
    let s = app.until("a key code", |s| s["share"]["code"].is_object());
    let code = s["share"]["code"]["code"].as_str().unwrap().to_string();
    let studio_at = app.peers[studio].listening();
    let joiner = mia.client();
    let joining = mia
        .runtime
        .block_on(async { tokio::time::timeout(WAIT, joiner.join(&code, &studio_at, Some("mia"))).await })
        .expect("asked in time")
        .expect("asked");
    let s = app.until("mia asked about, its buttons taking a click", |s| {
        s["share"]["question"]["name"] == "mia" && s["share"]["question"]["answerable"] == true
    });
    assert_eq!(buttons(&s), [], "no chat button before the session is shared");
    app.click_button("Let in");
    mia.runtime
        .block_on(async { tokio::time::timeout(WAIT, joining.confirm(true)).await })
        .expect("joined in time")
        .expect("joined");
    app.until("mia joined", |s| s["share"]["said"].as_str().is_some_and(|said| said.starts_with("mia joined ")));
    app.key("Escape");
    app.until("the dialog closed", |s| s["share"].is_null());
    app.peers.push(mia);
}

/// Studio's `yori chat` says `args`'s message (exit 0).
fn studio_says(env: &[(String, String)], args: &[String]) {
    let (code, out, err) = chat_cli(env, &args.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(code, 0, "studio's `yori {}`: {out}{err}", args.join(" "));
}

/// Kai joins `session` (`name`) on studio as an editor; the app adds him
/// from its card; expanded and back; closed and split, his message is
/// unread on the row and both panes' chat buttons and notifies; opened
/// from a chat button it is read here and on studio; then closed by it;
/// in a window too narrow for it, opening it says why.
fn kai_joins_and_writes(app: &mut Smoke, studio: usize, session: &yori_client::SessionId, name: &str, mine: &str) {
    let kai = app.add_member_of(studio, "kai", session, Role::Editor);
    let kai_env = app.peers[kai].env.clone();
    // Kai is no one this home names: his fingerprint stands for him.
    let fp = app.peers[kai].fingerprint.clone();
    let short = format!("{}…{}", &fp[..4], &fp[12..]);
    let machines: Value = serde_json::from_str(&app.peers[kai].yori(&["machines", "--json", "--no-check"])).unwrap();
    let host = machines[0]["name"].as_str().expect("studio, as kai knows it").to_string();
    let kai_chat = |rest: &[&str]| {
        let mut args = vec!["chat", name];
        args.extend(rest);
        args.extend(["--on", host.as_str()]);
        chat_cli(&kai_env, &args)
    };
    // Kai opens it: he waits, and the app carries a card for him.
    let _ = kai_chat(&["--json"]);
    let s = app.until("kai's card", |s| {
        shown(s)["cards"]
            .as_array()
            .is_some_and(|c| c.iter().any(|c| c["words"].as_str().is_some_and(|w| w.starts_with(&short))))
    });
    let card = shown(&s)["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["words"].as_str().unwrap().starts_with(&short))
        .unwrap()
        .clone();
    assert!(
        card["words"].as_str().unwrap().ends_with("was let into the session another way and waits to join the chat."),
        "{card}"
    );
    assert_eq!(card["buttons"], json!(["Add to chat", "Not now"]));
    app.click_button("People and devices");
    app.until("people and devices", |s| shown(s)["view"] == "people");
    app.keep_task_shot("smoke", "people");
    app.click_button("Back to the chat");
    app.click_button("Add to chat");
    app.until("kai joined", |s| said(s).iter().any(|l| l.starts_with(&short) && l.ends_with("joined the chat")));
    // Offered by this home's device, he accepts.
    let (code, out, err) = kai_chat(&["--accept", mine, "--json"]);
    assert_eq!(code, 0, "kai accepts: {out}{err}");

    // Expanded, the panes keep 360 px; then back beside them.
    app.click_button("Expand chat");
    app.until("expanded, the panes keeping 360 px", |s| {
        let width = focused(s).and_then(|p| p["rect"]["width"].as_f64()).map(f64::round);
        shown(s)["shows"] == "expanded" && width == Some(360.0)
    });
    app.keep_task_shot("smoke", "expanded");
    app.click_button("Back beside the panes");
    app.until("open again", |s| shown(s)["shows"] == "open");

    // Collapse closes it: the button stays, no longer pressed. Split, the
    // session has two panes, each with its chat button.
    app.click_button("Collapse chat");
    app.until("closed", |s| shown(s).is_null() && buttons(s) == [(0, false)]);
    app.run("pane.split-right");
    app.until("both panes' chat buttons", |s| buttons(s) == [(0, false), (0, false)]);

    // Closed, his message is an unread count on the row and on both chat
    // buttons, and a notification.
    let (code, out, err) = kai_chat(&["hi from kai"]);
    assert_eq!(code, 0, "kai says it: {out}{err}");
    let s = app.until("one unread on the row and both chat buttons, and a notification", |s| {
        yori_automation::state::button(s, "1 unread in the chat").is_some()
            && buttons(s) == [(1, false), (1, false)]
            && s["notifications"]["last"]["kind"] == "chat"
    });
    assert!(
        s["notifications"]["last"]["title"].as_str().is_some_and(|t| t.starts_with(&format!("{short} in "))),
        "{}",
        s["notifications"]
    );
    app.keep_task_shot("smoke", "closed");
    let studio_env = app.peers[studio].env.clone();
    let unread_at_studio = || {
        let (_, out, _) = chat_cli(&studio_env, &["chat", name, "--devices", "--json"]);
        out.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find_map(|o| o["unread"].as_u64())
    };
    assert_eq!(unread_at_studio(), Some(1), "the same person's other client counts it too");

    // Opened from a chat button, it is read, here and at studio.
    app.click_button(CHAT_BUTTON);
    app.until("read", |s| {
        shown(s)["shows"] == "open"
            && shown(s)["unread"] == 0
            && buttons(s) == [(0, true), (0, true)]
            && s["notifications"]["showing"].as_array().is_some_and(|n| n.is_empty())
    });
    wait_until(WAIT, "studio's count to go", || match unread_at_studio() {
        Some(0) => Ok(()),
        other => Err(other),
    });
    app.keep_task_shot("smoke", "chat");

    // The pressed button closes it.
    app.click_button(CHAT_BUTTON);
    app.until("closed by its button", |s| shown(s).is_null() && buttons(s) == [(0, false), (0, false)]);

    // In a window too narrow for the panel, opening it says why in the
    // footer, and the buttons stay.
    app.input(json!([{"type": "window", "action": "resize", "width": 960, "height": 900}]));
    app.until("the window narrowed", |s| s["window"]["width"].as_f64() == Some(960.0));
    app.click_button(CHAT_BUTTON);
    let s = app.until("closed, saying why", |s| {
        shown(s).is_null() && s["message"].as_str().is_some_and(|m| m.starts_with("make the window wider to chat"))
    });
    assert_eq!(buttons(&s), [(0, false), (0, false)]);
    let drawn = s["footer_drawn"].as_str().unwrap_or_default();
    assert!(drawn == "too narrow to chat" || drawn == s["message"], "the footer's words whole: {drawn:?}");
    app.keep_task_shot("smoke", "too-narrow");
}
