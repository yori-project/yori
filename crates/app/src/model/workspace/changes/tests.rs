use super::super::tests::{connected_one, live};
use super::*;
use crate::model::changes::GitDone;
use crate::model::commands::{Command, Git};
use std::path::Path;
use std::time::Instant;
use yori_client::GitRead;
use yori_client::git::{Changes, ChangesRead, Compare, FileKind, Status, Write};

fn status(root: &str, files: &[(&str, FileKind)]) -> Status {
    Status {
        root: root.into(),
        branch: Some("main".into()),
        files: files
            .iter()
            .map(|(p, k)| yori_client::git::File {
                path: p.to_string(),
                from: None,
                staged: '.',
                unstaged: 'M',
                kind: *k,
                index: None,
            })
            .collect(),
        ..Status::default()
    }
}

/// A pane in `/r/src`, its repository `/r` read by the bar.
fn read_pane(files: &[(&str, FileKind)]) -> (super::super::tests::T, PaneId) {
    let (mut w, pane) = connected_one();
    live(&mut w, pane, "/r/src");
    w.bar_turn(Instant::now());
    let local = w.machines.local_id().clone();
    w.on_git_checked(&local, Ok(true));
    w.on_git_read(&local, Path::new("/r/src"), Ok(GitRead::Repository(status("/r", files))));
    w.take_effects();
    (w, pane)
}

