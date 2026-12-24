//! The smoke checks of the app's languages: `languages`, a person's own pack
//! read as they edit it, and those in the language made for tests, in which
//! every word drawn must come from a pack: `test_language` (the footer),
//! `test_language_window` (the sidebar, tabs and pane bars),
//! `test_language_settings`, `test_language_jump`,
//! `test_language_sharing` (the Share dialog, a person's card and the chat),
//! and those of `languages/`.

#[path = "languages/files.rs"]
mod files;
#[path = "languages/machines.rs"]
mod machines;

use super::*;

const JAPANESE: &str = "name = \"日本語\"\n\n[footer]\nproblems = \"設定ファイルに問題が{count}件あります\"\n";
/// Two lines Yori doesn't know: two problems for the footer to count.
const TWO_PROBLEMS: &str = "nothing_a = 1\nnothing_b = 1\n";

fn write_japanese(app: &Smoke, text: &str) {
    std::fs::write(app.config.join("languages/ja.toml"), text).unwrap();
}

/// The person's pack is used at once and again as it changes, a file broken
/// half way keeps what it said, and taking the setting out brings English
/// back; all with no restart.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn languages() {
    let app = Smoke::with_settings("languages", Some(TWO_PROBLEMS), (960.0, 640.0), &[]);
    let s = app.until_ready();
    assert_eq!(s["footer"], "2 problems in your settings files");
    write_japanese(&app, JAPANESE);
    app.edit_settings(&format!("language = \"ja\"\n{TWO_PROBLEMS}"));
    let s = app.until("the footer in Japanese", |s| s["footer"] == "設定ファイルに問題が2件あります");
    assert_eq!(s["language"], json!({"chosen": "ja", "name": "日本語", "own_file": true}));
    app.run("window.new");
    app.until("a second window", |s| s["windows"].as_array().is_some_and(|all| all.len() == 2));
    let windows: Vec<Value> = app.state()["windows"].as_array().unwrap().iter().map(|w| w["id"].clone()).collect();
    let drawn_in_both = |words: &str| {
        for window in &windows {
            wait_until(WAIT, "the words in each window", || {
                let s = app.ask(json!({"cmd": "state", "window": window, "texts": true}));
                let texts = s["texts"].as_array().unwrap();
                let drawn = |text: &Value| {
                    text["message"] == "footer.problems"
                        && words.starts_with(text["text"].as_str().unwrap().trim_end_matches('…'))
                };
                if texts.iter().any(drawn) { Ok(()) } else { Err(Seen(format!("{texts:?}"))) }
            });
        }
    };
    drawn_in_both("設定ファイルに問題が2件あります");

    write_japanese(&app, &JAPANESE.replace("問題が", "誤りが"));
    app.until("the words as edited", |s| s["footer"] == "設定ファイルに誤りが2件あります");
    drawn_in_both("設定ファイルに誤りが2件あります");
    write_japanese(&app, "name = \"日本");
    let s = app.until("a third problem", |s| problems(s).len() == 3);
    assert_eq!(s["footer"], "設定ファイルに誤りが3件あります", "what the file said stays");
    write_japanese(&app, JAPANESE);
    app.until("the file repaired in place", |s| s["footer"] == "設定ファイルに問題が2件あります");

    app.run("settings.open");
    write_japanese(&app, &format!("{JAPANESE}\n[commands]\nsettings = \"設定\"\n"));
    let titled = |s: &Value, title: &str| s["windows"].as_array().unwrap().iter().any(|w| w["title"] == title);
    app.until("a window titled in Japanese", |s| titled(s, "設定"));

    app.edit_settings(TWO_PROBLEMS);
    app.until("the window titled in English", |s| titled(s, "Settings"));
    let s = app.until("English again", |s| s["footer"] == "2 problems in your settings files");
    assert_eq!(s["language"]["chosen"], "en");
}

