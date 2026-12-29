//! Tests of the sidebar's rows: what is listed, in what order and how far down, and what rows say.

use super::*;
use crate::model::keymap::{Keymap, Platform};
use crate::model::machines::tests_support::fingerprint;
use crate::model::sidebar_top::rows_top;
use crate::model::sidebar_top::{LOGO_ROW, PANES_TOP, ROWS_TOP, ROWS_TOP_MOST};
use yori_client::Role;
use yori_client::SessionId;
use yori_client::agents::State;
use yori_client::{Gives, Machine, Session, Size, Terminal, TerminalState};

fn session(id: &str, terminals: &[(&str, TerminalState)]) -> Session {
    Session {
        id: SessionId::new(id),
        name: id.into(),
        terminals: terminals
            .iter()
            .map(|(t, state)| Terminal {
                id: TerminalId::new(*t),
                session: SessionId::new(id),
                name: (*t).into(),
                folder: None,
                command: "sh".into(),
                title: None,
                size: Size::new(80, 24),
                state: state.clone(),
                driver: None,
                watchers: Vec::new(),
                keep: false,
                // A catalog agent runs in `agent…` while it runs.
                program: (t.starts_with("agent") && *state == TerminalState::Running)
                    .then(|| yori_client::Program { name: "yori-fake-agent".into(), script: None }),
                started_by: None,
                agent: None,
                parent: None,
                conversation: None,
                ports: Vec::new(),
                mic_ready: false,
            })
            .collect(),
        structure: Default::default(),
        role: Role::Owner,
        shared: true,
    }
}

/// The neutral stand-in agent (D12), as the whole catalog.
const STAND_IN: &str = r##"
[[program]]
id = "yori-fake-agent"
name = "Fake Agent"
kind = "agent"
match = ["yori-fake-agent"]
detect = "yori-fake-agent"
start = ["yori-fake-agent"]
mark = { letters = "Y", background = "#4CC38A", foreground = "#072116" }
"##;

fn workspace() -> Workspace {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "laptop".into(), None);
    w.catalog = super::super::catalog::Catalog::of(super::super::catalog::parse(STAND_IN).unwrap()).0;
    w.on_this_machine(MachineId::of(&fingerprint(1)), "laptop".into());
    w.on_machines(vec![
        Machine {
            name: "build".into(),
            fingerprint: fingerprint(3),
            addresses: vec![],
            gives: Gives::Owner,
            ssh: None,
            last_seen: None,
            let_in: vec![],
            relay: None,
        },
        Machine {
            name: "kai-box".into(),
            fingerprint: fingerprint(4),
            addresses: vec![],
            gives: Gives::Sessions(Vec::new()),
            ssh: None,
            last_seen: None,
            let_in: vec![],
            relay: None,
        },
    ]);
    w.on_sessions(vec![session("api", &[("api/1", TerminalState::Running)])]);
    let build = MachineId::of(&fingerprint(3));
    // The agent ran, then exited: still listed, as that agent.
    let running = session("deploy", &[("d/1", TerminalState::Running), ("agent-1", TerminalState::Running)]);
    w.on_machine_sessions(&build, vec![running]);
    w.on_machine_sessions(
        &build,
        vec![session(
            "deploy",
            &[("d/1", TerminalState::Running), ("agent-1", TerminalState::Exited { code: None, ended_by: None })],
        )],
    );
    w.on_machine_sessions(
        &MachineId::of(&fingerprint(4)),
        vec![session("pairing", &[("p/1", TerminalState::Running)])],
    );
    w
}

