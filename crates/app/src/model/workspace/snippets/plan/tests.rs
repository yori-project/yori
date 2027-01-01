use super::super::super::super::catalog::{Catalog, parse};
use super::super::super::super::commands::Command;
use super::super::super::super::pane::driver_for_tests;
use super::super::super::super::snippets::Targeting;
use super::super::super::tests::{T, connected_one, dialed, kai_gives, listed_again};
use super::super::super::{Effect, Section};
use super::*;
use crate::model::machines::Reach;
use std::time::Duration;
use yori_client::{Agent, Program, StartTerminal};

const AGENTS: &str = r##"
[[program]]
id = "asks"
name = "Asks"
kind = "agent"
match = ["asks"]
detect = "asks"
start = ["asks"]
conversation = ["--session-id", "{conversation}"]
resume = ["--resume", "{conversation}"]
prompt = ["--", "{prompt}"]
mark = { letters = "A", background = "#4CC38A", foreground = "#072116" }

[[program]]
id = "silent"
name = "Silent"
kind = "agent"
match = ["silent"]
detect = "silent"
start = ["silent"]
mark = { letters = "S", background = "#4CC38A", foreground = "#072116" }

[[program]]
id = "absent"
name = "Absent"
kind = "agent"
match = ["absent"]
detect = "absent"
start = ["absent"]
prompt = ["{prompt}"]
mark = { letters = "N", background = "#4CC38A", foreground = "#072116" }

[[program]]
id = "pad"
name = "Pad"
kind = "editor"
match = ["pad"]
detect = "pad"
start = ["pad", "{folder}"]
mark = { letters = "P", background = "#4CC38A", foreground = "#072116" }
"##;

fn found() -> Installed {
    let paths = ["asks", "silent", "pad"].map(|name| (name.to_string(), format!("/b/{name}")));
    Installed { shell: Some("/bin/zsh".into()), paths: paths.into_iter().collect() }
}

struct Desk {
    w: T,
    /// The one pane, on this machine, driven by this device, running zsh.
    pane: PaneId,
    here: MachineId,
    build: MachineId,
}

/// This machine and build, both answering and looked at, and kai-box, which
/// only shares a session.
fn desk() -> Desk {
    let (mut w, pane) = connected_one();
    w.catalog = Catalog::of(parse(AGENTS).unwrap()).0;
    w.on_machines(vec![dialed("build", 3, yori_client::Gives::Owner), dialed("kai-box", 4, kai_gives())]);
    let here = w.machines.local_id().clone();
    let build = w.machines.pinned("build").unwrap().id.clone();
    w.on_machine_reach(&build, Reach::online(Duration::from_millis(5)));
    w.on_machine_sessions(&build, Vec::new());
    for machine in [&here, &build] {
        w.installs.reached(machine);
        w.installs.take_asks();
        w.on_looked(machine, Ok(found()));
    }
    let mut desk = Desk { w, pane, here, build };
    desk.pane_mut().presence.driver = Some(driver_for_tests("me", true, None));
    desk.runs(Some("zsh"));
    desk.w.take_effects();
    desk
}

impl Desk {
    fn pane_mut(&mut self) -> &mut Pane {
        self.w.panes.get_mut(&self.pane).unwrap()
    }

    fn runs(&mut self, program: Option<&str>) {
        self.pane_mut().program = program.map(|name| Program { name: name.into(), script: None });
    }

    fn plan(&self, targeting: &Targeting) -> Result<Plan, String> {
        self.w.snippet_plan(&snippet(targeting)).map_err(|why| why.in_english())
    }

    fn why(&self, targeting: &Targeting) -> String {
        self.plan(targeting).unwrap_err()
    }

    /// How many looks at what a machine has were asked for since last asked.
    fn looks(&mut self) -> usize {
        std::mem::take(&mut self.w.looks).len()
    }

    /// Run it, with nothing left over from before.
    fn run(&mut self, targeting: &Targeting) -> (Result<(), String>, Vec<Effect>) {
        self.w.snippets.list = vec![snippet(targeting)];
        self.w.take_effects();
        let ran = self.w.run(Command::RunSnippet, &["s".to_string()]).map_err(|why| why.in_english());
        (ran, self.w.take_effects())
    }
}

