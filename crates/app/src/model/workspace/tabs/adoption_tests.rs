use super::super::tests::{structured, with_machines};
use super::*;
use crate::model::commands::Command;
use yori_client::{Role, Session};

#[test]
fn viewer_adopts_the_first_owner_layout_without_another_attachment() {
    for (before, after) in
        [(&["one"][..], &[&["one"][..]][..]), (&["one", "two", "gone"][..], &[&["two", "new"][..], &["one"][..]][..])]
    {
        let (mut w, _, machine) = with_machines();
        w.on_machine_reach(&machine, Reach::online(std::time::Duration::from_millis(3)));
        let viewer = |terminals: &[&str], tabs: &[&[&str]]| Session {
            role: Role::Viewer,
            ..structured("pair", terminals, tabs)
        };
        w.on_machine_sessions(&machine, vec![viewer(before, &[])]);
        w.run(Command::OpenSession, &["pair".into(), "kai-box".into()]).unwrap();
        let initial = w.take_effects();
        let pane_for = |name: &str| {
            initial
                .iter()
                .find_map(|effect| match effect {
                    Effect::Attach { pane, terminal, .. } if terminal.as_str() == name => Some(*pane),
                    _ => None,
                })
                .unwrap()
        };
        let one = pane_for("one");
        w.layout.focus(one);
        let next: Vec<_> = after.iter().flat_map(|tab| tab.iter().copied()).collect();
        w.on_machine_sessions(&machine, vec![viewer(&next, after)]);
        let effects = w.take_effects();
        for e in &effects {
            match e {
                Effect::Attach { terminal, .. } => assert_eq!(terminal.as_str(), "new", "{effects:?}"),
                Effect::Detach { pane } => assert_eq!(*pane, pane_for("gone")),
                Effect::Leave { .. } | Effect::Arrange { .. } => panic!("{effects:?}"),
                _ => {}
            }
        }
        let listed = super::super::tests::listed_again(w.sessions_of(&machine));
        w.on_machine_sessions(&machine, listed);
        assert!(
            !w.take_effects()
                .iter()
                .any(|e| matches!(e, Effect::Attach { .. } | Effect::Detach { .. } | Effect::Leave { .. }))
        );
        for (key, pane) in &w.strip.pane_ids {
            assert_eq!(w.strip.pane_keys.get(pane), Some(key));
        }
        assert_eq!(w.layout.stored_focus(), Some(one));
        assert_eq!(w.panes[&one].terminal.as_ref().unwrap().as_str(), "one");
        if before.len() == 1 {
            w.run(Command::ClosePane, &[]).unwrap();
            assert!(!w.panes.contains_key(&one));
        } else {
            assert!(effects.contains(&Effect::Detach { pane: pane_for("gone") }));
            assert!(effects.iter().any(|e| matches!(e, Effect::Attach{terminal,..} if terminal.as_str()=="new")));
            assert_eq!(w.panes[&pane_for("two")].terminal.as_ref().unwrap().as_str(), "two");
        }
    }
}

#[test]
fn viewer_adopts_a_lost_replacement_and_leaves_the_old_attachment() {
    let (mut w, _, machine) = with_machines();
    w.on_machine_reach(&machine, Reach::online(std::time::Duration::from_millis(3)));
    let viewer = Session { role: Role::Viewer, ..structured("pair", &["old"], &[]) };
    w.on_machine_sessions(&machine, vec![viewer]);
    w.run(Command::OpenSession, &["pair".into(), "kai-box".into()]).unwrap();
    w.take_effects();
    let mut next = Session { role: Role::Viewer, ..structured("pair", &["lost"], &[&["lost"]]) };
    next.terminals[0].state = TerminalState::Lost;
    w.on_machine_sessions(&machine, vec![next]);
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e,Effect::Leave{session,..} if session.as_str()=="pair")), "{effects:?}");
}
