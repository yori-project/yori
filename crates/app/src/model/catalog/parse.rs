//! Parsing and validation for catalog TOML files.

#[path = "instructions.rs"]
mod instructions;

use super::{Entry, Kind, Mark, conversation, matching, prompt};
use crate::model::snippets::SHELL;
use crate::model::theme::Rgba;
pub use instructions::{AgentSettings, Instructions};
use serde::Deserialize;

/// The placeholders a `remote` form may have.
const REMOTE_PLACEHOLDERS: [&str; 3] = ["{ssh}", "{port}", "{folder}"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    program: Vec<RawEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEntry {
    id: String,
    name: String,
    kind: Kind,
    #[serde(rename = "match", default)]
    matches: Vec<String>,
    #[serde(default)]
    match_ext: Vec<String>,
    #[serde(default)]
    detect: Option<String>,
    #[serde(default)]
    start: Vec<String>,
    mark: RawMark,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    remote: Option<Vec<String>>,
    #[serde(default)]
    conversation: Option<Vec<String>>,
    #[serde(default)]
    resume: Option<Vec<String>>,
    #[serde(default)]
    prompt: Option<Vec<String>>,
    #[serde(default)]
    prompt_pad_single_word: bool,
    #[serde(default)]
    instructions: Option<instructions::Raw>,
    #[serde(default)]
    settings: Option<instructions::RawSettings>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMark {
    letters: String,
    background: String,
    foreground: String,
}

/// Parse a catalog file's entries, every one checked.
pub fn parse(text: &str) -> Result<Vec<Entry>, String> {
    let file: File = toml::from_str(text).map_err(|e| e.message().trim().to_string())?;
    file.program.into_iter().map(RawEntry::check).collect()
}

/// Returns `(display_name, instructions)` for every agent in `text` that
/// declares a global instructions file.
pub fn agent_instructions(text: &str) -> Result<Vec<(String, Instructions)>, String> {
    let file: File = toml::from_str(text).map_err(|e| e.message().trim().to_string())?;
    let mut out = Vec::new();
    for raw in file.program {
        let id = check_id(raw.id)?;
        let name = check_display_name(&id, raw.name)?;
        if let Some(inst) = instructions::checked(&id, raw.kind, raw.instructions)? {
            out.push((name, inst));
        }
    }
    Ok(out)
}

/// Returns `(display_name, settings)` for every agent in `text` that declares
/// default JSON settings to merge on install.
pub fn agent_settings(text: &str) -> Result<Vec<(String, AgentSettings)>, String> {
    let file: File = toml::from_str(text).map_err(|e| e.message().trim().to_string())?;
    let mut out = Vec::new();
    for raw in file.program {
        let id = check_id(raw.id)?;
        let name = check_display_name(&id, raw.name)?;
        if let Some(settings) = instructions::checked_settings(&id, raw.kind, raw.settings)? {
            out.push((name, settings));
        }
    }
    Ok(out)
}

/// A command or program name: letters, digits and `._+-`, not starting
/// with `-`, at most 64 bytes (it is passed to `command -v`, and compared
/// with what the daemon reports).
pub(in crate::model) fn is_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && !s.starts_with('-')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
}

impl RawEntry {
    fn check(self) -> Result<Entry, String> {
        let id = check_id(self.id)?;
        let name = check_display_name(&id, self.name)?;
        check_matchers(&id, self.kind, &self.matches, &self.match_ext)?;
        check_launch(&id, self.kind, self.detect.as_deref(), &self.start)?;
        let mark = check_mark(&id, self.mark)?;
        check_icon_name(&id, self.icon.as_deref())?;
        check_optional_remote(&id, self.kind, self.remote.as_deref())?;
        instructions::checked_settings(&id, self.kind, self.settings)?;
        let conversation = check_agent_extras(&id, self.kind, self.conversation, self.resume, self.instructions)?;
        let prompt = prompt::checked(&id, self.kind, self.prompt, self.prompt_pad_single_word)?;
        Ok(Entry {
            id,
            name,
            kind: self.kind,
            matches: self.matches,
            match_exts: self.match_ext,
            detect: self.detect,
            start: self.start,
            mark,
            icon: self.icon,
            remote: self.remote,
            conversation,
            prompt,
        })
    }
}

fn check_optional_remote(id: &str, kind: Kind, remote: Option<&[String]>) -> Result<(), String> {
    if let Some(remote) = remote {
        check_remote(id, kind, remote)?;
    }
    Ok(())
}

fn check_agent_extras(
    id: &str,
    kind: Kind,
    conv: Option<Vec<String>>,
    resume: Option<Vec<String>>,
    raw_inst: Option<instructions::Raw>,
) -> Result<Option<conversation::Forms>, String> {
    instructions::checked(id, kind, raw_inst)?;
    conversation::checked(id, kind, conv, resume)
}

fn check_id(id: String) -> Result<String, String> {
    if id.is_empty() || id.len() > 64 || !id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(format!("{id:?} isn't an id: lower-case letters, digits and -"));
    }
    if id == SHELL {
        return Err(format!("{id:?} isn't an id: a snippet's target says a shell with it"));
    }
    Ok(id)
}