/// The footer, with something to say and without, in the language made from
/// English for tests.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language() {
    let app = Smoke::with_settings("test_language", Some("language = \"qps-Ploc\"\n"), (960.0, 640.0), &[]);
    app.until_ready();
    let s = app.state();
    let name = s["sidebar"]["machine"]["name"].as_str().expect("this machine's name").to_string();
    let planted = [&yori_app::model::presence::two_initials(&name), "Yori", &format!("v{}", env!("CARGO_PKG_VERSION"))];
    assert_words_from_packs(&footer_texts(&app), &planted);
    app.edit_settings(&format!("language = \"qps-Ploc\"\n{TWO_PROBLEMS}"));
    app.until("the problems", |s| s["footer"].as_str().is_some_and(|f| f.starts_with('⟦')));
    let texts = footer_texts(&app);
    assert!(texts.iter().any(|text| text["message"] == "footer.problems"), "{texts:?}");
    assert_words_from_packs(&texts, &planted);
}

/// The sidebar, the tabs and the panes' bars and notes, in the same language,
/// with what a hover says of each.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_window() {
    let app = Smoke::with_settings("test_language_window", Some("language = \"qps-Ploc\"\n"), (1280.0, 900.0), &[]);
    app.until_ready();
    app.run("pane.split-right");
    app.until("two shells at their prompts", |s| {
        let shown = shown(s);
        shown.len() == 2 && shown.iter().all(|p| p["rows"][0].as_str().is_some_and(|row| row.starts_with('$')))
    });
    app.type_text("exit 3");
    app.key("enter");
    let exited = |p: &&Value| p["note"].as_str().is_some_and(|note| note.contains('3'));
    app.until("the exit said", |s| s["panes"].as_array().is_some_and(|all| all.iter().any(|p| exited(&p))));
    app.run("tab.new");
    let s = app.until("a second tab", |s| s["tabs"].as_array().is_some_and(|all| all.len() == 2));
    let planted = names_in(&s);
    let planted: Vec<&str> = planted.iter().map(String::as_str).collect();
    assert_words_from_packs(&all_texts(&app), &planted);
    app.run("tab.select-1");
    let texts = all_texts(&app);
    assert!(texts.iter().any(|text| text["message"] == "panes.exited_with"), "{texts:?}");
    assert_words_from_packs(&texts, &planted);
    app.run("sidebar.toggle");
    assert_words_from_packs(&all_texts(&app), &planted);
}

/// The names in `state` drawn as they are in every language: the machine's,
/// its sessions', its programs' and folders', people's initials, and the keys of Jump anywhere.
fn names_in(state: &Value) -> Vec<String> {
    let machine = state["sidebar"]["machine"]["name"].as_str().expect("this machine's name");
    let mut names = vec![machine.to_string(), yori_app::model::presence::two_initials(machine)];
    names.extend(["yori", "y", "Yori", "sh", "~", "3", "Ctrl+Shift+K"].map(str::to_string));
    names.push(format!("v{}", env!("CARGO_PKG_VERSION")));
    let named = |from: &Value, keys: &[&str]| -> Vec<String> {
        let all = from.as_array().expect("a list").iter();
        all.flat_map(|one| keys.iter().filter_map(|key| one[*key].as_str().map(str::to_string))).collect()
    };
    names.extend(named(&state["sidebar"]["sessions"], &["name"]));
    names.extend(named(&state["panes"], &["title", "folder_short"]));
    names.extend(values_of(state, &["initial"]));
    names
}

