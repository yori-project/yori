//! Snippets in the language made for tests: their section of Settings, with
//! a snippet in the form and one being deleted, and in Jump anywhere.

use super::*;

/// The keys that save the form, named as the system names them.
const SAVE_KEYS: &str = if cfg!(target_os = "macos") { "⌘Enter" } else { "Ctrl+Enter" };
/// A snippet of one line and one of more than Jump anywhere shows.
const TWO: &str = "[[snippet]]\nid = \"one\"\nname = \"First\"\ncommand = \"echo a\"\n\n\
                   [[snippet]]\nid = \"many\"\nname = \"Second\"\ncommand = \"echo b\\necho c\\necho d\\necho e\"\n";

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_snippets() {
    let app = Smoke::with_settings("test_language_snippets", Some("language = \"qps-Ploc\"\n"), (1280.0, 900.0), &[]);
    app.until_ready();
    app.run("settings.open");
    let s = app.until("the settings tab", |s| s["settings"]["tab"].is_string() && s["focus"] == s["settings"]["tab"]);
    let sections: Vec<&Value> =
        s["buttons"].as_array().unwrap().iter().filter(|b| b["message"] == "settings.section").collect();
    let (left, ..) = rect(&sections[0]["rect"]);
    let place = yori_app::model::workspace::Section::ALL.iter().position(|section| section.as_str() == "snippets");
    app.click_rect(&sections[place.expect("the Snippets section")]["rect"]);
    let s = app.until("the section", |s| s["settings"]["section"] == "snippets");
    let file = s["snippets"]["file"].as_str().unwrap().to_string();
    // "Secon" is typed in Jump anywhere, which draws the rest of the name, "d", apart.
    let planted = [
        file.as_str(),
        "↑↓",
        "↵",
        SAVE_KEYS,
        "Secon",
        "d",
        "First",
        "Second",
        "echo a",
        "echo b",
        "echo c",
        "echo d",
        "echo e",
    ];
    let drawn = |message: &str, texts: Vec<Value>| {
        assert!(texts.iter().any(|text| text["message"] == message), "{message}: {texts:?}");
        assert_words_from_packs(&texts, &planted);
        app.keep_shot(message);
    };
    drawn("snippets.none_yet", page_texts(&app, left));

    std::fs::write(app.config.join("snippets.toml"), TWO).unwrap();
    app.until("the snippets read", |s| s["snippets"]["items"].as_array().is_some_and(|all| all.len() == 2));
    drawn("snippets.more_lines", page_texts(&app, left));

    click_message(&app, "snippets.new");
    app.until("the form", |s| s["snippets"]["form"].is_object());
    drawn("snippets.command", page_texts(&app, left));
    app.key("cmd-enter");
    app.until("told what is missing", |s| s["snippets"]["form"]["error"].is_string());
    drawn("snippets.needs_name", page_texts(&app, left));
    click_message(&app, "words.cancel");
    app.until("the list again", |s| s["snippets"]["form"].is_null());

    click_message(&app, "snippets.delete_named");
    app.until("the question", |s| s["prompt"].is_object());
    drawn("snippets.delete_question", texts_from(&app, "snippets.delete_question"));
    app.key("escape");
    app.until("no question", |s| s["prompt"].is_null());

    app.key("cmd-k");
    app.type_text("Secon");
    app.until("the snippet found", |s| jump_items(s).first().is_some_and(|item| item["id"] == "many"));
    let texts = all_texts(&app);
    let typed = texts.iter().position(|text| text["text"] == "Secon").expect("what was typed");
    drawn("snippets.run_key", texts[typed..].to_vec());
}
