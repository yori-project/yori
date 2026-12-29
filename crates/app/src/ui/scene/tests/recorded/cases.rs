//! The windows recorded: the acceptance's own set (three sizes, the
//! sidebar full and as the rail, nothing beside the panes and each panel in
//! turn), then one for each rule that set never reaches.

use super::fixture;
use crate::model::layout::Rect;
use crate::model::theme::Theme;
use crate::model::workspace::tests::T;

/// One thing a case changes in the fixture's window.
type Set = fn(&mut T);

/// What a case is called for, and what makes it so.
type Named = (&'static str, Set);

pub(super) struct Case {
    pub name: String,
    pub theme: Theme,
    pub size: (f32, f32),
    set: Vec<Set>,
}

impl Case {
    fn of(name: &str, theme: Theme, size: (f32, f32), set: &[Set]) -> Case {
        Case { name: format!("{name}-{}", theme.name.to_lowercase().replace(' ', "-")), theme, size, set: set.to_vec() }
    }

    /// The window as this case has it, not measured or drawn yet.
    pub fn window(&self) -> T {
        let mut w = fixture::window();
        w.win_mut().window = self.size;
        for set in &self.set {
            set(&mut w);
        }
        w
    }
}

const SIZES: [(f32, f32); 3] = [(1440.0, 900.0), (960.0, 640.0), (700.0, 500.0)];
const LARGE: (f32, f32) = SIZES[0];
const SMALL: (f32, f32) = SIZES[2];
/// Too narrow for the sidebar's least beside the panes'.
const NARROW: (f32, f32) = (560.0, 500.0);

fn full(_: &mut T) {}

fn rail(w: &mut T) {
    w.close_sidebar();
}

fn nothing(_: &mut T) {}

fn asked_open(w: &mut T) {
    w.open_sidebar();
}

fn widest(w: &mut T) {
    w.size_node(&"sidebar".into(), 400.0);
}

fn least(w: &mut T) {
    w.size_node(&"sidebar".into(), 200.0);
}

/// macOS's buttons where a floating theme seats them.
fn buttons(w: &mut T) {
    w.win_mut().window_buttons = Some(Rect::new(24.0, 21.0, 54.0, 14.0));
}

/// Buttons reaching past the panes' top.
fn low_buttons(w: &mut T) {
    w.win_mut().window_buttons = Some(Rect::new(24.0, 40.0, 54.0, 30.5));
}

/// Buttons measured where none could be.
fn mismeasured_buttons(w: &mut T) {
    w.win_mut().window_buttons = Some(Rect::new(24.0, 400.0, 54.0, 14.0));
}

fn many_agents(w: &mut T) {
    fixture::more_agents(w, 40);
}

/// Both lists scrolled, part of a row in view at each end.
fn scrolled(w: &mut T) {
    w.win_mut().scroll_to("machines", 73.0);
    w.win_mut().scroll_to("agents", 41.0);
}

fn quick_start(w: &mut T) {
    w.win_mut().quick_start = Some(crate::model::quick_start::QuickStart::new());
}

/// The first pane alone in its tab.
fn zoomed(w: &mut T) {
    let _ = w.toggle_zoom(None);
}

/// A theme with none of the shipped ones' insets, gaps or bars.
fn a_persons_theme() -> Theme {
    let text = "name = \"Roomy\"\n[pane]\ngap = 5\npadding_x = 9\npadding_y = 6\n[chrome]\ninset = 17\nradius = 9\n";
    let (theme, problems) = Theme::from_file(text);
    assert!(problems.is_empty(), "{problems:?}");
    theme
}

pub(super) fn all() -> Vec<Case> {
    let shipped = [Theme::dark(), Theme::light()];
    let shipped = shipped.iter().flat_map(|theme| asked_for(theme).into_iter().chain(missed(theme)));
    shipped.chain(roomy()).collect()
}

/// What the gate's acceptance compares.
fn asked_for(theme: &Theme) -> Vec<Case> {
    let sidebars: [Named; 2] = [("full", full), ("rail", rail)];
    let beside: [Named; 5] = [
        ("alone", nothing),
        ("chat", fixture::chat),
        ("expanded", fixture::chat_expanded),
        ("shells", fixture::shells),
        ("extension", fixture::extension),
    ];
    let mut cases = Vec::new();
    for size in SIZES {
        for (sidebar, set) in sidebars {
            for (panel, open) in beside {
                cases.push(Case::of(&format!("{}-{sidebar}-{panel}", size.0), theme.clone(), size, &[set, open]));
            }
        }
    }
    cases
}

/// What it misses.
fn missed(theme: &Theme) -> Vec<Case> {
    use fixture::{chat, extension, no_agents, note, shells};
    let case = |name: &str, size, set: &[Set]| Case::of(name, theme.clone(), size, set);
    vec![
        case("chosen-400-narrowed", SMALL, &[widest]),
        case("too-narrow", NARROW, &[]),
        case("too-narrow-asked-open", NARROW, &[asked_open]),
        case("too-narrow-asked-open-many-agents", NARROW, &[asked_open, many_agents, scrolled]),
        case("buttons-full", LARGE, &[buttons]),
        case("buttons-rail", LARGE, &[buttons, rail]),
        case("low-buttons-full", LARGE, &[low_buttons]),
        case("low-buttons-rail", LARGE, &[low_buttons, rail]),
        case("mismeasured-buttons", LARGE, &[mismeasured_buttons, scrolled]),
        case("note", LARGE, &[note]),
        case("note-least-width", SMALL, &[note, least, scrolled]),
        case("note-rail", LARGE, &[note, rail]),
        case("note-no-agents", SMALL, &[note, no_agents, scrolled]),
        case("many-agents", LARGE, &[many_agents, scrolled]),
        case("many-agents-rail", SMALL, &[many_agents, rail]),
        case("no-agents", LARGE, &[no_agents]),
        case("no-agents-rail", LARGE, &[no_agents, rail]),
        case("scrolled", SMALL, &[scrolled]),
        case("chat-and-extension", LARGE, &[chat, extension]),
        case("chat-and-extension-no-room", (1200.0, 700.0), &[chat, extension]),
        case("shells-and-extension-no-room", (1200.0, 700.0), &[shells, extension]),
        case("chat-with-shells", LARGE, &[shells, chat]),
        case("chat-with-shells-no-room", (960.0, 700.0), &[shells, chat]),
        case("quick-start", LARGE, &[quick_start]),
        case("quick-start-rail", SMALL, &[quick_start, rail]),
        case("zoomed", LARGE, &[zoomed]),
        case("tiny", (120.0, 90.0), &[many_agents, note]),
        case("tiny-asked-open", (120.0, 90.0), &[asked_open, many_agents, note]),
    ]
}

fn roomy() -> Vec<Case> {
    use fixture::{chat, extension, note, shells};
    let case = |name: &str, size, set: &[Set]| Case::of(name, a_persons_theme(), size, set);
    vec![
        case("alone", LARGE, &[]),
        case("rail", LARGE, &[rail]),
        case("buttons-rail", LARGE, &[buttons, rail]),
        case("chat", LARGE, &[chat]),
        case("shells", LARGE, &[shells, rail]),
        case("extension", LARGE, &[extension]),
        case("narrowed", SMALL, &[widest, note, many_agents, scrolled]),
        case("too-narrow", (610.0, 500.0), &[]),
    ]
}