fn kinds(rows: &[Placed]) -> Vec<String> {
    rows.iter()
        .map(|p| match &p.row {
            Row::Section(s) => s.label().in_english(),
            Row::Machine(m) => format!("machine {}", &m.as_str()[..2]),
            Row::SessionsLabel(_) => "Sessions".into(),
            Row::Session { session, pin, .. } => {
                format!("{}session {session}", if pin.is_some() { "    " } else { "" })
            }
            Row::Terminal { terminal, pin, .. } => {
                format!("{}term {terminal}", if pin.is_some() { "    " } else { "" })
            }
            Row::AgentGroup(g) => heading(*g).in_english(),
            Row::More { hidden, .. } => format!("{hidden} more"),
            Row::KeptUnseen { .. } => p.row.note().unwrap().in_english(),
            Row::Shared { session, .. } => format!("shared {session}"),
            Row::Agent(a) => format!("agent {} {}", a.program.as_deref().unwrap_or("-"), a.place().in_english()),
            Row::Pin { folder, group, .. } => {
                format!("{}pin {}", if group.is_some() { "  " } else { "" }, folder.display())
            }
            Row::Group { name, .. } => format!("group {name}"),
            Row::Entry { path, folder, .. } => format!("{} {path}", if *folder { "folder" } else { "file" }),
            Row::EntryMore { hidden, .. } => format!("{hidden} more files"),
            Row::EntryNote { text, .. } => format!("note {}", text.in_english()),
            Row::FolderNav { current, .. } => format!("nav {current}"),
            Row::EntryGoHome { .. } => "go_home".into(),
        })
        .collect()
}

#[test]
fn machines_then_their_sessions_then_shared_with_you_then_agents() {
    let w = workspace();
    let (rows, height) = rows(&w);
    assert_eq!(
        kinds(&rows),
        [
            "machine 01",
            "term api/1",
            // No folders: hidden until shown, this machine's too.
            "machine 03",
            // One flat row per terminal.
            "term d/1",
            "term agent-1",
            "Shared with you",
            "shared pairing",
        ]
    );
    let last = rows.last().unwrap();
    assert_eq!(height, last.y + last.h + ROW_GAP);
    assert!(rows.windows(2).all(|p| p[0].y + p[0].h <= p[1].y), "rows never overlap");
    // The agents are a panel of their own at the foot.
    let (agent_rows, _) = agent_rows(&w);
    assert_eq!(kinds(&agent_rows), ["Agents", "Exited", "agent yori-fake-agent deploy · build"]);
    assert_eq!((agent_rows[1].y, agent_rows[2].y), (AGENTS_LABEL, AGENTS_LABEL + 16.0), "no gap (M5n)");
    let Some(Row::Agent(a)) = agent_rows.last().map(|r| &r.row) else { unreachable!() };
    assert_eq!((a.state, a.name.in_english()), (State::Exited, "Fake Agent".into()));
    // No agent anywhere: no agents section at all.
    let mut w = w;
    let build = MachineId::of(&fingerprint(3));
    w.on_machine_sessions(&build, vec![session("deploy", &[("d/1", TerminalState::Running)])]);
    let (plain, total) = super::agent_rows(&w);
    assert!(plain.is_empty() && total == 0.0);
    assert_eq!(split(&w, 800.0).agents, 0.0, "no panel, all the room the machines'");
}

#[test]
fn what_a_machine_keeps_unseen_is_said_first_under_it_and_hidden_with_it() {
    let mut w = workspace();
    let build = MachineId::of(&fingerprint(3));
    let mut deploy = session("deploy", &[("d/1", TerminalState::Running)]);
    deploy.structure.kept_unseen = 2;
    w.on_machine_sessions(&build, vec![deploy]);
    let pins = yori_client::Pins { pinned: Vec::new(), read_only: None, kept_unseen: 1 };
    w.on_machine_pins(&build, Some(pins));
    let k = kinds(&rows(&w).0);
    let at = k.iter().position(|r| r == "machine 03").unwrap();
    assert_eq!(&k[at..at + 3], ["machine 03", "2 tabs and 1 pinned item only a newer Yori shows", "term d/1"]);
    let kept = |r: &String| r.ends_with("only a newer Yori shows");
    assert_eq!(k.iter().filter(|r| kept(r)).count(), 1, "only where something is kept: {k:?}");
    w.machines.collapsed.insert(build);
    assert!(!kinds(&rows(&w).0).iter().any(kept));
}

