use super::super::tests::scratch;
use super::*;
use crate::model::quick_actions::{Action, Builtin, Definition, Edited, Machines, Placed, Surface};

const ONE: &str = "[[action]]\nid = \"a\"\nlabel = \"One\"\nkind = \"builtin\"\nbuiltin = \"find\"\n\
                   [surfaces]\npane_bar = [\"a\"]\n";

fn read(dir: &Path, last: &QuickActions) -> (QuickActions, Vec<String>) {
    let mut problems = Vec::new();
    let read = load(dir, last, &mut problems);
    (read, problems)
}

/// The edit from `from` to what `change` makes of it.
fn edited(from: &QuickActions, change: impl FnOnce(&mut QuickActions)) -> Change {
    let mut to = from.clone();
    change(&mut to);
    Change::Edit(Box::new(Edited { from: from.clone(), to, named: Vec::new() }))
}

fn new_one() -> Change {
    let definition = Definition { label: "New".into(), does: Does::Builtin(Builtin::Find), machines: Machines::Every };
    edited(&QuickActions::default(), |all| all.actions.push(Action { handle: "new".into(), definition }))
}

#[test]
fn a_file_that_cant_be_read_keeps_the_last_actions_and_is_never_written_over() {
    let dir = scratch("actions-read");
    let path = dir.join(FILE);
    assert_eq!(read(&dir, &QuickActions::default()), (QuickActions::default(), Vec::new()), "no file, no problem");
    std::fs::write(&path, ONE).unwrap();
    let (last, problems) = read(&dir, &QuickActions::default());
    assert_eq!((last.actions.len(), problems.len()), (1, 0), "{problems:?}");
    let kept = |says: &str| {
        let (now, problems) = read(&dir, &last);
        assert_eq!(now, last, "{says}");
        let [problem] = problems.as_slice() else { panic!("{problems:?}") };
        assert!(problem.starts_with(FILE) && problem.contains(says), "{problem}");
        assert!(change(&dir, &new_one()).unwrap_err().starts_with(FILE));
    };
    std::fs::write(&path, "[[action]").unwrap();
    kept("line 1");
    std::fs::write(&path, "#".repeat(MAX_FILE as usize + 1)).unwrap();
    kept("isn't read");
    std::fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(dir.join("gone.toml"), &path).unwrap();
    kept("links to a file that isn't there");
    std::fs::remove_file(&path).unwrap();
    assert_eq!(read(&dir, &last).0, QuickActions::default(), "deleted: the defaults, not the last ones");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_new_file_is_its_owners_only_and_a_change_is_there_at_the_next_read() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = scratch("actions-write");
    change(&dir, &new_one()).unwrap();
    assert_eq!(std::fs::metadata(dir.join(FILE)).unwrap().permissions().mode() & 0o777, 0o600);
    let (now, problems) = read(&dir, &QuickActions::default());
    assert_eq!((now.actions[0].definition.label.as_str(), problems.len()), ("New", 0));
    let before_len = now.surfaces.list(Surface::PaneBar).len();
    let place = edited(&now, |all| all.append(Surface::PaneBar, None, Placed::Action("new".into())));
    change(&dir, &place).unwrap();
    assert_eq!(read(&dir, &now).0.surfaces.list(Surface::PaneBar).len(), before_len + 1);
    let nearly = format!("#{}\n", "x".repeat(MAX_FILE as usize - 10));
    std::fs::write(dir.join(FILE), &nearly).unwrap();
    assert!(change(&dir, &new_one()).unwrap_err().contains("1024 KiB"));
    assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), nearly);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_icon_that_isnt_there_is_said_and_costs_nothing() {
    let dir = scratch("actions-icon");
    let text = "[[action]]\nid = \"a\"\nlabel = \"One\"\nkind = \"snippet\"\nsnippet = \"s\"\nicon = \"mine.svg\"\n";
    std::fs::write(dir.join(FILE), text).unwrap();
    let (now, problems) = read(&dir, &QuickActions::default());
    assert_eq!(now.actions.len(), 1);
    assert!(problems.len() == 1 && problems[0].contains("`mine.svg`"), "{problems:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
