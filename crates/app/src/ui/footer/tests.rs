use crate::language::{Languages, Origin, Tag};
use crate::model::keymap::{Keymap, Platform};
use crate::model::machines::{MachineId, tests_support::fingerprint};
use crate::model::theme::Theme;
use crate::model::workspace::{Daemon, SIDEBAR_DEFAULT, SIDEBAR_MIN, Workspace};
use crate::ui::scene::{Item, Look, Scene, Target, build, geometry};
use crate::ui::terminal::Terminals;
use crate::ui::text::Fonts;

fn drawn(w: &mut Workspace, language: &str, hover: Option<Target>) -> Scene {
    let theme = Theme::dark();
    let terminals = Terminals::default();
    w.set_geometry(geometry(w, &theme, (8.0, 20.0)));
    let look = Look {
        languages: &Languages::choose(&Tag::parse(language).unwrap(), &[]).unwrap(),
        theme: &theme,
        dressed: None,
        mono_size: 13.0,
        ui_size: 13.0,
        cell: (8.0, 20.0),
        platform: Platform::Mac,
        focused: true,
        hover,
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

type State = (&'static str, fn(&mut Workspace));

/// Each thing the footer says in words of its own: the message's name, and
/// what brings it.
const STATES: [State; 4] = [
    ("footer.connecting", |_| {}),
    ("footer.unavailable", |w| w.daemon = Daemon::Unavailable("gone".into())),
    ("footer.new_build", |w| w.new_build = true),
    ("footer.problems", |w| w.problems = vec!["one".into(), "two".into()]),
];

fn workspace(width: f32) -> Workspace {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "box".into(), Some("/home/me".into()));
    w.on_this_machine(MachineId::of(&fingerprint(1)), "laptop".into());
    w.size_node(&"sidebar".into(), width);
    w
}

#[test]
fn whatever_the_footer_says_is_a_message_and_whole_in_its_tooltip_where_cut() {
    for (language, width) in [("en", SIDEBAR_DEFAULT), ("en", SIDEBAR_MIN), ("qps-Ploc", SIDEBAR_MIN)] {
        for (name, state) in STATES {
            let mut w = workspace(width);
            state(&mut w);
            let s = drawn(&mut w, language, None);
            let texts =
                s.items.iter().filter_map(|item| if let Item::Text { text, .. } = item { Some(text) } else { None });
            let words = texts.clone().find(|text| text.message() == Some(name)).expect(name);
            let tip = s.hits.iter().find(|hit| hit.target == Target::FooterNote);
            assert_eq!(tip.is_some(), words.is_cut(), "{language} {name} at {width} px: {words:?}");
            if let Some(tip) = tip {
                assert!(matches!(tip.label.origin(), Origin::Message { .. }) && !tip.label.is_cut());
            }
        }
    }
}

#[test]
fn a_tooltip_wider_than_the_window_goes_on_to_more_lines() {
    let mut w = workspace(SIDEBAR_DEFAULT);
    let said = "a word ".repeat(60);
    w.say(said.trim());
    let s = drawn(&mut w, "en", Some(Target::FooterNote));
    let lines: Vec<(f32, &str)> = s
        .items
        .iter()
        .rev()
        .map_while(|item| if let Item::Text { x, text, .. } = item { Some((*x, text.text())) } else { None })
        .collect();
    assert!(lines.len() > 1, "{lines:?}");
    let whole: Vec<&str> = lines.iter().rev().map(|(_, line)| *line).collect();
    assert_eq!(whole.join(" "), said.trim());
}

#[test]
fn custom_account_gaps_separate_the_avatar_status_and_buttons() {
    use super::{Piece, Rect, account_slots};
    let row = Rect::new(0., 0., 240., 32.);
    let slots = account_slots(row, &[Piece::Avatar, Piece::Status, Piece::AddMachine, Piece::Settings]);
    assert_eq!(slots.len(), 4);
    assert_eq!(slots[0].1.x, row.x);
    assert_eq!(slots[3].1.right(), row.right());
    for pair in slots.windows(2) {
        assert_eq!(pair[1].1.x - pair[0].1.right(), super::bar_row::GAP);
    }
}