#[test]
fn a_machines_folders_show_its_pins_groups_and_tree_and_only_an_owners() {
    use crate::model::files::{Listed, MAX_ROWS};
    use yori_client::files::{Entry, EntryKind, Listing};
    use yori_client::{Group, Pin, Pins};
    let mut w = workspace();
    let build = MachineId::of(&fingerprint(3));
    let (api, web, ci) = (PinId::fresh(), PinId::fresh(), PinId::fresh());
    let pins = Pins {
        pinned: vec![
            Pinned::Pin(Pin { id: ci, folder: "/home/b/ci".into() }),
            Pinned::Group(Group {
                id: GroupId::fresh(),
                name: "product".into(),
                pins: vec![
                    Pin { id: api, folder: "/home/b/api".into() },
                    Pin { id: web, folder: "/home/b/web".into() },
                ],
            }),
        ],
        read_only: None,
        kept_unseen: 0,
    };
    w.on_machine_pins(&build, Some(pins));
    w.on_machine_reach(&build, crate::model::machines::Reach::online(std::time::Duration::from_millis(2)));
    // Another machine's folders are hidden until shown; its pins are
    // always there, with no "Pinned" label.
    let (hidden, _) = rows(&w);
    let k = kinds(&hidden);
    assert!(k.contains(&"pin /home/b/ci".to_string()) && !k.iter().any(|r| r.starts_with("folder")), "{k:?}");
    // Shown, home is listed at once: no "~ (all folders)" to open.
    w.run(crate::model::commands::Command::ToggleFolders, &["build".into()]).unwrap();
    assert!(w.files.trees[&build].open);
    let mut entries: Vec<Entry> = (0..MAX_ROWS + 2)
        .map(|i| Entry { name: format!("f{i:04}"), kind: EntryKind::File, size: 1, link: false })
        .collect();
    entries.push(Entry { name: "src".into(), kind: EntryKind::Folder, size: 1, link: false });
    entries.push(Entry { name: ".git".into(), kind: EntryKind::Folder, size: 1, link: false });
    w.on_listed(
        &build,
        "",
        crate::model::files::Asker::Sidebar,
        Ok(Listing { folder: "/home/b".into(), entries, cut: true }),
    );
    let (shown, _) = rows(&w);
    let k = kinds(&shown);
    // Its folders first, under its row, then its pins
    // and sessions.
    let at = k.iter().position(|r| r == "machine 03").unwrap();
    assert_eq!(&k[at..at + 3], ["machine 03", "folder src", "file f0000"]);
    let pins = k.iter().position(|r| r == "pin /home/b/ci").unwrap();
    assert!(pins > at + 3);
    assert_eq!(
        &k[pins..pins + 6],
        ["pin /home/b/ci", "group product", "  pin /home/b/api", "  pin /home/b/web", "term d/1", "term agent-1",]
    );
    // Home's entries are the first level, one deeper than its machine.
    let src = shown.iter().find(|p| matches!(&p.row, Row::Entry { path, .. } if path == "src")).unwrap();
    assert!(matches!(src.row, Row::Entry { depth: 0, .. }));
    // `folder.toggle` of home itself hides the folders (the button's).
    w.run(crate::model::commands::Command::ToggleFolder, &["build".into(), "~".into()]).unwrap();
    assert!(!w.folders_shown(&build) && !w.files.trees[&build].open);
    w.run(crate::model::commands::Command::ToggleFolders, &["build".into()]).unwrap();
    assert!(!k.iter().any(|r| r.contains(".git")), "hidden entries are hidden");
    assert!(k.contains(&"3 more files".to_string()), "past 500 rows: {k:?}");
    assert!(k.contains(&"note showing 504 of more".to_string()));
    assert!(matches!(w.files.trees[&build].listings.get(""), Some(Listed::Done(_))));
    // A machine that only shares sessions has no folders.
    let refused = w.run(crate::model::commands::Command::ToggleFolders, &["kai-box".into()]);
    assert!(refused.unwrap_err().in_english().contains("only an owner of kai-box"));
    assert_eq!(thousands(10_000), "10 000");
}

