//! The pane bar's UI layout tests: a plain shell's long title shortens
//! first so port chips, the branch, the diff and the buttons stay drawn.

use crate::model::keymap::Platform;
use crate::model::theme::Theme;
use crate::model::workspace::Workspace;
use crate::model::workspace::tests::{far_shell, terminal};
use crate::ui::scene::{Item, Look, Scene, build, geometry};
use crate::ui::terminal::Terminals;
use crate::ui::text::Fonts;
use std::path::{Path, PathBuf};
use std::time::Instant;
use yori_client::git::Status as GitStatus;
use yori_client::{GitRead, Port, TerminalState};

fn draw_scene(w: &mut Workspace, width: f32) -> Scene {
    let theme = Theme::dark();
    let terminals = Terminals::default();
    w.set_window((width, 640.0), None);
    w.set_geometry(geometry(w, &theme, (8.0, 20.0)));
    let look = Look {
        languages: &crate::language::Languages::default(),
        theme: &theme,
        mono_size: 13.0,
        ui_size: 13.0,
        cell: (8.0, 20.0),
        platform: Platform::Mac,
        focused: true,
        hover: None,
        pointer: (-1.0, -1.0),
        terminals: &terminals,
        blink_on: true,
        dragging: None,
        form: None,
        files: Default::default(),
        find: None,
        link: None,
    };
    build(w, &look, &mut Fonts::bundled())
}

#[test]
fn a_plain_shells_long_title_shortens_while_keeping_chips_branch_and_buttons() {
    let (mut w, build, pane) = far_shell(3);
    let mut far = terminal("far", TerminalState::Running);
    let long_title = "/bin/sh -c 'export PATH=/tmp/yori-scratch/machines/build/bin:/usr/bin:/bin; exec /bin/sh -l --norc --noprofile'";
    far.terminals[0].title = Some(long_title.to_string());
    far.terminals[0].folder = Some(PathBuf::from("/home/dev/api"));
    far.terminals[0].ports = vec![Port::at(3000, "127.0.0.1".parse().unwrap())];
    w.on_machine_sessions(&build, vec![far]);
    w.bar_turn(Instant::now());
    w.on_git_checked(&build, Ok(true));
    w.on_git_read(
        &build,
        Path::new("/home/dev/api"),
        Ok(GitRead::Repository(GitStatus {
            root: PathBuf::from("/home/dev/api"),
            branch: Some("main".into()),
            added: 3,
            removed: 1,
            ..GitStatus::default()
        })),
    );

    // At an ordinary 960 px window, the long title shortens with an
    // ellipsis while the port chip, branch, diff and split button all stay.
    let s = draw_scene(&mut w, 960.0);
    let dropped = s.bars.iter().find(|(id, _)| *id == pane).map(|(_, d)| d.as_slice()).unwrap_or(&[]);
    assert!(!dropped.contains(&"ports"), "port chip stayed: {dropped:?}");
    assert!(!dropped.contains(&"branch"), "branch stayed: {dropped:?}");
    assert!(!dropped.contains(&"diff"), "diff stayed: {dropped:?}");
    assert!(!dropped.contains(&"split"), "split stayed: {dropped:?}");
    let texts: Vec<&str> = s
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Text { text, .. } => Some(text.text()),
            _ => None,
        })
        .collect();
    assert!(texts.iter().any(|t| t.starts_with("bin/sh -c ") && t.ends_with('…')), "title shortened: {texts:?}");
    assert!(texts.contains(&"3000 ↗"), "port chip drawn: {texts:?}");
    assert!(texts.contains(&"main"), "branch drawn: {texts:?}");
    assert!(texts.contains(&"+3"), "diff drawn: {texts:?}");
}