/// The settings tab's own sections, in the same language.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_settings() {
    let app = Smoke::with_settings("test_language_settings", Some("language = \"qps-Ploc\"\n"), (1280.0, 900.0), &[]);
    app.until_ready();
    app.run("settings.open");
    let s = app.until("the settings tab and the daemon's version", |s| {
        s["settings"]["tab"].is_string()
            && s["focus"] == s["settings"]["tab"]
            && s["settings"]["machines"]["this"]["version"]["shown"].is_string()
    });
    let file = s["settings"]["file"].as_str().unwrap().to_string();
    let values = &s["settings"]["values"];
    let size = |key: &str| values[key].as_f64().expect("a size").to_string();
    let (terminal_size, ui_size) = (size("terminal_font_size"), size("ui_font_size"));
    let mut planted = vec![file.as_str(), &terminal_size, &ui_size, "Yori"];
    let machines = &s["settings"]["machines"];
    planted.extend(
        [&machines["app"]["shown"], &machines["this"]["version"]["shown"]].map(|v| v.as_str().expect("a version")),
    );
    let names = ["terminal_font", "bell_sound", "needs_you_sound", "finished_sound"];
    planted.extend(names.iter().filter_map(|key| values[*key].as_str()));
    planted.extend(yori_app::model::ui_font::UiFont::ALL.iter().map(|font| font.name()));
    planted.extend(s["settings"]["themes"].as_array().unwrap().iter().filter_map(|theme| theme["name"].as_str()));
    // Every agent is offered until the machine says which it has.
    let (catalog, _) = yori_app::model::catalog::Catalog::load(None);
    planted.extend(catalog.agents().map(|agent| agent.name.as_str()));
    for (n, section) in ["general", "appearance", "terminal", "agents"].into_iter().enumerate() {
        let s = app.state();
        let sections: Vec<&Value> =
            s["buttons"].as_array().unwrap().iter().filter(|b| b["message"] == "settings.section").collect();
        app.click_rect(&sections[n]["rect"]);
        app.until("the section", |s| s["settings"]["section"] == section);
        let (left, ..) = rect(&sections[0]["rect"]);
        assert_words_from_packs(&page_texts(&app, left), &planted);
    }
}

/// Jump anywhere's commands, in the same language: found by their ids, as by
/// their English.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_jump() {
    let app = Smoke::with_settings("test_language_jump", Some("language = \"qps-Ploc\"\n"), (1280.0, 900.0), &[]);
    app.until_ready();
    app.key("cmd-k");
    app.until("Jump anywhere open", |s| s["jump"].is_object());
    let hint = all_texts(&app).into_iter().find(|text| text["message"] == "jump.hint");
    assert!(hint.is_some_and(|hint| hint["text"].as_str().unwrap().starts_with('⟦')), "the field's hint");
    for query in ["pane.split", "Split right"] {
        app.key("cmd-k");
        app.until("Jump anywhere closed", |s| s["jump"].is_null());
        app.key("cmd-k");
        app.type_text(query);
        let s = app.until("the command found", |s| {
            s["jump"]["query"] == query && jump_items(s).iter().any(|i| i["id"] == "pane.split-right")
        });
        let items = jump_items(&s);
        let rows: Vec<&Value> =
            items.iter().copied().filter(|i| i["kind"] == "command" && i["rect"].is_object()).collect();
        let planted: Vec<&str> = rows.iter().filter_map(|i| i["key"].as_str()).collect();
        let texts: Vec<Value> = all_texts(&app).into_iter().filter(|t| rows.iter().any(|r| overlap(t, r))).collect();
        assert!(texts.iter().any(|t| t["from"] == "message"), "a command drawn: {texts:?}");
        assert_words_from_packs(&texts, &planted);
    }
}