/// `session` with each terminal's folder and title.
fn session_in(id: &str, terminals: &[(&str, &str, Option<&str>)]) -> Session {
    let mut s = session(id, &terminals.iter().map(|(t, _, _)| (*t, TerminalState::Running)).collect::<Vec<_>>());
    for (t, (_, folder, title)) in s.terminals.iter_mut().zip(terminals) {
        t.folder = Some((*folder).into());
        t.title = title.map(str::to_string);
    }
    s
}

#[test]
fn a_session_in_a_pinned_folder_shows_under_its_deepest_pin_only() {
    use yori_client::{Group, Pin, Pins};
    let mut w = workspace();
    let build = MachineId::of(&fingerprint(3));
    let (proj, api, web) = (PinId::fresh(), PinId::fresh(), PinId::fresh());
    let pins = Pins {
        pinned: vec![
            Pinned::Pin(Pin { id: proj, folder: "/home/b/proj".into() }),
            Pinned::Group(Group {
                id: GroupId::fresh(),
                name: "product".into(),
                pins: vec![
                    Pin { id: api, folder: "/home/b/proj/api".into() },
                    Pin { id: web, folder: "/home/b/web".into() },
                ],
            }),
        ],
        read_only: None,
        kept_unseen: 0,
    };
    w.on_machine_pins(&build, Some(pins));
    w.on_machine_sessions(
        &build,
        vec![
            // In api, under proj too: the deepest pin only.
            session_in("apis", &[("a/1", "/home/b/proj/api/src", None)]),
            session_in("tools", &[("t/1", "/home/b/proj/tools", None)]),
            // One terminal in web, one in no pin's folder: under web only.
            session_in("both", &[("b/1", "/home/b/web", None), ("b/2", "/tmp", None)]),
            session_in("loose", &[("l/1", "/home/b/other", None)]),
            // A sibling whose name only starts like a pin's isn't in it.
            session_in("near", &[("n/1", "/home/b/webby", None)]),
        ],
    );
    let (rows, _) = rows(&w);
    let k = kinds(&rows);
    let at = k.iter().position(|r| r == "machine 03").unwrap();
    assert_eq!(
        &k[at..at + 11],
        [
            "machine 03",
            "pin /home/b/proj",
            "    term t/1",
            "group product",
            "  pin /home/b/proj/api",
            "    term a/1",
            "  pin /home/b/web",
            // Each terminal where its own folder is.
            "    term b/1",
            "term b/2",
            "term l/1",
            "term n/1",
        ],
        "{k:?}"
    );
    // Indented under its pin, one level more in a group.
    let indent = |name: &str| {
        rows.iter()
            .find(|p| matches!(&p.row, Row::Terminal { session, .. } if session.as_str() == name))
            .unwrap()
            .indent
    };
    assert_eq!((indent("tools"), indent("apis"), indent("loose")), (CHILD, 2.0 * CHILD, 0.0));
    // `cd` out of the pin: back in the machine's list.
    w.on_machine_sessions(&build, vec![session_in("apis", &[("a/1", "/home/b", None)])]);
    let (rows, _) = super::rows(&w);
    let k = kinds(&rows);
    assert!(k.contains(&"term a/1".to_string()) && !k.contains(&"    term a/1".to_string()), "{k:?}");
    // A collapsed group hides its pins' sessions with them.
    w.on_machine_sessions(&build, vec![session_in("apis", &[("a/1", "/home/b/proj/api", None)])]);
    let group = match &w.shown_pins(&build)[1] {
        Pinned::Group(g) => g.id,
        _ => unreachable!(),
    };
    w.toggle_group(&build, group);
    let (rows, _) = super::rows(&w);
    assert!(!kinds(&rows).iter().any(|r| r.contains("term a/1")));
}

