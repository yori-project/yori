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
        dressed: None,
        mono_size: 13.0,
        ui_size: 13.0,
        cell: (8.0, 20.0),
        platform: Platform::Mac,
        focused: true,
        hover: None,
        hover_in: None,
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

#[test]
fn pane_bar_quick_actions_render_inline_when_wide_and_collapse_to_menu_when_narrow() {
    use crate::model::quick_actions::{QuickActions, Surfaces, parse};
    use crate::model::workspace::quick_actions::{MoreAnchor, PressedAt};
    use crate::ui::scene::Target;

    let (mut w, _build, pane) = far_shell(3);
    let toml = r#"
[[action]]
id = "changes"
label = "Changes"
kind = "panel"
panel = "changes"

[[action]]
id = "folders"
label = "Folders"
kind = "panel"
panel = "folders"

[[action]]
id = "worktrees"
label = "Worktrees"
kind = "panel"
panel = "worktrees"

[[action]]
id = "history"
label = "History"
kind = "panel"
panel = "history"

[surfaces]
pane_bar = ["changes", "folders", "worktrees", "history"]
"#;
    let parsed = parse(toml, &Surfaces::default()).expect("valid actions.toml");
    assert!(parsed.problems.is_empty(), "unexpected parse problems: {:?}", parsed.problems);
    w.quick_actions.file = QuickActions { actions: parsed.actions, surfaces: parsed.surfaces };

    // Wide bar: all four quick actions appear inline, no ⚡ overflow button.
    let wide = draw_scene(&mut w, 960.0);
    let inline_hits = wide
        .hits
        .iter()
        .filter(|h| matches!(&h.target, Target::QuickAction(_, PressedAt::PaneBar(p), _) if *p == pane))
        .count();
    let menu_hits = wide
        .hits
        .iter()
        .filter(|h| matches!(&h.target, Target::MoreActions(MoreAnchor::Pane(p), _) if *p == pane))
        .count();
    assert_eq!(inline_hits, 4, "expected 4 inline quick actions on wide bar");
    assert_eq!(menu_hits, 0, "expected no overflow button on wide bar");

    // Narrow bar: inline actions fold into the single ⚡ menu button while keeping split.
    let narrow = draw_scene(&mut w, 300.0);
    let narrow_inline = narrow
        .hits
        .iter()
        .filter(|h| matches!(&h.target, Target::QuickAction(_, PressedAt::PaneBar(p), _) if *p == pane))
        .count();
    let narrow_menu: Vec<&str> = narrow
        .hits
        .iter()
        .filter(|h| matches!(&h.target, Target::MoreActions(MoreAnchor::Pane(p), _) if *p == pane))
        .map(|h| h.label.text())
        .collect();
    assert_eq!(narrow_inline, 0, "inline actions should fold on narrow bar");
    assert_eq!(narrow_menu, ["Quick actions (4)"]);
}

#[test]
fn invite_sits_left_of_mic_so_social_controls_stay_at_the_outer_end() {
    use crate::model::mic::MicHit;
    use crate::ui::scene::Target;

    let (mut w, build, pane) = far_shell(3);
    w.machines.get_mut(&build).unwrap().mic_supported = true;
    w.quick_actions.file.surfaces = crate::model::quick_actions::Surfaces::default();

    let scene = draw_scene(&mut w, 960.0);
    let invite_x = scene.hits.iter().find(|h| h.target == Target::Invite(pane)).expect("invite button").rect.x;
    let mic_x = scene.hits.iter().find(|h| h.target == Target::Mic(MicHit::Pane(pane))).expect("mic button").rect.x;
    let browser_x = scene.hits.iter().find(|h| h.target == Target::SplitBrowser(pane)).expect("browser button").rect.x;
    assert!(
        invite_x < mic_x && mic_x < browser_x,
        "expected Invite ({invite_x}) < Mic ({mic_x}) < Browser ({browser_x})"
    );
}

#[test]
fn top_bar_embeds_mic_inside_search_box_with_quick_actions_to_the_left() {
    use crate::model::mic::MicHit;
    use crate::model::quick_actions::{QuickActions, Surfaces, parse};
    use crate::model::workspace::quick_actions::PressedAt;
    use crate::ui::scene::Target;

    let (mut w, build, _) = far_shell(3);
    w.machines.get_mut(&build).unwrap().mic_supported = true;
    let toml = r#"
[[action]]
id = "changes"
label = "Changes"
kind = "panel"
panel = "changes"

[surfaces]
top_bar = ["changes"]
"#;
    let parsed = parse(toml, &Surfaces::default()).expect("valid actions.toml");
    w.quick_actions.file = QuickActions { actions: parsed.actions, surfaces: parsed.surfaces };

    let scene = draw_scene(&mut w, 1000.0);
    let quick = scene
        .hits
        .iter()
        .find(|h| matches!(&h.target, Target::QuickAction(_, PressedAt::TopBar, _)))
        .expect("top bar quick action")
        .rect;
    let jump = scene.hits.iter().find(|h| h.target == Target::Jump).expect("jump search box").rect;
    let mic = scene.hits.iter().find(|h| h.target == Target::Mic(MicHit::TopPill)).expect("top bar mic").rect;
    assert!(quick.right() < jump.x, "quick actions ({}) sit left of search ({})", quick.right(), jump.x);
    assert!((mic.x - (jump.right() + 1.0)).abs() < 0.5, "mic ({}) sits inside search right ({})", mic.x, jump.right());
    assert!((mic.y - jump.y).abs() < 0.5 && (mic.h - jump.h).abs() < 0.5);
}
