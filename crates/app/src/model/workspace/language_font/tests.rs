use super::super::tests::connected;
use super::*;

fn asking(failed: Option<Said>) -> Step {
    Step::Asking { font: "Example Sans JP", bytes: 9_589_900, failed }
}

fn question(w: &Workspace) -> Option<String> {
    w.win().prompt.as_ref().map(|prompt| prompt.text.in_english())
}

#[test]
fn a_download_is_asked_for_once_and_a_yes_accepts_it() {
    let mut w = connected(None, vec![]);
    w.language_font.wait(Arc::default(), asking(None));
    w.ask_for_language_font();
    let asked = "English needs a font this system doesn't have. Download Example Sans JP (9.6 MB)?";
    assert_eq!(question(&w).as_deref(), Some(asked));
    w.answer(true);
    assert_eq!(w.language_font.step(), Some(&Step::Accepted));
    w.ask_for_language_font();
    assert_eq!(question(&w), None);
}

#[test]
fn a_no_is_an_answer_too_and_a_failure_says_why_and_asks_again() {
    let mut w = connected(None, vec![]);
    w.language_font.wait(Arc::default(), asking(Some("The download failed".into())));
    w.ask_for_language_font();
    assert!(question(&w).unwrap().starts_with("The download failed. English needs"));
    w.answer(false);
    assert_eq!(w.language_font.step(), Some(&Step::Declined));
}

#[test]
fn another_question_is_never_replaced_and_ours_goes_with_its_need() {
    let mut w = connected(None, vec![]);
    let other = Prompt {
        text: "another".into(),
        confirm: "yes".into(),
        dimmed: None,
        action: Asked::CloseWindow(w.layout.current()),
        pane: None,
    };
    w.win_mut().prompt = Some(other);
    w.language_font.wait(Arc::default(), asking(None));
    w.ask_for_language_font();
    assert_eq!(question(&w).as_deref(), Some("another"));
    w.win_mut().prompt = None;
    w.ask_for_language_font();
    assert!(question(&w).is_some_and(|text| text != "another"));
    w.language_font.done();
    w.ask_for_language_font();
    assert_eq!(question(&w), None);
}

#[test]
fn what_an_older_attempt_finds_is_ignored() {
    let mut font = LanguageFont::default();
    let first = font.wait(Arc::default(), Step::Looking);
    assert!(first.is_current());
    let second = font.go_to(Step::Downloading { font: "Example Sans JP", percent: 0 });
    assert!(!first.is_current() && second.is_current());
    font.downloaded(45);
    assert_eq!(font.footer().unwrap().in_english(), "Downloading Example Sans JP: 45%");
    font.done();
    assert!(!second.is_current());
}

#[test]
fn a_refusal_shows_over_the_download_and_the_download_over_the_rest() {
    let mut w = connected(None, vec![]);
    w.problems = vec!["a problem".into()];
    w.language_font.wait(Arc::default(), Step::Downloading { font: "Example Sans JP", percent: 45 });
    assert_eq!(w.footer_says().as_deref(), Some("Downloading Example Sans JP: 45%"));
    w.say("refused");
    assert_eq!(w.footer_says().as_deref(), Some("refused"));
}