#[test]
fn a_session_row_shows_its_agents_mark_and_title() {
    let mut w = workspace();
    let build = MachineId::of(&fingerprint(3));
    let mut s = session("work", &[("agent-1", TerminalState::Running), ("agent-2", TerminalState::Running)]);
    s.terminals[0].title = Some("Fixing the login bug".into());
    w.on_machine_sessions(&build, vec![s.clone(), session("plain", &[("p/1", TerminalState::Running)])]);
    let m = w.machines.get(&build).unwrap();
    let look = session_look(&w, m, &m.sessions[0]);
    assert_eq!(look.agent.as_ref().map(|(id, _)| id.as_str()), Some("yori-fake-agent"));
    assert_eq!(look.more, 1);
    assert_eq!(look.subtitle.as_deref(), Some("Fixing the login bug"));
    assert_eq!(session_meta(m, &m.sessions[0]), None, "its title on its one line");
    let plain = session_look(&w, m, &m.sessions[1]);
    assert_eq!(plain, SessionLook { agent: None, more: 0, subtitle: None }, "a shell: `>_`, one line");
    assert_eq!(session_meta(m, &m.sessions[1]), None);
    // A title's leading spinner and `✳` are dropped.
    s.terminals[0].title = Some("✳ Fixing the login bug".into());
    w.on_machine_sessions(&build, vec![s.clone()]);
    let m = w.machines.get(&build).unwrap();
    assert_eq!(session_look(&w, m, &m.sessions[0]).subtitle.as_deref(), Some("Fixing the login bug"));
    assert_eq!(clean_title("⠋ * build"), "build");
    // A title that only repeats its program's name says nothing more.
    s.terminals[0].title = Some("Fake Agent".into());
    w.on_machine_sessions(&build, vec![s]);
    let m = w.machines.get(&build).unwrap();
    assert_eq!(session_look(&w, m, &m.sessions[0]).subtitle, None);
}

#[test]
fn the_agents_panel_grows_up_from_the_foot_then_keeps_its_share_and_scrolls() {
    let mut w = workspace();
    let build = MachineId::of(&fingerprint(3));
    let agents = |n: usize| -> Vec<Session> {
        (0..n).map(|i| session(&format!("a{i}"), &[("agent-x", TerminalState::Running)])).collect()
    };
    // A few agents: the panel is as tall as its rows, at the foot.
    w.on_machine_sessions(&build, agents(2));
    let height = 2000.0;
    let (_, total) = agent_rows(&w);
    let sp = split(&w, height);
    assert_eq!(sp.agents, total);
    assert_eq!(sp.agents_top + sp.agents, ROWS_TOP + view_height(ROWS_TOP, height), "at the foot");
    assert!(sp.machines + SECTION_GAP + sp.agents <= view_height(ROWS_TOP, height) + 0.01);
    // Many: it meets the machines' rows and keeps its share, scrolling.
    w.on_machine_sessions(&build, agents(200));
    let sp = split(&w, 800.0);
    let (_, total) = agent_rows(&w);
    assert!(total > sp.agents, "its rows scroll in it");
    assert!((sp.agents - view_height(ROWS_TOP, 800.0) * AGENTS_SHARE).abs() < 0.01, "{sp:?}");
    w.win_mut().window.1 = 800.0;
    w.scroll_sidebar_at(sp.agents_top + 10.0, 100.0);
    assert_eq!((w.win().agents_scroll, w.win().sidebar_scroll), (100.0, 0.0), "the wheel over the panel scrolls it");
}

