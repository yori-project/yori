//! An agent's **conversation** in the catalog: the
//! argv pieces an entry adds after its `start` to start an agent with an
//! id of Yori's making (`conversation`) and to resume it by that id
//! (`resume`), each with `{conversation}` for the id, as an argument of
//! its own, since the daemon takes a conversation only when its id is one
//! whole argument of the command. An entry has both, or neither.

use super::{Entry, Installed, Kind, start_argv};
use crate::language::messages::refusals;
use crate::language::{Said, Theirs};
use crate::model::run::Run;
use yori_client::Conversation;
use yori_proto::MAX_CONVERSATION_PROGRAM;

/// What stands for the id in a form.
const PLACEHOLDER: &str = "{conversation}";

/// An entry's two forms, each its argv pieces after `start`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forms {
    /// To start the agent with a new conversation under an id.
    pub new: Vec<String>,
    /// To resume the conversation with an id, in place of `new`.
    pub resume: Vec<String>,
}

/// Which of an entry's forms a start takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// A new conversation.
    New,
    /// Carrying one on.
    Resume,
}

/// An entry's forms as its file gives them, checked: an agent's, both
/// or neither, each with [`PLACEHOLDER`] once, as an argument of its own,
/// and the entry's id short enough for a daemon to take.
pub(super) fn checked(
    id: &str,
    kind: Kind,
    new: Option<Vec<String>>,
    resume: Option<Vec<String>>,
) -> Result<Option<Forms>, String> {
    let (new, resume) = match (new, resume) {
        (None, None) => return Ok(None),
        (Some(new), Some(resume)) => (new, resume),
        _ => return Err(format!("{id}: conversation and resume come together, or neither")),
    };
    if kind != Kind::Agent {
        return Err(format!("{id}: only an agent has a conversation"));
    }
    if id.len() > MAX_CONVERSATION_PROGRAM {
        return Err(format!("{id}: an agent with a conversation has an id of at most {MAX_CONVERSATION_PROGRAM}"));
    }
    for (name, form) in [("conversation", &new), ("resume", &resume)] {
        check_form(id, name, form, PLACEHOLDER)?;
    }
    Ok(Some(Forms { new, resume }))
}

/// Refuse a `form`, entry `id`'s `name`, that isn't argv pieces with
/// `placeholder` once, as one whole piece.
pub(super) fn check_form(id: &str, name: &str, form: &[String], placeholder: &str) -> Result<(), String> {
    if form.is_empty() || form.iter().any(|a| a.is_empty() || a.contains('\0')) {
        return Err(format!("{id}: {name} must be argv pieces"));
    }
    let whole = form.iter().filter(|a| *a == placeholder).count();
    let inside = form.iter().filter(|a| a.contains(placeholder)).count();
    if whole != 1 || inside != 1 {
        return Err(format!("{id}: {name} has {placeholder} once, as an argument of its own"));
    }
    Ok(())
}

/// `entry`'s argv on a machine where `installed` was found, with its
/// `form` for conversation `id`, through that machine's login shell as
/// [`start_argv`]. `None` while it isn't installed there, or when the
/// entry has no conversation.
pub fn conversation_argv(entry: &Entry, installed: &Installed, form: Form, id: &str) -> Option<Vec<String>> {
    let forms = entry.conversation.as_ref()?;
    let pieces = match form {
        Form::New => &forms.new,
        Form::Resume => &forms.resume,
    };
    let mut argv = start_argv(entry, installed, None)?;
    argv.extend(pieces.iter().map(|a| if a == PLACEHOLDER { id.to_string() } else { a.clone() }));
    Some(argv)
}

/// `entry` run on a machine where `installed` was found, with its `form`
/// for conversation `id` ([`conversation_argv`]), the conversation said
/// with it. `None` as for [`conversation_argv`].
pub fn conversation_run(entry: &Entry, installed: &Installed, form: Form, id: String) -> Option<Run> {
    let command = conversation_argv(entry, installed, form, &id)?;
    Some(Run::Conversation { command, conversation: Conversation { program: entry.id.clone(), id } })
}