fn snippet(targeting: &Targeting) -> Snippet {
    Snippet { handle: "s".into(), name: "S".into(), command: "go now".into(), targeting: targeting.clone() }
}

fn agent(id: &str) -> SnippetTarget {
    SnippetTarget::Agent(id.into())
}

/// An agent that says it is in `state`.
fn reporting(state: AgentState) -> Agent {
    let now = std::time::Instant::now();
    Agent {
        state,
        needs: None,
        app: Some("asks".into()),
        title: None,
        msg: None,
        progress: None,
        turn: 1,
        held_when_heard: Duration::ZERO,
        heard: now,
        seen: 0,
        asked_at: None,
        moved_since_asked: false,
    }
}

/// In `target`, wherever the focused pane is.
fn in_target(target: SnippetTarget) -> Targeting {
    Targeting::default().in_target(target)
}

fn on(who: &str, target: SnippetTarget) -> Targeting {
    in_target(target).on(Some(who.into()))
}

fn here(desk: &Desk, program: Option<&str>) -> Result<Plan, String> {
    Ok(Plan::Here { pane: desk.pane, program: program.map(str::to_string) })
}

fn new_shell(machine: &MachineId, place: NewTabPlace) -> Result<Plan, String> {
    Ok(Plan::NewShell { machine: machine.clone(), place })
}

/// The start among `effects`.
fn start(effects: &[Effect]) -> (&MachineId, &StartTerminal) {
    let mut starts = effects.iter().filter_map(|effect| match effect {
        Effect::Start { machine, what, .. } => Some((machine, what)),
        _ => None,
    });
    let start = starts.next().unwrap_or_else(|| panic!("no start in {effects:?}"));
    assert!(starts.next().is_none(), "one start: {effects:?}");
    start
}

fn starts_or_types(effects: &[Effect]) -> bool {
    effects.iter().any(|effect| matches!(effect, Effect::Start { .. } | Effect::Input { .. }))
}

use NewTabPlace::{InFocusedSession, NewSession};

#[test]
fn what_is_in_focus_is_used_when_it_fits_and_a_tab_beside_it_when_it_doesnt() {
    let mut desk = desk();
    let shell = in_target(SnippetTarget::Shell);
    let asks = in_target(agent("asks"));
    let new_asks = Ok(Plan::NewAgent {
        machine: desk.here.clone(),
        agent_id: "asks".into(),
        agent_name: "Asks".into(),
        place: InFocusedSession,
    });
    assert_eq!(desk.plan(&shell), here(&desk, None));
    assert_eq!(desk.plan(&asks), new_asks);
    desk.runs(Some("asks"));
    assert_eq!(desk.plan(&asks), here(&desk, Some("Asks")));
    assert_eq!(desk.plan(&shell), new_shell(&desk.here, InFocusedSession));
    desk.runs(Some("silent"));
    assert_eq!(
        desk.plan(&in_target(agent("silent"))),
        here(&desk, Some("Silent")),
        "it needs no prompt to be typed to"
    );
    assert_eq!(desk.plan(&asks), new_asks, "another agent isn't it");
    // Not known to be one, it isn't typed into.
    desk.runs(None);
    assert_eq!(desk.plan(&shell), new_shell(&desk.here, InFocusedSession));
    assert_eq!(desk.plan(&asks), new_asks);
}

#[test]
fn always_a_new_tab_is_one_whatever_is_in_focus() {
    let desk = desk();
    let shell = in_target(SnippetTarget::Shell).in_new_tab(true);
    assert_eq!(desk.plan(&shell), new_shell(&desk.here, InFocusedSession));
    assert_eq!(desk.plan(&Targeting::default().in_new_tab(true)), new_shell(&desk.here, InFocusedSession));
}