/// The Share dialog with a key code out, the card of someone in the session,
/// and the session's chat with its people, in the same language.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_sharing() {
    let settings = Some("language = \"qps-Ploc\"\n");
    let mut app = Smoke::with_settings("test_language_sharing", settings, (1440.0, 900.0), &[]);
    app.input(json!([{"type": "focus", "focused": true}]));
    let s = app.until_ready();
    let pane = focused(&s).expect("the first pane");
    let id = |key: &str| pane[key].as_str().expect("this machine's session").to_string();
    let (session, terminal) = (yori_client::SessionId::new(id("session")), TerminalId::new(id("terminal")));
    let (kai, host) = app.add_member_here("kai", &session, yori_client::Role::Editor);
    let _looking = app.peers[kai].watch_on(&host, &terminal, true);

    app.run("session.share");
    app.until("kai with access", |s| s["share"]["people"].as_array().is_some_and(|all| all.len() == 2));
    click_message(&app, "sharing.make_code");
    let s = app.until("a key code", |s| s["share"]["code"].is_object());
    let planted = [names_in(&s), values_of(&s["share"], &["name", "initials", "line"])].concat();
    // A key code is drawn a word at a time.
    let code = s["share"]["code"]["code"].as_str().unwrap().split('-').map(str::to_string).collect();
    let planted = [planted, fingerprints_drawn(&s["share"]), code].concat();
    assert_words_from_packs(&texts_from(&app, "sharing.title"), &borrowed(&planted));
    app.key("escape");

    let avatar = |s: &Value| {
        let people = s["panes"][0]["bar"]["members"].as_array().cloned().unwrap_or_default();
        people.into_iter().find(|one| one["name"] == "kai")
    };
    let s = app.until("kai on the pane's bar", |s| s["share"].is_null() && avatar(s).is_some());
    app.click_rect(&avatar(&s).unwrap()["rect"]);
    let s = app.until("kai's card", |s| s["person_card"]["card"]["name"] == "kai");
    let card = &s["person_card"]["card"];
    let line = card["line"].as_str().unwrap();
    assert!(line.starts_with('⟦'), "{card}");
    let texts = all_texts(&app);
    assert!(texts.iter().any(|text| text["message"] == "sharing.key"), "the card drawn: {texts:?}");
    let planted = [names_in(&s), values_of(&s["person_card"], &["name", "initials", "machine_name"])].concat();
    let planted = [planted, fingerprints_drawn(&s["person_card"])].concat();
    for text in &texts {
        assert_from_packs(text, &borrowed(&planted));
    }
    app.key("escape");

    let theirs = json!({"fingerprint": app.peers[kai].fingerprint});
    let theirs = [vec!["kai".to_string()], fingerprints_drawn(&theirs)].concat();
    app.run("chat.toggle");
    app.until("in the chat this home opened", |s| s["chat"]["shown"]["can_write"] == true);
    app.type_text("hello");
    app.key("enter");
    let s = app.until("the message in the chat", |s| {
        let rows = s["chat"]["shown"]["rows"].as_array().cloned().unwrap_or_default();
        rows.iter().any(|row| row["bubbles"][0]["text"] == "hello" && row["bubbles"][0]["note"].is_null())
    });
    let planted = [planted_in_chat(&s), theirs.clone()].concat();
    assert_words_from_packs(&all_texts(&app), &borrowed(&planted));
    click_message(&app, "chat.people_and_devices");
    let s = app.until("its people", |s| s["chat"]["shown"]["view"] == "people");
    let planted = [planted_in_chat(&s), theirs.clone()].concat();
    assert_words_from_packs(&all_texts(&app), &borrowed(&planted));
}

/// The names, times, messages and keys the chat panel of `state` draws.
fn planted_in_chat(state: &Value) -> Vec<String> {
    let chat = &state["chat"];
    let words = values_of(chat, &["name", "session_name", "time", "text", "initials"]);
    let keys = ["↑", "↵", "⇧↵"].map(str::to_string).to_vec();
    [names_in(state), words, fingerprints_drawn(chat), keys].concat()
}

/// Click the button whose label is the message `name`.
fn click_message(app: &Smoke, name: &str) {
    let has = |s: &Value| s["buttons"].as_array().and_then(|all| all.iter().find(|b| b["message"] == name).cloned());
    let s = app.until(name, |s| has(s).is_some());
    app.click_rect(&has(&s).unwrap()["rect"]);
}

/// The words `state` gives under any of `keys`, however deep.
fn values_of(state: &Value, keys: &[&str]) -> Vec<String> {
    match state {
        Value::Object(fields) => {
            let own = fields.iter().filter(|(key, _)| keys.contains(&key.as_str()));
            let own = own.filter_map(|(_, value)| value.as_str().map(str::to_string));
            own.chain(fields.values().flat_map(|value| values_of(value, keys))).collect()
        }
        Value::Array(all) => all.iter().flat_map(|value| values_of(value, keys)).collect(),
        _ => Vec::new(),
    }
}

/// The fingerprints in `state` as they are drawn: their two ends.
fn fingerprints_drawn(state: &Value) -> Vec<String> {
    let whole = values_of(state, &["fingerprint"]);
    whole.iter().map(|key| format!("{}…{}", &key[..4], &key[key.len() - 4..])).collect()
}

fn borrowed(words: &[String]) -> Vec<&str> {
    words.iter().map(String::as_str).collect()
}