fn check_display_name(id: &str, raw: String) -> Result<String, String> {
    let name = raw.trim().to_string();
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err(format!("{id}: its name must be 1 to 64 characters, none a control character"));
    }
    Ok(name)
}

fn check_icon_name(id: &str, icon: Option<&str>) -> Result<(), String> {
    if let Some(icon) = icon
        && (icon.is_empty() || icon.contains('/') || icon.contains('\\') || icon.starts_with('.'))
    {
        return Err(format!("{id}: icon is a file name in assets/icons/"));
    }
    Ok(())
}

fn check_matchers(id: &str, kind: Kind, matches: &[String], match_ext: &[String]) -> Result<(), String> {
    if !matches.iter().all(|m| is_name(m)) {
        return Err(format!("{id}: match must list program names"));
    }
    if !match_ext.iter().all(|e| matching::is_ext(e)) {
        return Err(format!("{id}: match_ext must list lowercase file extensions"));
    }
    match kind {
        Kind::Tool if matches.is_empty() && match_ext.is_empty() => {
            Err(format!("{id}: match or match_ext must name something"))
        }
        Kind::Agent | Kind::Editor if matches.is_empty() => Err(format!("{id}: match must list program names")),
        _ => Ok(()),
    }
}

fn check_launch(id: &str, kind: Kind, detect: Option<&str>, start: &[String]) -> Result<(), String> {
    if kind == Kind::Tool {
        if detect.is_some() {
            return Err(format!("{id}: a tool isn't detected by command -v"));
        }
        if !start.is_empty() {
            return Err(format!("{id}: a tool isn't started from the catalog"));
        }
        return Ok(());
    }
    if !detect.is_some_and(is_name) {
        return Err(format!("{id}: detect must be a command name"));
    }
    if start.is_empty() || start.iter().any(|a| a.is_empty() || a.contains('\0')) {
        return Err(format!("{id}: start must be its argv"));
    }
    Ok(())
}

fn check_mark(id: &str, raw: RawMark) -> Result<Mark, String> {
    let n = raw.letters.chars().count();
    if !(1..=2).contains(&n) || raw.letters.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(format!("{id}: a mark has one or two letters"));
    }
    let colour = |s: &str| Rgba::parse(s).ok_or_else(|| format!("{id}: {s:?} isn't a colour (#RRGGBB)"));
    Ok(Mark::own(&raw.letters, colour(&raw.background)?, colour(&raw.foreground)?))
}

/// An editor's `remote` form is its argv, with `{ssh}` and `{folder}`
/// each once and `{port}` at most once, and no other placeholder.
pub(super) fn check_remote(id: &str, kind: Kind, remote: &[String]) -> Result<(), String> {
    if kind != Kind::Editor {
        return Err(format!("{id}: only an editor has a remote form"));
    }
    if remote.is_empty() || remote.iter().any(|a| a.is_empty() || a.contains('\0')) {
        return Err(format!("{id}: remote must be its argv"));
    }
    check_remote_counts(id, remote)?;
    for a in remote {
        check_remote_placeholders(id, a)?;
    }
    if remote[0].contains('{') {
        return Err(format!("{id}: remote's first word is the command"));
    }
    Ok(())
}

fn check_remote_counts(id: &str, remote: &[String]) -> Result<(), String> {
    let count = |p: &str| remote.iter().map(|a| a.matches(p).count()).sum::<usize>();
    if count("{ssh}") != 1 || count("{folder}") != 1 || count("{port}") > 1 {
        return Err(format!("{id}: remote has {{ssh}} and {{folder}} once each, and {{port}} at most once"));
    }
    if remote.iter().any(|a| a.contains("{port}") && (a.contains("{ssh}") || a.contains("{folder}"))) {
        return Err(format!("{id}: remote's {{port}} is in an argument of its own, without {{ssh}} or {{folder}}"));
    }
    Ok(())
}

fn check_remote_placeholders(id: &str, arg: &str) -> Result<(), String> {
    let mut rest = arg;
    while let Some(at) = rest.find('{') {
        let after = &rest[at..];
        match REMOTE_PLACEHOLDERS.iter().find(|p| after.starts_with(**p)) {
            Some(p) => rest = &after[p.len()..],
            None => {
                return Err(format!(
                    "{id}: remote's {arg:?} has a placeholder other than {{ssh}}, {{port}}, {{folder}}"
                ));
            }
        }
    }
    Ok(())
}
