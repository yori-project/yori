//! What the sidebar's rows say: titles, meta text, headings and counts.

use crate::model::machines::MachineView;
use crate::model::machines::SessionView;
use crate::model::workspace::Workspace;
use yori_client::agents::State;

/// A group's heading in the agents section: plain case,
/// and "Exited" for what was first called "Done", as that is what it
/// meant. The client crate's words, as `yori agents` and `yori ls` say
/// them.
pub fn heading(state: State) -> &'static str {
    state.label()
}

/// Whether `c` is a frame of a spinner an agent puts first in its title
/// while it works: a braille pattern (agents', and
/// most terminal spinners'), or one of the common quarter-circle and line
/// spinners. `✳` (waiting) isn't.
pub fn is_spinner(c: char) -> bool {
    ('\u{2801}'..='\u{28FF}').contains(&c) || "◐◓◑◒◴◷◶◵◰◳◲◱|/\\-".contains(c)
}

/// Whether `title` says its program is working: its first character
/// that isn't a space is a spinner frame.
pub fn title_working(title: Option<&str>) -> bool {
    title.and_then(|t| t.trim_start().chars().next()).is_some_and(is_spinner)
}

/// "13s", "2m 13s", "1h 5m": how long an agent has been working.
pub fn working_for(d: std::time::Duration) -> String {
    let s = d.as_secs();
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m {}s", s / 60, s % 60),
        _ => format!("{}h {}m", s / 3600, (s % 3600) / 60),
    }
}

/// What a terminal's flat row says: its agent's title
/// (its program's name if it set none), else its own title, else its
/// program's name, else its session's name; under a machine (not a pin)
/// after its session's name, "yori · Fix the login bug", unless that's
/// all it would say. Leading spinners and `✳` dropped.
pub fn terminal_line(
    w: &Workspace,
    m: &MachineView,
    s: &SessionView,
    t: &yori_client::Terminal,
    under_pin: bool,
) -> String {
    let title = t.title.as_deref().map(clean_title).filter(|x| !x.is_empty()).map(str::to_string);
    let own = match w.agent_of(&m.id, t) {
        Some(e) => title.unwrap_or_else(|| e.name.clone()),
        None => title.or_else(|| t.program.as_ref().map(|p| p.name.clone())).unwrap_or_else(|| s.name.clone()),
    };
    if under_pin || own == s.name { own } else { format!("{} · {own}", s.name) }
}

/// What a terminal's row says at its right when it isn't running:
/// "exited", "unreachable", "lost", "lost (kept): comes back when build
/// next starts".
pub fn terminal_meta(m: &MachineView, t: &yori_client::Terminal) -> String {
    crate::model::state::session_state(std::slice::from_ref(t))
        .to_string()
        .replace("running", "")
        .replace("lost (kept)", &format!("lost (kept): comes back when {} next starts", m.name))
}

/// `10 000`: thousands apart by a space.
pub fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// What a session's row says after its name when it isn't running:
/// "exited", "unreachable", "lost", "lost (kept): comes back when build
/// next starts"; nothing while it runs.
pub fn session_meta(machine: &MachineView, session: &crate::model::machines::SessionView) -> String {
    match crate::model::state::session_state(&session.terminals) {
        "running" => String::new(),
        "lost (kept)" => format!("lost (kept): comes back when {} next starts", machine.name),
        other => other.to_string(),
    }
}

/// Whether a machine's row puts its words on a second line, under its
/// name: when it doesn't trust this machine ("doesn't trust this machine",
/// and "Remove…" beside the name).
pub fn machine_two_lines(machine: &MachineView) -> bool {
    matches!(machine.reach, crate::model::machines::Reach::NotTrusted { .. })
}

/// Whether a session's row has a second line, under its name: only
/// "lost (kept): comes back when build next starts" (an agent's title is
/// on its one line).
pub fn session_two_lines(_w: &Workspace, machine: &MachineView, session: &crate::model::machines::SessionView) -> bool {
    session_meta(machine, session).starts_with("lost (kept)")
}

/// A title as a row or tab shows it: the symbols an
/// agent puts first (its spinner, `✳`, `*`) and spaces dropped.
pub fn clean_title(title: &str) -> &str {
    title.trim_start_matches(|c: char| !c.is_alphanumeric()).trim_end()
}

/// What a session's row shows besides its name: the mark
/// of the agent running in it (none: a plain shell's `>_`), how many more
/// agents it runs, and that agent's title.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionLook {
    /// The first agent's catalog id and mark, if one runs (or ran) there.
    pub agent: Option<(String, crate::model::catalog::Mark)>,
    /// How many more agents it has.
    pub more: usize,
    /// The first agent's title, when its program set one that says more
    /// than its name or the session's.
    pub subtitle: Option<String>,
}

/// [`SessionLook`] of `session` on `machine`.
pub fn session_look(
    w: &Workspace,
    machine: &MachineView,
    session: &crate::model::machines::SessionView,
) -> SessionLook {
    let agents: Vec<_> = session.terminals.iter().filter_map(|t| w.agent_of(&machine.id, t).map(|e| (t, e))).collect();
    let pick = agents
        .first()
        .map(|&(t, e)| (t, e, agents.len() - 1))
        .or_else(|| session.terminals.iter().find_map(|t| w.program_of(&machine.id, t).map(|e| (t, e, 0))));
    let Some((t, e, more)) = pick else { return SessionLook { agent: None, more: 0, subtitle: None } };
    let subtitle = t.title.as_deref().map(clean_title).filter(|x| !x.is_empty() && *x != e.name && *x != session.name);
    SessionLook { agent: Some((e.id.clone(), e.mark.clone())), more, subtitle: subtitle.map(str::to_string) }
}

/// What a row under "Shared with you" says after its name: "watch
/// only" for a Viewer, then the machine's state as its row would.
pub fn shared_meta(machine: &MachineView, role: Option<yori_client::Role>, now: std::time::SystemTime) -> String {
    let state = machine.meta(now);
    match role {
        Some(yori_client::Role::Viewer) if state.is_empty() => "watch only".into(),
        Some(yori_client::Role::Viewer) => format!("watch only · {state}"),
        _ => state,
    }
}

/// A terminal's address as people say it (product.md, Address):
/// `api/1`, `api/tests`.
pub fn address(session: &crate::model::machines::SessionView, t: &yori_client::Terminal) -> String {
    format!("{}/{}", session.name, t.name)
}
