mod access;
mod asked;
mod backgrounds;
mod empty_blocks;
mod recorded;
mod terminal_sizes;
mod worst_layout;

use super::*;
use crate::model::blocks::LookNumbers;
use crate::model::files::InTree;
use crate::model::keymap::Keymap;
use crate::model::layouts::read;
use crate::model::strip;
use crate::model::workspace::tests::{T, connected, terminal};
use yori_client::TerminalState;

fn workspace(sidebar: bool) -> Workspace {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "box".into(), None);
    w.win_mut().sidebar_visible = sidebar;
    w
}

#[test]
fn the_window_follows_the_design_with_nothing_across_the_top_or_bottom() {
    let w = workspace(true);
    let g = geometry(&w, &Theme::dark(), (8.0, 20.0));
    // The sidebar's card (4 px short of its 260 px), then one 10 px gap
    // between every card: the edges, the strip's 36 px card, the panes.
    assert_eq!(
        g.pane_area,
        Some(Rect::new(256.0 + 10.0, 10.0 + 36.0 + 10.0, 1440.0 - 266.0 - 10.0, 900.0 - 20.0 - 46.0))
    );
    assert_eq!(g.gap, 10.0);
    assert_eq!(g.bar, 41.0);
    // Collapsed, the rail's 44 px moved one inset in, then the gap.
    let rail = geometry(&workspace(false), &Theme::dark(), (8.0, 20.0));
    assert_eq!(rail.pane_area.unwrap().x, 6.0 + 44.0 - 4.0 + 10.0);
}

#[test]
fn jump_anywhere_ends_the_strip_and_the_sidebar_starts_level_with_the_panes() {
    let theme = Theme::dark();
    let terminals = super::super::terminal::Terminals::default();
    let mut fonts = Fonts::bundled();
    for sidebar in [true, false] {
        let mut w = workspace(sidebar);
        w.set_geometry(geometry(&w, &theme, (8.0, 20.0)));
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
        let s = build(&w, &look, &mut fonts);
        let g = geometry(&w, &theme, (8.0, 20.0));
        // One box, at the strip's right end, in its row (the owner,
        // 2026-11-12): none above the sidebar or in the rail.
        let jumps: Vec<&Hit> = s.hits.iter().filter(|h| h.target == Target::Jump).collect();
        assert_eq!(jumps.len(), 1, "sidebar {sidebar}");
        let (b, compact) = s.jump.unwrap();
        assert_eq!(jumps[0].rect, b);
        assert!(!compact, "nothing in the strip: room for its words");
        assert!((b.right() - (1440.0 - 10.0)).abs() < 0.01, "at the right end: {b:?}");
        assert_eq!((b.y, b.h), (10.0, 36.0), "a card as tall as the strip's");
        assert!(b.x >= s.new_tab.unwrap().right() + strip::GAP, "after `+`");
        // The sidebar's logo from the panes' top, its rows under it.
        let logo =
            crate::model::sidebar_top::rows_top(&w, s.places.sidebar().unwrap()) - crate::model::sidebar_top::LOGO_ROW;
        assert_eq!(logo, g.pane_area.unwrap().y, "sidebar {sidebar}");
    }
}

#[test]
fn every_icon_only_button_of_the_folders_has_a_tooltip() {
    let m = crate::model::machines::MachineId::new("aaaa");
    let at = InTree { machine: m.clone(), pin: None, path: "api".into() };
    for target in [
        Target::EntryPin(at.clone()),
        Target::EntryTerminal(at.clone()),
        Target::EntryCopy(at.clone()),
        Target::HiddenFiles(m.clone()),
        Target::Folders(m.clone()),
        Target::PinUnpin { machine: m.clone(), pin: yori_client::PinId::fresh() },
    ] {
        assert!(super::super::tooltip::has_tooltip(&target), "{target:?}");
    }
    // A row with its text has none.
    assert!(!super::super::tooltip::has_tooltip(&Target::Entry { at, folder: true }));
}