fn git_jobs(effects: &[Effect]) -> Vec<GitJob> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Git { job, .. } => Some(job.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_changes_view_opens_as_a_tab_in_its_session_s_group_and_is_read() {
    let (mut w, pane) = read_pane(&[]);
    w.run(Command::Git(Git::OpenChanges), &[]).unwrap();
    let view = w.layout.focused().unwrap();
    assert_ne!(view, pane);
    let tab = w.layout.tab_of(view).unwrap().id;
    assert_eq!(w.tab_title(tab), "r · changes");
    let groups = w.groups();
    assert_eq!(groups.len(), 1, "in the pane's session's group: {groups:?}");
    assert_eq!(groups[0].tabs.len(), 2);
    assert_eq!(git_jobs(&w.take_effects()), [GitJob::Changes { folder: "/r".into(), compare: Compare::Uncommitted }]);
    // Opening it again goes to it.
    w.focus(pane);
    w.run(Command::Git(Git::OpenChanges), &[]).unwrap();
    assert_eq!(w.layout.focused(), Some(view));
    assert_eq!(w.changes.len(), 1);
    // A read came back; it shows; closing the tab ends it.
    let local = w.machines.local_id().clone();
    let job = GitJob::Changes { folder: "/r".into(), compare: Compare::Uncommitted };
    let mut read = Changes::default();
    *read.status_mut() = status("/r", &[]);
    w.on_git_done(Some(view), &local, job, Ok(GitDone::Changes(ChangesRead::Repository(Box::new(read)))));
    assert!(w.changes[&view].read.is_some());
    w.close_pane(view).unwrap();
    assert!(w.changes.is_empty() && w.layout.tabs().len() == 1);
}

#[test]
fn a_switch_with_changed_files_asks_first_and_one_without_runs_at_once() {
    let (mut w, _) = read_pane(&[("notes.txt", FileKind::Changed), ("new.txt", FileKind::New)]);
    w.run(Command::Git(Git::SwitchBranch), &["feature".into()]).unwrap();
    let prompt = w.win().prompt.clone().expect("asked");
    assert_eq!(prompt.text, "Switch to feature? 1 changed file and 1 new file come with you to feature.");
    assert_eq!(prompt.confirm, "Switch branch");
    assert!(git_jobs(&w.take_effects()).is_empty(), "nothing before the answer");
    w.answer(true);
    let jobs = git_jobs(&w.take_effects());
    assert!(
        matches!(&jobs[..], [GitJob::Write { root, write: Write::Switch { branch, create: false } }] if root == Path::new("/r") && branch == "feature")
    );
    // Refused in git's words: said, and the bar is read again.
    let local = w.machines.local_id().clone();
    let job = jobs[0].clone();
    w.on_git_done(None, &local, job, Err("error: Your local changes would be overwritten by checkout".into()));
    assert!(
        w.win().message.as_ref().map(|said| said.in_english()).as_deref().is_some_and(|m| m.contains("overwritten"))
    );
    assert!(w.take_effects().iter().any(|e| matches!(e, Effect::GitRead { .. })));
    // Nothing changed: no question.
    let (mut w, _) = read_pane(&[]);
    w.run(Command::Git(Git::CreateBranch), &["fix/x".into()]).unwrap();
    assert!(w.win().prompt.is_none());
    assert!(matches!(
        &git_jobs(&w.take_effects())[..],
        [GitJob::Write { write: Write::Switch { create: true, .. }, .. }]
    ));
    assert!(w.run(Command::Git(Git::SwitchBranch), &["-f".into()]).is_err());
}

#[test]
fn the_switchs_question_reads_right_for_one_file_a_cut_read_and_other_terminals() {
    let question = |w: &mut super::super::tests::T| {
        w.run(Command::Git(Git::SwitchBranch), &["feature".into()]).unwrap();
        w.win_mut().prompt.take().map(|p| p.text)
    };
    let (mut w, _) = read_pane(&[("notes.txt", FileKind::Changed)]);
    assert_eq!(question(&mut w).unwrap(), "Switch to feature? 1 changed file comes with you to feature.");
    // A cut read listed only some.
    let (mut w, _) = read_pane(&[("a.txt", FileKind::Changed)]);
    let local = w.machines.local_id().clone();
    let mut cut = status("/r", &[("a.txt", FileKind::Changed)]);
    cut.cut = true;
    w.on_git_read(&local, Path::new("/r/src"), Ok(GitRead::Repository(cut)));
    assert_eq!(question(&mut w).unwrap(), "Switch to feature? At least 1 changed file come with you to feature.");
    // No changed files, three other terminals in the checkout: a capital, and "work".
    let (mut w, _) = read_pane(&[]);
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    let mut extra = Vec::new();
    for i in 0..3 {
        let mut t = sessions[0].terminals[0].clone();
        t.id = yori_client::TerminalId::new(format!("other-{i}"));
        t.folder = Some("/r/docs".into());
        extra.push(t);
    }
    sessions[0].terminals.extend(extra);
    w.on_sessions(sessions);
    let text = question(&mut w).unwrap();
    assert!(text.starts_with("Switch to feature? A terminal in "), "{text}");
    assert!(text.ends_with(" (and 2 more) work here."), "{text}");
    // One alone "works", after the files: "Mind: a terminal …".
    // A plain shell names its program (`sh`): still a terminal, not an agent.
    let (mut w, _) = read_pane(&[("n.txt", FileKind::New)]);
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    let mut t = sessions[0].terminals[0].clone();
    t.id = yori_client::TerminalId::new("other");
    t.folder = Some("/r".into());
    t.program = Some(yori_client::Program { name: "sh".into(), script: None });
    sessions[0].terminals.push(t);
    w.on_sessions(sessions.clone());
    let text = question(&mut w).unwrap();
    assert!(text.contains("1 new file comes with you to feature. Mind: a terminal in "), "{text}");
    assert!(text.ends_with(" works here."), "{text}");
    // A catalog agent there is an agent.
    let stand_in = r##"
[[program]]
id = "yori-fake-agent"
name = "yori-fake-agent"
kind = "agent"
match = ["yori-fake-agent"]
detect = "yori-fake-agent"
start = ["yori-fake-agent"]
mark = { letters = "Y", background = "#4CC38A", foreground = "#072116" }
"##;
    w.catalog = crate::model::catalog::Catalog::of(crate::model::catalog::parse(stand_in).unwrap()).0;
    let last = sessions[0].terminals.len() - 1;
    sessions[0].terminals[last].program = Some(yori_client::Program { name: "yori-fake-agent".into(), script: None });
    w.on_sessions(sessions);
    let text = question(&mut w).unwrap();
    assert!(text.contains("Mind: an agent in "), "{text}");
}

#[test]
fn a_paste_goes_into_the_switchers_filter_or_the_commit_message_never_the_terminal() {
    let (mut w, pane) = read_pane(&[]);
    assert!(!w.git_field_open());
    w.run(Command::Git(Git::SwitchBranch), &[]).unwrap();
    assert!(w.git_field_open());
    assert!(w.paste_into_git_field("feat\u{1b}ure\nsecond line"));
    assert_eq!(w.win().switcher.as_ref().unwrap().filter, "feature");
    assert!(w.win().switcher.is_some(), "still open");
    w.win_mut().switcher = None;
    // The changes view: only while its message is being written.
    w.focus(pane);
    w.run(Command::Git(Git::OpenChanges), &[]).unwrap();
    let view = w.layout.focused().unwrap();
    assert!(!w.git_field_open() && !w.paste_into_git_field("x"));
    w.changes_key(None, "c");
    assert!(w.git_field_open());
    w.changes_key(None, "fix: ");
    assert!(w.paste_into_git_field("the strip\r\nbody"));
    assert_eq!(w.changes[&view].message, "fix: the strip");
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Input { .. })), "nothing reached a terminal");
}

#[test]
fn a_shared_session_offers_no_git_and_a_folder_outside_a_repository_has_no_switcher() {
    let (mut w, pane) = connected_one();
    live(&mut w, pane, "/tmp");
    assert!(w.run(Command::Git(Git::SwitchBranch), &[]).is_err());
    assert!(w.win().switcher.is_none());
}
