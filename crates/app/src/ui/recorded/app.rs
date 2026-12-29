//! The app's own steps from the model to a frame, and from the pointer to
//! the model, as `App` takes them: without its window, which a unit test
//! can't open. `just app-smoke blocks` drives the same through a real one.

use crate::model::blocks;
use crate::model::layout::{PaneId, WindowId};
use crate::model::theme::Theme;
use crate::model::workspace::Workspace;
use crate::ui::scene::{Look, Scene, Target, build, geometry};
use crate::ui::terminal::{Metrics, Terminals};
use crate::ui::text::Fonts;
use crate::ui::{chrome, files, sidebar, sidebar_pointer};

pub(super) const CELL: (f32, f32) = (8.0, 20.0);
pub(super) const TEXT: f32 = 13.0;

/// What `App` keeps beside the model to draw it.
pub(super) struct Drawer {
    pub theme: Theme,
    pub fonts: Fonts,
    terminals: Terminals,
}

/// What a frame is drawn with besides the model: what the pointer is over,
/// and what is being edited in the sidebar.
#[derive(Default)]
pub(super) struct Pointed<'a> {
    pub hover: Option<Target>,
    pub files: files::Editing<'a>,
}

impl Drawer {
    /// `App::apply_theme`: the look's numbers the model needs.
    pub fn new(theme: Theme, w: &mut Workspace) -> Drawer {
        w.layouts.yoris = blocks::yori(&chrome::look_numbers(&theme)).into();
        Drawer { theme, fonts: Fonts::bundled(), terminals: Terminals::default() }
    }

    /// `App::measure`: every window's.
    pub fn measure(&self, w: &mut Workspace) {
        let here = w.layout.current();
        for window in w.layout.windows().to_vec() {
            w.enter(window);
            let g = geometry(w, &self.theme, CELL);
            w.set_geometry(g);
        }
        w.enter(here);
    }

    /// `App::frame`, up to drawing the scene.
    pub fn frame(&mut self, w: &mut Workspace, pointed: Pointed) -> Scene {
        self.measure(w);
        let metrics = Metrics { cell: CELL, size: TEXT, fonts: self.fonts.generation() };
        self.terminals.prepare(w, &mut self.fonts, metrics);
        self.build(w, pointed)
    }

    /// `App::build`: the scene, with no measuring first (`App::rebuild`).
    pub fn build(&mut self, w: &mut Workspace, pointed: Pointed) -> Scene {
        sidebar::note::measure(w, TEXT, &mut self.fonts);
        w.settle_sidebar_anchor();
        let languages = crate::language::Languages::default();
        let look = Look {
            languages: &languages,
            theme: &self.theme,
            mono_size: TEXT,
            ui_size: TEXT,
            cell: CELL,
            platform: w.keymap.platform(),
            focused: true,
            hover: pointed.hover,
            hover_in: None,
            pointer: (-1.0, -1.0),
            terminals: &self.terminals,
            blink_on: true,
            dragging: None,
            form: None,
            files: pointed.files,
            find: None,
            link: None,
        };
        let scene = build(w, &look, &mut self.fonts);
        w.win_mut().strip_scroll = scene.strip_scroll;
        w.win_mut().sidebar_fields = scene.sidebar_fields;
        scene
    }
}

/// `App::scroll_browser_or_sidebar`: whether the wheel at `at` was the
/// sidebar's.
pub(super) fn wheel(w: &mut Workspace, scene: &Scene, at: (f32, f32), by: f32) -> bool {
    sidebar_pointer::wheel(w, &scene.places, at, by)
}

/// `App::os_file_dropped`, off a folder's row: whether files let go at
/// `at` are the sidebar's rather than the window's.
pub(super) fn dropped_on_sidebar(scene: &Scene, at: (f32, f32)) -> bool {
    sidebar_pointer::over_lists(&scene.places, at)
}

/// `App::sidebar_edge_dragged`: the sidebar's edge, held, taken to `x`.
pub(super) fn edge_dragged(w: &mut Workspace, scene: &Scene, x: f32) {
    sidebar_pointer::edge_dragged(w, &scene.places, &"sidebar".into(), (x, 0.0));
}

/// `target` as it was called when it was recorded.
pub(super) fn named(target: &Target) -> String {
    match target {
        Target::Edge { node, across: true } if node.as_str() == "sidebar" => "SidebarEdge".into(),
        target => format!("{target:?}"),
    }
}

/// Each window's id, to name in a recording.
pub(super) fn windows(w: &Workspace) -> Vec<WindowId> {
    w.layout.windows().to_vec()
}

/// The pane with the focus.
pub(super) fn focused(w: &Workspace) -> PaneId {
    w.layout.stored_focus().expect("a pane has the focus")
}