#[test]
fn a_machine_named_is_the_only_one_it_runs_on() {
    let mut desk = desk();
    let (here_id, build) = (desk.here.clone(), desk.build.clone());
    assert_eq!(desk.plan(&on("build", SnippetTarget::Focused)), new_shell(&build, NewSession));
    assert_eq!(desk.plan(&on(build.as_str(), SnippetTarget::Shell)), new_shell(&build, NewSession));
    desk.runs(Some("vim"));
    let focused = on(here_id.as_str(), SnippetTarget::Focused);
    assert_eq!(desk.plan(&focused), here(&desk, Some("vim")), "whatever runs there");
    desk.w.on_machine_reach(&build, Reach::NotAnswering);
    assert_eq!(desk.why(&on("build", SnippetTarget::Shell)), "build isn't answering");
    let (ran, effects) = desk.run(&on("build", SnippetTarget::Shell));
    assert!(ran.is_err() && !starts_or_types(&effects), "nothing is queued or sent elsewhere: {effects:?}");
    desk.w.on_machine_reach(&build, Reach::Offline { why: "gone".into(), silent: false, last_seen: None });
    assert_eq!(desk.why(&on("build", SnippetTarget::Shell)), "build is offline");
    assert_eq!(desk.why(&on("nowhere", SnippetTarget::Shell)), "no machine is called `nowhere`");
    assert_eq!(desk.why(&on("kai-box", SnippetTarget::Shell)), "can't start a terminal on shared machine `kai-box`");
}

#[test]
fn a_pane_still_coming_refuses_and_one_whose_program_has_gone_gives_way_to_a_new_tab() {
    let mut desk = desk();
    let shell = in_target(SnippetTarget::Shell);
    for (coming, says) in [
        (Status::Starting, "still starting"),
        (Status::Attaching, "still starting"),
        (Status::Reconnecting, ""),
        (Status::Unreachable, ""),
        (Status::Waiting("waiting for build".into()), "waiting for build"),
    ] {
        desk.pane_mut().status = coming.clone();
        let why = desk.why(&shell);
        assert!(why.contains(says) && !why.is_empty(), "{coming:?}: {why}");
    }
    for gone in [
        Status::Exited(Some(0)),
        Status::Lost,
        Status::LostKept,
        Status::Detached(None),
        Status::EndedWhileClosed,
        Status::Failed("no".into()),
    ] {
        desk.pane_mut().status = gone.clone();
        assert_eq!(desk.plan(&shell), new_shell(&desk.here, InFocusedSession), "{gone:?}");
        assert!(desk.plan(&Targeting::default()).is_err(), "{gone:?}: one that says nothing still refuses");
    }
}

#[test]
fn a_pane_that_fits_and_cant_be_typed_in_refuses_rather_than_open_another() {
    let mut desk = desk();
    let shell = in_target(SnippetTarget::Shell);
    desk.pane_mut().presence.driver = Some(driver_for_tests("kai", false, None));
    assert!(desk.why(&shell).contains("kai"));
    assert!(desk.plan(&shell.clone().in_new_tab(true)).is_ok(), "asked for a new one, it is no matter");
    desk.pane_mut().presence.driver = Some(driver_for_tests("me", true, None));
    let lines = Snippet { command: "one\ntwo".into(), ..snippet(&shell) };
    let why = desk.w.snippet_plan(&lines).unwrap_err().in_english();
    assert!(why.contains("several lines"), "{why}");
    desk.pane_mut().screen.feed(b"\x1b[?2004h");
    assert_eq!(desk.w.snippet_plan(&lines).map_err(|why| why.in_english()), here(&desk, None));
}

#[test]
fn an_agent_waiting_for_an_answer_isnt_given_one() {
    let mut desk = desk();
    desk.runs(Some("asks"));
    let terminal = desk.w.panes[&desk.pane].terminal.clone().unwrap();
    let mut says = |state: AgentState| {
        let mut sessions = listed_again(desk.w.local_sessions());
        for t in sessions.iter_mut().flat_map(|s| s.terminals.iter_mut()).filter(|t| t.id == terminal) {
            t.agent = Some(reporting(state));
        }
        desk.w.on_sessions(sessions);
        desk.runs(Some("asks"));
        desk.plan(&in_target(agent("asks")))
    };
    assert_eq!(says(AgentState::Blocked), Err("Asks is waiting for your answer first".to_string()));
    for state in [AgentState::Idle, AgentState::Working, AgentState::Done] {
        assert!(matches!(says(state), Ok(Plan::Here { .. })), "{state:?}");
    }
    assert!(desk.plan(&in_target(agent("asks")).in_new_tab(true)).is_ok());
}

