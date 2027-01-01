//! Every agent the app shows, with what it is shown as: the agents section,
//! the Agents view and the rail's count all
//! read this one list, so they never disagree.
//!
//! A terminal is an **agent** while its program has a status record of its
//! own (any program, in the catalog or not), or while a catalog agent is
//! its foreground program; one that was either when its program ended
//! stays listed as exited (product.md, Agent). Its state is the
//! client crate's ([`yori_client::agents::State`], from its record, its
//! turns and this person's seen turn); a catalog agent that doesn't report
//! keeps the reading of its title's spinner, Working or Idle,
//! and Needs you once it has rung the bell while not working, until its
//! tab is viewed or its title shows a spinner again (this app's alone,
//! `Workspace::bell_ask`).

use super::catalog::{Kind as EntryKind, Mark};
use super::machines::{Kind as MachineKind, MachineId, MachineView, Place};
use super::workspace::Workspace;
use crate::language::messages::{agents, words};
use crate::language::{Said, Theirs};
use std::time::Duration;
use yori_client::agents::State;
use yori_client::{AgentNeeds, AgentState, Member, Person, Role, SessionId, Terminal, TerminalId, TerminalState};

/// One agent, as the app shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    /// Its machine.
    pub machine: MachineId,
    /// Its machine's name here.
    pub machine_name: String,
    /// Its machine is this one.
    pub local: bool,
    /// Its session.
    pub session: SessionId,
    /// Its session's name.
    pub session_name: String,
    /// The terminal.
    pub terminal: TerminalId,
    /// Its address there (`api/1`).
    pub address: String,
    /// Its catalog entry's id; `None` for a program outside the catalog
    /// that reports (our generic mark).
    pub program: Option<String>,
    /// The program, as the UI names it: its catalog name, else the name
    /// it reports (`app`), else its foreground program's, else just "agent".
    pub name: Said,
    /// Its mark: its catalog entry's, else our generic agent mark.
    pub mark: Mark,
    /// What it is shown as.
    pub state: State,
    /// Its terminal's state: an exited agent's group says exited or
    /// unreachable alike.
    pub terminal_state: TerminalState,
    /// What it needs, while it needs you and it said.
    pub needs: Option<AgentNeeds>,
    /// What its row says: its message while it needs you,
    /// else its title, else its terminal's title, else the program's name.
    pub line: Said,
    /// How long it has been in this state, where that is known: from its
    /// machine (`since`) while it reports; for a catalog agent that
    /// doesn't, how long this app has seen its spinner.
    pub held: Option<Duration>,
    /// It reports its status (its machine lists a record of its own).
    pub reports: bool,
    /// Who started it, as its machine names them.
    pub started_by: Option<Person>,
    /// The line of the terminal it is a helper of, if it is one: that one's
    /// agent's title, else its title, else its address.
    pub helper_of: Option<String>,
    /// It is a helper whose parent still runs: its machine
    /// lists a parent for it, and lists that parent's terminal running or
    /// unreachable (its holder runs on, so the daemon hasn't ended it).
    /// False once the parent has ended or been removed: an `--outlive`
    /// helper carries on with nothing waiting on it.
    pub parent_runs: bool,
    /// Who drives its terminal (`None`: nobody).
    pub driver: Option<Member>,
    /// Who watches it, its driver among them.
    pub watchers: Vec<Member>,
    /// This app's person's role in its session: an Owner on a machine
    /// this home owns.
    pub role: Option<Role>,
}

impl Listed {
    /// It was started by this app's person (the "Mine only" filter).
    pub fn mine(&self) -> bool {
        self.started_by.as_ref().is_some_and(|p| p.is_you)
    }

    /// Where it runs, as the view's rows say it: its session, and its
    /// machine where it isn't this one ("api · studio").
    pub fn place(&self) -> Said {
        let session = Theirs::name(&self.session_name);
        if self.local { session.into() } else { words::joined(session, Theirs::name(&self.machine_name)).into() }
    }
}

/// Every agent on every machine the app keeps a client of (never one not
/// checked) and in sessions shared with this home, in the sidebar's
/// order: by machine, then as each machine lists them.
pub fn listed(w: &Workspace) -> Vec<Listed> {
    let local = w.machines.local_id().clone();
    let mut out = Vec::new();
    for m in w.machines.owned().chain(w.machines.shared()) {
        for s in &m.sessions {
            for t in &s.terminals {
                if let Some(agent) = one(w, m, &local, s, t) {
                    out.push(agent);
                }
            }
        }
    }
    out
}

/// The agents [`listed`] the current window lists (by terminal): the agents
/// section, the Agents view and the rail's count show only the agents shown
/// in their window (and those shown nowhere as their session is), leaving out
/// tucked helpers hidden behind a reachable parent unless they need you.
pub fn in_window(w: &Workspace) -> Vec<Listed> {
    let mut all = unhidden(w);
    if w.layout.windows().len() > 1 {
        all.retain(|a| w.lists_terminal(&Place::new(a.machine.clone(), a.session.clone()), &a.terminal));
    }
    all
}

/// Every agent [`listed`], but for the helpers their parents' rows speak for.
pub fn unhidden(w: &Workspace) -> Vec<Listed> {
    let mut all = listed(w);
    all.retain(|a| a.state == State::NeedsYou || !tucked_helper(w, a));
    all
}