#[test]
fn every_icon_only_button_of_the_changes_view_has_a_tooltip() {
    use crate::model::changes::Hit;
    let pane = crate::model::layout::PaneId(1);
    for hit in [Hit::StageAll, Hit::UnstageAll, Hit::Discard("notes.txt".into()), Hit::DiscardHunk(0)] {
        assert!(super::super::tooltip::has_tooltip(&Target::Changes(pane, hit.clone())), "{hit:?}");
    }
    // The hunk itself is only where the pointer is, never a button.
    assert!(!super::super::tooltip::has_tooltip(&Target::Changes(pane, Hit::Hunk(0))));
}

#[test]
fn what_a_worktrees_card_says_in_short_has_a_tooltip() {
    use crate::model::worktrees::Hit;
    let pane = crate::model::layout::PaneId(1);
    for hit in [Hit::Branch, Hit::Repository, Hit::Made, Hit::LastCommit].map(|hit| hit("/h/draft".into())) {
        assert!(super::super::tooltip::has_tooltip(&Target::Worktrees(pane, hit.clone())), "{hit:?}");
    }
    // The card itself says all it has to.
    assert!(!super::super::tooltip::has_tooltip(&Target::Worktrees(pane, Hit::Row("/h/draft".into()))));
}

#[test]
fn a_question_asked_in_a_view_is_drawn_at_its_foot() {
    use crate::model::commands::Command;
    use crate::model::machines::MachineId;
    use crate::model::workspace::{Asked, Prompt};
    let mut w = workspace(true);
    w.set_geometry(geometry(&w, &Theme::dark(), (8.0, 20.0)));
    w.run(Command::Settings, &[]).unwrap();
    let pane = w.layout.stored_focus().unwrap();
    let action = Asked::Forget { machine: MachineId::new("aaaa"), leave: None, forget: true };
    let (text, confirm) = ("Discard the changes to notes.txt? This can't be undone.".into(), "Discard changes".into());
    w.win_mut().prompt = Some(Prompt { text, confirm, dimmed: None, action, pane: Some(pane) });
    let s = scene(&w);
    let yes = s.hits.iter().find(|h| h.target == Target::PromptYes).expect("its confirm button");
    let (_, view) = w.pane_rects().into_iter().find(|(id, _)| *id == pane).unwrap();
    assert!(view.contains(yes.rect.x, yes.rect.y), "in the view: {:?} in {view:?}", yes.rect);
    assert_eq!(yes.label.text(), "Discard changes");
}

#[test]
fn a_question_longer_than_its_box_is_drawn_whole() {
    use crate::model::machines::MachineId;
    use crate::model::workspace::{Asked, Prompt};
    let question = "Remove build? This home stops reaching it. Its sessions keep running there. \
                    To use it again, pair or connect it again.";
    let mut w = workspace(true);
    w.set_geometry(geometry(&w, &Theme::dark(), (8.0, 20.0)));
    let action = Asked::Forget { machine: MachineId::new("aaaa"), leave: None, forget: true };
    let (text, confirm) = (question.into(), "Remove".into());
    w.win_mut().prompt = Some(Prompt { text, confirm, dimmed: None, action, pane: None });
    let s = scene(&w);
    let drawn = s.items.iter().filter_map(|item| match item {
        Item::Text { text, .. } if question.contains(text.text()) && text.text().contains(' ') => Some(text.text()),
        _ => None,
    });
    assert_eq!(drawn.collect::<Vec<_>>().join(" "), question);
}