#[test]
fn the_rows_start_level_with_the_panes_and_below_the_window_buttons() {
    // Under the logo's row, itself where the panes' cards start: the
    // content area's 8 px, the 30 px strip and 6 px.
    let mut w = workspace();
    assert_eq!(ROWS_TOP, PANES_TOP + LOGO_ROW);
    assert_eq!(rows_top(&w), ROWS_TOP, "no window buttons over the window");
    // macOS's window buttons, as measured: 28 px high from the top,
    // well above the rows.
    w.win_mut().window_buttons = Some(crate::model::layout::Rect::new(7.0, 0.0, 70.0, 28.0));
    assert_eq!(rows_top(&w), ROWS_TOP, "clear of buttons 28 px high");
    // Buttons reaching lower push the logo and the rows down, the logo
    // 8 px under them.
    w.win_mut().window_buttons = Some(crate::model::layout::Rect::new(7.0, 10.0, 70.0, 30.5));
    assert_eq!(rows_top(&w), 49.0 + LOGO_ROW);
    let top = rows_top(&w);
    let sp = split(&w, 900.0);
    assert_eq!(sp.agents_top + sp.agents, top + view_height(top, 900.0), "the view starts where the rows do");
    // A mismeasure far down the window moves them no further than
    // twice the usual top.
    w.win_mut().window_buttons = Some(crate::model::layout::Rect::new(7.0, 400.0, 70.0, 28.0));
    assert_eq!(rows_top(&w), ROWS_TOP_MOST);
}

#[test]
fn agents_are_grouped_working_idle_done_by_their_titles_spinner() {
    // A spinner first in its title is working, `✳` idle,
    // an exited one done; each group only when it has any.
    assert!(title_working(Some("⠂ Fixing the login bug")) && title_working(Some("◐ build")));
    assert!(!title_working(Some("✳ Fixing the login bug")) && !title_working(Some("cargo run")));
    assert!(!title_working(None));
    assert_eq!(working_for(std::time::Duration::from_secs(133)).in_english(), "2m 13s");
    assert_eq!(working_for(std::time::Duration::from_secs(9)).in_english(), "9s");
    assert_eq!(working_for(std::time::Duration::from_secs(3900)).in_english(), "1h 5m");
    let mut w = workspace();
    let build = MachineId::of(&fingerprint(3));
    let mut busy = session("busy", &[("agent-a", TerminalState::Running)]);
    busy.terminals[0].title = Some("⠋ Writing tests".into());
    let mut waiting = session("waiting", &[("agent-b", TerminalState::Running)]);
    waiting.terminals[0].title = Some("✳ Writing docs".into());
    w.on_machine_sessions(&build, vec![busy, waiting]);
    let (rows, _) = agent_rows(&w);
    assert_eq!(
        kinds(&rows),
        ["Agents", "Working", "agent yori-fake-agent busy · build", "Idle", "agent yori-fake-agent waiting · build"]
    );
    let working = agents(&w).into_iter().find(|a| a.state == State::Working).unwrap();
    assert!(working.held.is_some(), "timed from when the app first saw its spinner");
    assert_eq!(working.line.in_english(), "Writing tests", "its spinner isn't in its title");
}

/// `state` at `turn`, this person having seen `seen` turns.
fn reporting(state: yori_client::AgentState, turn: u64, seen: u64) -> Option<yori_client::Agent> {
    Some(yori_client::Agent {
        state,
        needs: None,
        app: Some("tool".into()),
        title: Some(format!("{state:?} at {turn}")),
        msg: Some("Run the migration?".into()),
        progress: None,
        turn,
        held_when_heard: std::time::Duration::from_secs(5),
        heard: std::time::Instant::now(),
        seen,
        asked_at: None,
        moved_since_asked: false,
    })
}

