use super::*;

const COMMAND: &str = "/bin/sh -c exec yori-fake-agent status";

fn passes(part: Value) -> bool {
    wrong_with(&part, &["laptop", "api"], &[COMMAND]).is_none()
}

#[test]
fn a_name_a_key_a_path_or_a_measure_is_no_languages() {
    for words in [
        "laptop",
        "LAPTOP",
        "api/1",
        "LA",
        "Ctrl+Shift+K",
        "⇧⌘K",
        "/tmp/x/settings.toml",
        "12 ms",
        "<1 ms",
        "0.1.31 (d647ca1)",
        "925d…7f47",
        "925d 240c 00f1 7f47",
        "/bin/sh -c exec yori-f…",
        "↑↓",
        "",
    ] {
        assert!(passes(json!({"text": words, "from": "theirs"})), "{words:?}");
    }
}

#[test]
fn an_untranslated_word_is_said_wherever_it_is() {
    for words in ["Open", "off", "lap", "API keys", "Ctrl+click opens it", "Ctrl+", "12 files", "agent", "exec", "face"]
    {
        assert!(!passes(json!({"text": words, "from": "theirs"})), "{words:?}");
        let inside = json!({"text": words, "from": "message", "values": [{"text": words, "from": "theirs"}]});
        assert!(!passes(inside), "{words:?} in a message");
    }
    assert!(!passes(json!({"text": "laptop", "from": "as_sent"})), "a daemon's own words");
}

#[test]
fn yoris_words_cut_short_need_the_rest_in_a_tooltip() {
    let cut = |from: &str, tooltip: bool| json!({"text": "laptop", "from": from, "cut": true, "tooltip": tooltip});
    assert!(!passes(cut("message", false)));
    assert!(passes(cut("message", true)) && passes(cut("theirs", false)));
}