/// Whether `a` is a helper hidden behind a reachable parent with no pane
/// showing it here ([`Workspace::helper_hidden`]).
fn tucked_helper(w: &Workspace, a: &Listed) -> bool {
    let Some(m) = w.machines.get(&a.machine) else { return false };
    let Some(s) = m.sessions.iter().find(|s| s.id == a.session) else { return false };
    let Some(t) = s.terminals.iter().find(|t| t.id == a.terminal) else { return false };
    w.helper_hidden(&a.machine, s, t)
}

/// Terminal `t` of session `s` on `m`, if it is an agent.
fn one(
    w: &Workspace,
    m: &MachineView,
    local: &MachineId,
    s: &crate::model::machines::SessionView,
    t: &Terminal,
) -> Option<Listed> {
    let entry = w.agent_of(&m.id, t).filter(|e| e.kind == EntryKind::Agent);
    let running = t.state == TerminalState::Running;
    // A program that reports now, or did when its program ended (this app
    // saw it).
    let reporter = t
        .agent
        .as_ref()
        .map(|a| a.app.clone())
        .or_else(|| (!running).then(|| w.reporter_seen(&m.id, &t.id).map(|name| Some(name.to_string()))).flatten());
    if entry.is_none() && reporter.is_none() {
        return None;
    }
    let agent = t.agent.as_ref();
    // A title-read agent that rang the bell while not working.
    let asked = entry.and(w.bell_ask(&m.id, &t.id)).filter(|_| agent.is_none());
    let state = match t.state {
        TerminalState::Running => match agent {
            Some(a) => a.shown(),
            None if asked.is_some() => State::NeedsYou,
            None if super::sidebar::title_working(t.title.as_deref()) => State::Working,
            None => State::Idle,
        },
        _ => State::Exited,
    };
    let held = match (state, agent) {
        (State::Exited, _) => None,
        (_, Some(a)) => Some(a.held()),
        (State::NeedsYou, None) => asked.map(|at| at.elapsed()),
        (State::Working, None) => w.working_since.get(&(m.id.clone(), t.id.clone())).map(|at| at.elapsed()),
        _ => None,
    };
    let named = match (entry, &reporter) {
        (Some(e), _) => Some(e.name.clone()),
        (None, Some(Some(app))) if !app.is_empty() => Some(app.clone()),
        _ => t.program.as_ref().map(|p| p.script.clone().unwrap_or_else(|| p.name.clone())),
    };
    let name: Said = named.map_or_else(|| agents::unnamed().into(), |name| Theirs::name(name).into());
    let title = t.title.as_deref().map(super::sidebar::clean_title).filter(|x| !x.is_empty()).map(str::to_string);
    let reported = agent.filter(|_| running);
    let line = match reported {
        Some(a) if state == State::NeedsYou && a.msg.is_some() => a.msg.clone(),
        Some(a) => a.title.clone(),
        None => None,
    }
    .or(title)
    .map_or_else(|| name.clone(), |line| Theirs::name(line).into());
    let role = match &m.kind {
        MachineKind::Local | MachineKind::Owner => Some(Role::Owner),
        MachineKind::Shared(_) => s.listed_role(),
    };
    Some(Listed {
        machine: m.id.clone(),
        machine_name: m.name.clone(),
        local: &m.id == local,
        session: s.id.clone(),
        session_name: s.name.clone(),
        terminal: t.id.clone(),
        address: super::sidebar::address(s, t),
        program: entry.map(|e| e.id.clone()),
        name,
        mark: entry.map_or_else(super::catalog::Mark::generic, |e| e.mark.clone()),
        state,
        terminal_state: t.state.clone(),
        needs: reported.filter(|a| a.state == AgentState::Blocked).and_then(|a| a.needs),
        line,
        held,
        reports: reported.is_some(),
        started_by: t.started_by.clone(),
        helper_of: t.parent.as_ref().and_then(|p| s.terminals.iter().find(|x| &x.id == p)).map(|p| {
            p.agent
                .as_ref()
                .and_then(|a| a.title.clone())
                .or_else(|| {
                    p.title.as_deref().map(super::sidebar::clean_title).filter(|x| !x.is_empty()).map(str::to_string)
                })
                .unwrap_or_else(|| super::sidebar::address(s, p))
        }),
        parent_runs: parent_runs(s, t),
        driver: t.driver.clone(),
        watchers: t.watchers.clone(),
        role,
    })
}

/// Terminal `t` of session `s` is a helper whose parent still runs: its machine
/// lists a parent for it, and lists that parent's terminal running or
/// unreachable (its holder runs on, so the daemon hasn't ended it).
pub fn parent_runs(s: &crate::model::machines::SessionView, t: &Terminal) -> bool {
    t.parent
        .as_ref()
        .and_then(|p| s.terminals.iter().find(|x| &x.id == p))
        .is_some_and(|p| matches!(p.state, TerminalState::Running | TerminalState::Unreachable))
}

/// The state terminal `terminal` on `machine` is shown in, if it is an
/// agent (the pane bar's dot).
pub fn state_of(w: &Workspace, machine: &MachineId, terminal: &TerminalId) -> Option<State> {
    let local = w.machines.local_id().clone();
    let m = w.machines.get(machine)?;
    let (s, t) = m.sessions.iter().find_map(|s| s.terminals.iter().find(|t| &t.id == terminal).map(|t| (s, t)))?;
    one(w, m, &local, s, t).map(|a| a.state)
}

/// How many agents need this person now: the rail's count turns the
/// needs-you red while any do.
pub fn needing_you(agents: &[Listed]) -> usize {
    agents.iter().filter(|a| a.state == State::NeedsYou).count()
}
