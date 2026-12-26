use super::super::{Catalog, parse};
use super::*;
use yori_client::Conversation;

fn stand_in(more: &str) -> Result<Entry, String> {
    let entry = format!(
        "[[program]]\nid = \"yori-fake-agent\"\nname = \"Fake\"\nkind = \"agent\"\nmatch = [\"fake\"]\n\
         detect = \"fake\"\nstart = [\"fake\"]\nmark = {{ letters = \"Y\", background = \"#4CC38A\", \
         foreground = \"#072116\" }}\n{more}\n"
    );
    parse(&entry).map(|mut entries| entries.remove(0))
}

fn argv(run: Run) -> Vec<String> {
    run.into_parts().0.unwrap()
}

fn started(entry: &Entry, prompt: &str) -> Vec<String> {
    argv(started_on(entry, Run::Command(vec!["fake".into()]), prompt).unwrap())
}

#[test]
fn a_prompt_is_one_whole_argument_however_it_reads() {
    let entry = stand_in(r#"prompt = ["--", "{prompt}"]"#).unwrap();
    for prompt in ["fix the tests", "--help", "mcp", "a\n'b' \"$c\"\n", "{prompt}"] {
        assert_eq!(started(&entry, prompt), ["fake", "--", prompt]);
    }
}

#[test]
fn a_prompt_of_one_word_is_padded_only_where_the_entry_asks_for_it() {
    let entry = stand_in("prompt = [\"--\", \"{prompt}\"]\nprompt_pad_single_word = true").unwrap();
    assert_eq!(started(&entry, "mcp"), ["fake", "--", "mcp "]);
    for prompt in ["fix it", "a\tb", "a\nb"] {
        assert_eq!(started(&entry, prompt), ["fake", "--", prompt]);
    }
    assert_eq!(
        started(&entry, "\u{ff11}\u{3000}\u{ff12}")[2],
        "\u{ff11}\u{3000}\u{ff12} ",
        "only an ASCII space splits"
    );
}

#[test]
fn a_prompt_goes_after_the_conversation_which_stays_the_runs() {
    let entry = stand_in(r#"prompt = ["--prompt-interactive", "{prompt}"]"#).unwrap();
    let conversation = Conversation { program: "yori-fake-agent".into(), id: "7c9e".into() };
    let command = ["fake", "--session-id", "7c9e"].map(String::from).to_vec();
    let run = Run::Conversation { command, conversation: conversation.clone() };
    let (command, kept) = started_on(&entry, run, "go on").unwrap().into_parts();
    assert_eq!(command.unwrap(), ["fake", "--session-id", "7c9e", "--prompt-interactive", "go on"]);
    assert_eq!(kept, Some(conversation));
}

#[test]
fn an_entry_without_one_and_a_login_shell_cant_be_started_on_a_prompt() {
    let without = stand_in("").unwrap();
    assert!(started_on(&without, Run::Command(vec!["fake".into()]), "x").is_none());
    let with = stand_in(r#"prompt = ["{prompt}"]"#).unwrap();
    assert!(started_on(&with, Run::Shell, "x").is_none());
}

#[test]
fn a_form_is_checked() {
    for bad in [
        r#"prompt = []"#,
        r#"prompt = ["--"]"#,
        r#"prompt = ["--", ""]"#,
        r#"prompt = ["--prompt={prompt}"]"#,
        r#"prompt = ["{prompt}", "{prompt}"]"#,
        "prompt = [\"a\\u0000\", \"{prompt}\"]",
        "prompt_pad_single_word = true",
        r#"prompt = "{prompt}""#,
    ] {
        assert!(stand_in(bad).is_err(), "{bad}");
    }
    let tool = "[[program]]\nid = \"t\"\nname = \"T\"\nkind = \"tool\"\nmatch = [\"t\"]\nprompt = [\"{prompt}\"]\n\
                mark = { letters = \"T\", background = \"#4CC38A\", foreground = \"#072116\" }\n";
    assert!(parse(tool).unwrap_err().contains("only an agent"));
}

#[test]
fn the_shipped_agents_start_on_a_prompt_as_each_was_seen_to_take_one() {
    let catalog = Catalog::shipped();
    let of = |id: &str| started(catalog.get(id).unwrap(), "mcp")[1..].to_vec();
    assert_eq!(of("claude-code"), ["--", "mcp "]);
    assert_eq!(of("codex"), ["--", "mcp"]);
    assert_eq!(of("antigravity"), ["--prompt-interactive", "mcp"]);
    let others = catalog.agents().filter(|e| e.prompt.is_some()).count();
    assert_eq!(others, 3, "one not seen to take a prompt safely isn't started on one");
}
