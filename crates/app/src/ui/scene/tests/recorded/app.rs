//! The app's own steps from the model to a frame, and from the pointer to
//! the model, as `App` takes them: without its window, which a unit test
//! can't open. `just app-smoke blocks` drives the same through a real one.

use crate::model::layout::{PaneId, WindowId};
use crate::model::theme::Theme;
use crate::model::workspace::Workspace;
use crate::ui::scene::{Look, Scene, Target, build, geometry};
use crate::ui::terminal::{Metrics, Terminals};
use crate::ui::text::Fonts;
use crate::ui::{chrome, files, sidebar};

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
        w.layouts.yoris = crate::model::layouts::yoris_tree(&chrome::look_numbers(&theme)).into();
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
        let dressed = w.win().layout.shown.as_ref().and_then(|l| l.look.as_ref()).map(|variants| {
            let mut theme = self.theme.clone();
            let backgrounds = variants.in_scheme(theme.scheme()).resolve(&mut theme);
            crate::ui::dressed::Dressed { theme, person: self.theme.clone(), backgrounds, pictures: Default::default() }
        });
        let look = Look {
            languages: &languages,
            theme: dressed.as_ref().map_or(&self.theme, |d| &d.theme),
            dressed: dressed.as_ref(),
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