#[test]
fn agents_are_grouped_by_their_reported_state_most_urgent_first_and_a_reporter_outside_the_catalog_too() {
    // What a program reports decides; a catalog
    // agent that doesn't report keeps the spinner's reading; a program
    // outside the catalog that reports is an agent too, with our
    // generic mark and the name it reports; exited last.
    use yori_client::AgentState::{Blocked, Done, Idle, Working};
    let mut w = workspace();
    let build = MachineId::of(&fingerprint(3));
    let mut s = session(
        "api",
        &[
            ("agent-idle", TerminalState::Running),
            ("t-done-seen", TerminalState::Running),
            ("t-finished", TerminalState::Running),
            ("t-working", TerminalState::Running),
            ("agent-asks", TerminalState::Running),
            ("t-plain", TerminalState::Running),
            ("agent-gone", TerminalState::Running),
        ],
    );
    s.terminals[1].agent = reporting(Done, 2, 2);
    s.terminals[2].agent = reporting(Idle, 3, 2);
    s.terminals[3].agent = reporting(Working, 1, 1);
    s.terminals[4].agent = reporting(Blocked, 1, 1);
    w.on_machine_sessions(&build, vec![s.clone()]);
    let (rows, _) = agent_rows(&w);
    assert_eq!(
        kinds(&rows),
        [
            "Agents",
            "Needs you",
            "agent yori-fake-agent api · build",
            "Finished",
            "agent - api · build",
            "Working",
            "agent - api · build",
            "Idle",
            "agent yori-fake-agent api · build",
            "agent - api · build",
            "agent yori-fake-agent api · build",
        ]
    );
    let all = agents(&w);
    let asks = all.iter().find(|a| a.state == State::NeedsYou).unwrap();
    assert_eq!(asks.line.in_english(), "Run the migration?", "its message while it needs you");
    let finished = all.iter().find(|a| a.state == State::Finished).unwrap();
    assert_eq!((finished.name.in_english(), finished.line.in_english()), ("tool".into(), "Idle at 3".into()));
    assert_eq!(finished.mark, crate::model::catalog::Mark::generic(), "outside the catalog: our generic mark");
    assert!(finished.held.is_some_and(|h| h.as_secs() >= 5), "its time from what its machine said");
    // A reporter that ended while reporting stays listed, exited; one
    // whose record went while it ran is no agent any more.
    s.terminals[2].state = TerminalState::Exited { code: Some(0), ended_by: None };
    s.terminals[2].agent = None;
    s.terminals[3].agent = None;
    s.terminals[6].state = TerminalState::Exited { code: Some(0), ended_by: None };
    s.terminals[6].program = None;
    w.on_machine_sessions(&build, vec![s]);
    let exited: Vec<String> =
        agents(&w).iter().filter(|a| a.state == State::Exited).map(|a| a.name.in_english()).collect();
    assert_eq!(exited, ["tool", "Fake Agent"]);
    assert!(!agents(&w).iter().any(|a| a.address.ends_with("t-working")), "{:?}", agents(&w));
    assert_eq!(crate::model::agent_list::needing_you(&agents(&w)), 1);
}