/// A window with two terminals, measured, whose layout is the file's with
/// `root`.
fn showing(root: &str) -> T {
    let mut w = connected(None, vec![terminal("a", TerminalState::Running), terminal("b", TerminalState::Running)]);
    let layout = read(&format!(r#"{{ "format": 1, "root": {root} }}"#)).expect(root);
    w.layouts.yoris = layout.tree(&LookNumbers::default()).into();
    w.set_window((1440.0, 900.0), None);
    let measured = geometry(&w, &Theme::dark(), (8.0, 20.0));
    w.set_geometry(measured);
    w.take_effects();
    w
}

fn scene(w: &Workspace) -> Scene {
    scene_in(w, None)
}

fn scene_in(w: &Workspace, dressed: Option<&crate::ui::dressed::Dressed>) -> Scene {
    with_look(dressed, |look, fonts| build(w, look, fonts))
}

pub(in crate::ui) fn with_look<R>(
    dressed: Option<&crate::ui::dressed::Dressed>,
    draw: impl FnOnce(&Look, &mut Fonts) -> R,
) -> R {
    let theme = Theme::dark();
    let terminals = super::super::terminal::Terminals::default();
    let look = Look {
        languages: &crate::language::Languages::default(),
        theme: dressed.map_or(&theme, |d| &d.theme),
        dressed: dressed.map(|d| d.root()),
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
    draw(&look, &mut Fonts::bundled())
}

fn at(s: &Scene, x: f32, y: f32) -> Option<Target> {
    s.hit(x, y).map(|h| h.target.clone())
}

#[test]
fn only_the_band_above_the_sidebars_rows_and_the_strips_empty_end_move_the_window() {
    let s = scene(&workspace(true));
    let plus = s.new_tab.expect("the strip's +");
    // The strip's empty end, past `+`, to the window's edge and top.
    assert_eq!(at(&s, plus.right() + 1.0, plus.y + 4.0), Some(Target::MoveWindow));
    assert_eq!(at(&s, 1440.0 - 2.0, 2.0), Some(Target::MoveWindow));
    assert_eq!(at(&s, plus.x + 4.0, plus.y + 4.0), Some(Target::NewTab));
    // Not before `+`, where the tabs are, nor below the strip.
    assert_ne!(at(&s, plus.x - 4.0, plus.y + 4.0), Some(Target::MoveWindow));
    assert_ne!(at(&s, plus.right() + 1.0, s.strip.unwrap().bottom() + 1.0), Some(Target::MoveWindow));
    // The band above the sidebar's rows, around the window buttons, but
    // not its edge; Jump anywhere's box, at the strip's end, over the
    // empty end (the owner, 2026-11-12).
    assert_eq!(at(&s, 20.0, 10.0), Some(Target::MoveWindow));
    let jump = s.hits.iter().find(|h| h.target == Target::Jump).unwrap().rect;
    assert_eq!(at(&s, jump.x + 4.0, jump.y + 4.0), Some(Target::Jump));
    assert_eq!(at(&s, 260.0, 10.0), Some(Target::Edge { node: "sidebar".into(), across: true }));
    assert_ne!(
        at(&s, 20.0, s.places.spot(crate::model::blocks::MACHINES).unwrap().slot.y + 1.0),
        Some(Target::MoveWindow)
    );
    // The rail's top, above its first machine; the box is the strip's.
    let rail = scene(&workspace(false));
    assert_eq!(at(&rail, 20.0, 10.0), Some(Target::MoveWindow));
    let jump = rail.hits.iter().find(|h| h.target == Target::Jump).unwrap().rect;
    assert_eq!(at(&rail, jump.x + 4.0, jump.y + 4.0), Some(Target::Jump));
}

#[test]
fn colours_over_colours_mix_as_css_does() {
    let focus = Rgba { r: 0xF2, g: 0xA9, b: 0x3B, a: 0x33 };
    let pane = Rgba::rgb(0x11, 0x14, 0x19);
    assert_eq!(over(focus, pane), Rgba::rgb(0x3E, 0x32, 0x20));
}

#[test]
fn an_open_extension_beside_the_panes_leaves_jump_anywhere_at_the_right_edge() {
    let mut w = workspace(true);
    let drawn = |w: &mut Workspace| {
        w.set_geometry(geometry(w, &Theme::dark(), (8.0, 20.0)));
        (w.win().geometry.unwrap().pane_area.unwrap().w, scene(w).jump.unwrap().0)
    };
    let (panes, jump) = drawn(&mut w);
    w.win_mut().panel.run_sample();
    let (beside, moved) = drawn(&mut w);
    assert!(beside < panes, "the panes make room");
    assert_eq!(moved, jump);
}