/// A new conversation's id: a random UUID (version 4), as
/// the agents take one; why not, when the OS gives no random numbers.
pub fn new_id() -> Result<String, Said> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| refusals::no_random_numbers(Theirs::error(e)))?;
    Ok(uuid_v4(bytes))
}

/// `bytes` as a version 4 UUID: its version and variant bits set.
fn uuid_v4(mut bytes: [u8; 16]) -> String {
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

#[cfg(test)]
mod tests {
    use super::super::{Installed, parse};
    use super::*;

    const AGENT: &str = r##"[[program]]
id = "an-agent"
name = "An agent"
kind = "agent"
match = ["an-agent"]
detect = "an-agent"
start = ["an-agent", "--quiet"]
conversation = ["--session-id", "{conversation}"]
resume = ["--resume", "{conversation}"]
mark = { letters = "A", background = "#4CC38A", foreground = "#072116" }
"##;

    /// [`AGENT`] with its `conversation` and `resume` lines as given.
    fn with(conversation: &str, resume: &str) -> String {
        let lines: Vec<&str> =
            AGENT.lines().filter(|l| !l.starts_with("conversation") && !l.starts_with("resume")).collect();
        format!("{}\n{conversation}\n{resume}\n", lines.join("\n"))
    }

    #[test]
    fn an_agents_forms_take_the_id_as_an_argument_of_its_own_after_its_start() {
        let entry = parse(AGENT).unwrap().remove(0);
        let mut installed = Installed { shell: Some("/bin/sh".into()), ..Default::default() };
        installed.paths.insert("an-agent".into(), "/b/an-agent".into());
        let shell = ["/bin/sh", "-l", "-c", crate::model::catalog::POSIX_RUN, "sh", "/b/an-agent", "--quiet"];
        let argv = |form| conversation_argv(&entry, &installed, form, "0f3a").unwrap();
        assert_eq!(argv(Form::New), [&shell[..], &["--session-id", "0f3a"]].concat());
        assert_eq!(argv(Form::Resume), [&shell[..], &["--resume", "0f3a"]].concat());
        // Not installed there, or with no forms: none.
        assert_eq!(conversation_argv(&entry, &Installed::default(), Form::New, "0f3a"), None);
        let plain = parse(&with("", "")).unwrap().remove(0);
        assert_eq!(
            (plain.conversation.clone(), conversation_argv(&plain, &installed, Form::New, "0f3a")),
            (None, None)
        );
    }

    #[test]
    fn an_entry_with_one_form_or_its_id_not_a_whole_argument_is_refused() {
        let refused = |c: &str, r: &str| parse(&with(c, r)).unwrap_err();
        let both = "come together";
        assert!(refused(r#"conversation = ["--session-id", "{conversation}"]"#, "").contains(both));
        assert!(refused("", r#"resume = ["--resume", "{conversation}"]"#).contains(both));
        let whole = "as an argument of its own";
        assert!(
            refused(r#"conversation = ["--session-id={conversation}"]"#, r#"resume = ["{conversation}"]"#)
                .contains(whole)
        );
        assert!(refused(r#"conversation = ["--id"]"#, r#"resume = ["{conversation}"]"#).contains(whole));
        let twice = r#"resume = ["{conversation}", "{conversation}"]"#;
        assert!(refused(r#"conversation = ["{conversation}"]"#, twice).contains(whole));
        assert!(refused(r#"conversation = []"#, r#"resume = ["{conversation}"]"#).contains("argv pieces"));
        // A daemon takes a program of at most 32 characters.
        let long = AGENT.replace("id = \"an-agent\"", &format!("id = \"{}\"", "a".repeat(33)));
        assert!(parse(&long).unwrap_err().contains("at most 32"));
    }

    #[test]
    fn a_new_id_is_a_random_version_4_uuid() {
        assert_eq!(uuid_v4([0xff; 16]), "ffffffff-ffff-4fff-bfff-ffffffffffff");
        assert_eq!(uuid_v4([0; 16]), "00000000-0000-4000-8000-000000000000");
        let (a, b) = (new_id().unwrap(), new_id().unwrap());
        assert_ne!(a, b);
        assert_eq!((a.len(), &a[14..15]), (36, "4"));
    }
}