#[test]
fn an_agent_that_cant_be_started_on_a_prompt_there_says_why() {
    let desk = desk();
    let why = |id: &str| desk.why(&on("build", agent(id)));
    assert_eq!(why("silent"), "Silent can't be started with a prompt: open it, then run this again");
    assert_eq!(why("absent"), "Absent isn't installed on build");
    for id in ["gone", "pad"] {
        assert_eq!(why(id), format!("no agent called `{id}` in the catalog"));
    }
}

#[test]
fn a_machine_not_looked_at_yet_is_looked_at_as_the_snippet_is_run() {
    let mut desk = desk();
    let build = desk.build.clone();
    desk.w.installs.forget(&build);
    desk.looks();
    let shell = on("build", SnippetTarget::Shell);
    let (ran, effects) = desk.run(&shell);
    assert_eq!(ran, Err("still checking what build has: try again in a moment".to_string()));
    assert!(!starts_or_types(&effects), "{effects:?}");
    assert_eq!(desk.looks(), 1);
    assert!(desk.run(&shell).0.is_err());
    assert_eq!(desk.looks(), 0, "it is being looked at");
    desk.w.on_looked(&build, Err("no".into()));
    assert_eq!(desk.why(&shell), "what build has couldn't be checked: try again in a moment");
    assert!(desk.run(&shell).0.is_err());
    assert_eq!(desk.looks(), 1, "again");
    desk.w.on_looked(&build, Ok(found()));
    assert!(desk.run(&shell).0.is_ok());
}

#[test]
fn a_new_shell_runs_the_command_through_the_machines_own_shell() {
    let mut desk = desk();
    let (ran, effects) = desk.run(&on("build", SnippetTarget::Shell));
    assert_eq!(ran, Ok(()));
    let (machine, what) = start(&effects);
    assert_eq!((machine, &what.session, &what.folder), (&desk.build, &None, &None));
    assert_eq!(what.command, Some(catalog::shell_command_argv(&found(), "go now")));
    assert_eq!((what.keep, &what.conversation), (Some(true), &None));
    assert_eq!(desk.w.layout.tabs().len(), 2);
}

#[test]
fn a_new_agent_starts_on_the_prompt_with_a_conversation_of_its_own_and_counts_as_started() {
    let mut desk = desk();
    let (ran, effects) = desk.run(&in_target(agent("asks")));
    assert_eq!(ran, Ok(()));
    let (machine, what) = start(&effects);
    assert_eq!(machine, &desk.here);
    assert!(what.session.is_some(), "beside the tab in focus");
    let conversation = what.conversation.clone().unwrap();
    let command = what.command.clone().unwrap();
    assert_eq!(command[command.len() - 5..], ["/b/asks", "--session-id", &conversation.id, "--", "go now"]);
    assert_eq!(desk.w.agent_starts[&desk.here]["asks"], 1);
    assert!(!desk.w.types_into_focused(), "nothing was typed");
}

#[test]
fn run_where_it_is_it_types_and_opens_nothing() {
    let mut desk = desk();
    let (ran, effects) = desk.run(&in_target(SnippetTarget::Shell));
    assert_eq!(ran, Ok(()));
    let typed: Vec<_> = effects.iter().filter(|effect| starts_or_types(std::slice::from_ref(effect))).collect();
    assert_eq!(typed, [&Effect::Input { pane: desk.pane, bytes: b"go now\r"[..].into() }]);
    desk.w.effects = effects;
    assert!(desk.w.types_into_focused());
}

#[test]
fn from_settings_it_opens_a_session_on_the_starred_machine() {
    let mut desk = desk();
    desk.w.open_settings();
    desk.w.show_section(Section::Snippets);
    assert_eq!(desk.plan(&in_target(SnippetTarget::Shell)), new_shell(&desk.here, NewSession));
    assert_eq!(desk.why(&Targeting::default()), "there's no terminal here");
    let build = desk.build.clone();
    desk.w.machines.set_star(&build);
    assert_eq!(desk.plan(&in_target(SnippetTarget::Shell)), new_shell(&build, NewSession));
}