#[test]
fn pins_and_groups_are_reordered_by_dropping_them_between_rows() {
    // Let go between rows, a pin or a group moves there.
    use yori_client::{Group, Pin, PinItem, Pins};
    let mut w = workspace();
    let build = MachineId::of(&fingerprint(3));
    let (a, b, c, d) = (PinId::fresh(), PinId::fresh(), PinId::fresh(), PinId::fresh());
    let g = GroupId::fresh();
    let pins = Pins {
        pinned: vec![
            Pinned::Pin(Pin { id: a, folder: "/home/b/a".into() }),
            Pinned::Pin(Pin { id: b, folder: "/home/b/b".into() }),
            Pinned::Group(Group {
                id: g,
                name: "g".into(),
                pins: vec![Pin { id: c, folder: "/home/b/c".into() }, Pin { id: d, folder: "/home/b/d".into() }],
            }),
        ],
        read_only: None,
        kept_unseen: 0,
    };
    w.on_machine_pins(&build, Some(pins));
    w.on_machine_reach(&build, crate::model::machines::Reach::online(std::time::Duration::from_millis(2)));
    let order = |w: &Workspace| -> Vec<String> {
        let (rows, _) = rows(w);
        kinds(&rows).into_iter().filter(|k| k.contains("pin ") || k.starts_with("group")).collect()
    };
    // b before a, at the top.
    w.place_pin(&build, PinItem::Pin(b), Some(PinItem::Pin(a)), None).unwrap();
    assert_eq!(order(&w), ["pin /home/b/b", "pin /home/b/a", "group g", "  pin /home/b/c", "  pin /home/b/d"]);
    // The group to the top.
    w.place_pin(&build, PinItem::Group(g), Some(PinItem::Pin(b)), None).unwrap();
    assert_eq!(order(&w), ["group g", "  pin /home/b/c", "  pin /home/b/d", "pin /home/b/b", "pin /home/b/a"]);
    // d before c, within its group.
    w.place_pin(&build, PinItem::Pin(d), Some(PinItem::Pin(c)), Some(g)).unwrap();
    assert_eq!(order(&w), ["group g", "  pin /home/b/d", "  pin /home/b/c", "pin /home/b/b", "pin /home/b/a"]);
    // c out of its group, to the end of the top level.
    w.place_pin(&build, PinItem::Pin(c), None, None).unwrap();
    assert_eq!(
        order(&w),
        ["pin /home/b/d", "pin /home/b/b", "pin /home/b/a", "pin /home/b/c"],
        "a group of one is undone"
    );
}

#[test]
fn a_collapsed_machine_hides_its_sessions_and_a_long_list_ends_with_how_many_more() {
    let mut w = workspace();
    let build = MachineId::of(&fingerprint(3));
    w.machines.collapsed.insert(build.clone());
    let (rows, _) = rows(&w);
    assert!(!kinds(&rows).contains(&"session deploy".to_string()));
    assert_eq!(scroll_to(&rows, &build), rows.iter().find(|r| r.row == Row::Machine(build.clone())).map(|r| r.y));
    w.machines.collapsed.clear();
    let many: Vec<Session> =
        (0..MAX_SESSION_ROWS + 3).map(|i| session(&format!("s{i}"), &[("t", TerminalState::Running)])).collect();
    w.on_machine_sessions(&build, many);
    let (rows, _) = super::rows(&w);
    assert_eq!(
        rows.iter().filter(|r| matches!(&r.row, Row::Terminal { machine, .. } if *machine == build)).count(),
        MAX_SESSION_ROWS
    );
    assert!(kinds(&rows).contains(&"3 more".to_string()));
}

#[test]
fn a_session_not_running_says_its_most_telling_state_and_a_kept_one_when_it_comes_back() {
    let w = workspace();
    let m = w.machines.get(&MachineId::of(&fingerprint(3))).unwrap();
    let says = |states: &[TerminalState]| {
        let terminals: Vec<_> = states.iter().map(|state| ("t/1", state.clone())).collect();
        let listed = SessionView::from(session("s", &terminals));
        session_meta(m, &listed).map(|meta| (meta.whole().in_english(), meta.under.is_some()))
    };
    let (exited, lost) = (TerminalState::Exited { code: Some(0), ended_by: None }, TerminalState::Lost);
    assert_eq!(says(&[TerminalState::Running, exited.clone()]), None, "one still runs");
    assert_eq!(says(&[TerminalState::Running, TerminalState::Unreachable]), Some(("unreachable".into(), false)));
    assert_eq!(says(&[lost, exited]), Some(("exited".into(), false)));
    let kept = "lost (kept): comes back when build next starts";
    assert_eq!(says(&[TerminalState::LostKept]), Some((kept.into(), true)), "on a second line");
}