/// The texts drawn from the message `first` on: a dialog's, which is drawn
/// last.
fn texts_from(app: &Smoke, first: &str) -> Vec<Value> {
    let texts = all_texts(app);
    let at = texts.iter().position(|text| text["message"] == first);
    texts[at.unwrap_or_else(|| panic!("no {first}: {texts:?}"))..].to_vec()
}

/// Every text drawn, once the frames asked for are.
fn all_texts(app: &Smoke) -> Vec<Value> {
    app.until_drawn();
    let s = app.ask(json!({"cmd": "state", "texts": true}));
    s["texts"].as_array().expect("a harness build lists its texts").clone()
}

/// The settings page's texts: from its title down, right of `left`.
fn page_texts(app: &Smoke, left: f64) -> Vec<Value> {
    let texts = all_texts(app);
    let titles = texts.iter().filter(|text| text["message"] == "commands.settings");
    let top_of = |text: &&Value| rect(&text["rect"]).1;
    let title = titles.max_by(|one, other| top_of(one).total_cmp(&top_of(other))).expect("the page's title");
    let (_, top, _, _) = rect(&title["rect"]);
    let on_page = |text: &&Value| {
        let (x, y, _, _) = rect(&text["rect"]);
        x >= left && y >= top
    };
    let page: Vec<Value> = texts.iter().filter(on_page).cloned().collect();
    assert!(page.len() >= 10, "a page of words: {page:?}");
    page
}

/// Every text drawn level with the settings button and left of it: the
/// footer's.
fn footer_texts(app: &Smoke) -> Vec<Value> {
    let s = app.ask(json!({"cmd": "state", "texts": true}));
    let buttons = s["buttons"].as_array().unwrap();
    let settings = buttons.iter().find(|b| b["message"] == "footer.settings").expect("found by its message");
    let (right, top, _, height) = rect(&settings["rect"]);
    let texts = s["texts"].as_array().expect("a harness build lists its texts");
    let footer: Vec<Value> = texts
        .iter()
        .filter(|text| {
            let (x, y, _, h) = rect(&text["rect"]);
            let middle = y + h / 2.0;
            x < right && middle > top && middle < top + height
        })
        .cloned()
        .collect();
    assert!(footer.len() >= 2, "the avatar's initials and the status: {footer:?}");
    footer
}

/// `text` and, all the way down, the values put into it.
fn parts(text: &Value) -> Vec<&Value> {
    let values = text["values"].as_array().into_iter().flatten().flat_map(parts);
    std::iter::once(text).chain(values).collect()
}

/// Every word of `texts` is a pack's, or one of `planted`: names and numbers
/// the same in every language.
fn assert_words_from_packs(texts: &[Value], planted: &[&str]) {
    for text in texts {
        assert_from_packs(text, planted);
        assert!(text["cut"] == false || text["tooltip"] == true, "cut, and nothing says the rest: {text}");
    }
    for (n, one) in texts.iter().enumerate() {
        for other in &texts[n + 1..] {
            assert!(!overlap(one, other), "{one} is drawn over {other}");
        }
    }
}

/// `text` and what is in it is a pack's, or one of `planted`.
fn assert_from_packs(text: &Value, planted: &[&str]) {
    for part in parts(text) {
        assert_ne!(part["from"], "unmoved", "English still in the code: {text}");
        let words = part["text"].as_str().unwrap();
        // An empty field draws no words.
        let known = words.is_empty() || planted.contains(&words);
        assert!(part["from"] != "theirs" || known, "nobody's words: {part}");
    }
}

/// Whether they share more than the rounding of where they meet.
fn overlap(one: &Value, other: &Value) -> bool {
    const ROUNDING: f64 = 0.1;
    let (a, b) = (rect(&one["rect"]), rect(&other["rect"]));
    let shared = |from: f64, length: f64, other_from: f64, other_length: f64| {
        (from + length).min(other_from + other_length) - from.max(other_from)
    };
    shared(a.0, a.2, b.0, b.2) > ROUNDING && shared(a.1, a.3, b.1, b.3) > ROUNDING
}
