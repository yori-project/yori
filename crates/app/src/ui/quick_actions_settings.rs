//! Settings → Quick actions: where they show, a picture of that place as it
//! is, its list, and beside it what can be added or the form of one entry.
//! Entries are dragged between all of these.

mod controls;
mod drag;
mod field;
mod input;
mod keys;
mod list;
mod overlay;
mod panel;
mod preview;
mod surfaces;
#[cfg(test)]
mod tests;

use super::canvas::Canvas;
use super::scene::{Scene, Target};
use crate::model::layout::Rect;
use crate::model::quick_actions::{Glyph, InPane, Placed, RowAt, Surface, Tint};
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::MenuOf;
pub(super) use drag::QuickDrag;
use list::layout::ListLayout;
pub(super) use overlay::draw as draw_over_panes;
use preview::Card;
use winit::window::CursorIcon;

/// The panel beside the list.
const PANEL: f32 = 312.0;
/// Between the list and the panel.
const BESIDE: f32 = 24.0;
/// The least width with room for both; under it the panel covers the list.
const LEAST_BESIDE: f32 = 640.0;
/// Around the panel, above and below, within the view.
const AROUND_PANEL: f32 = 12.0;

/// What can be pressed in Settings → Quick actions, or pointed at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// Nothing: it takes the press.
    Nothing,
    /// Another surface.
    Surface(Surface),
    /// The surface's default list.
    Reset,
    /// The last edit undone.
    Undo,
    /// The last edit undone, done again.
    Redo,
    /// A new, empty group.
    NewGroup,
    /// What can be added: to a group, or the surface.
    AddTo(Option<String>),
    /// The form of a new action.
    New,
    /// An entry of the list: a press selects it, a drag moves it.
    Row(RowAt),
    /// A group closed or opened.
    Fold(String),
    /// The menu of an entry, or of one of the person's own actions.
    Menu(MenuOf),
    /// A row of that menu.
    MenuItem(usize),
    /// That menu's card.
    MenuCard,
    /// Outside that menu: it closes.
    MenuOutside,
    /// Something to add: a press adds it, a drag places it.
    Library(Placed),
    /// The panel closed.
    Close,
    /// The panel's body, which scrolls.
    PanelBody,
    /// The search of what can be added.
    SearchField,
    /// The form's name.
    NameField,
    /// Where the action opens.
    InPane(InPane),
    /// The action on a surface, or off it.
    ShowOn(Surface),
    /// The action kept to a machine, or not.
    Machine(String),
    /// One of the app's glyphs.
    Glyph(Glyph),
    /// One of the person's icons, by its file.
    CustomIcon(String),
    /// A glyph's colour.
    Tint(Tint),
    /// A file chooser for an icon.
    AddIconFile,
    /// The new action made.
    Create,
    /// The selected entry out of its group.
    MoveOut,
    /// The selected group's items in its place.
    Ungroup,
    /// The selected entry off its list.
    Remove,
    /// A button in the picture.
    PreviewButton(RowAt),
    /// A button in the picture that opens a card.
    PreviewOpens(Card),
    /// That card.
    PreviewCard(Card),
    /// A row of that card.
    PreviewItem(Card, RowAt),
}

impl Hit {
    /// Whether it is a mark alone, whose name is a tooltip.
    pub(super) fn has_tooltip(&self) -> bool {
        matches!(
            self,
            Hit::Fold(_)
                | Hit::Menu(_)
                | Hit::Glyph(_)
                | Hit::CustomIcon(_)
                | Hit::Tint(_)
                | Hit::AddIconFile
                | Hit::Library(_)
                | Hit::Nothing
                | Hit::PreviewButton(_)
        )
    }

    /// Whether a drag starts there.
    pub(super) fn draggable(&self) -> bool {
        matches!(self, Hit::Row(_) | Hit::Library(_))
    }

    /// The pointer over it: an I-beam where text is typed, an arrow where
    /// pressing does nothing.
    pub(super) fn cursor(&self) -> CursorIcon {
        match self {
            Hit::SearchField | Hit::NameField => CursorIcon::Text,
            Hit::Nothing | Hit::MenuCard | Hit::MenuOutside | Hit::PanelBody | Hit::PreviewCard(_) => {
                CursorIcon::Default
            }
            _ => CursorIcon::Pointer,
        }
    }
}

/// What the section drew, as the pointer finds it.
#[derive(Debug, Clone, Default)]
pub(super) struct Drawn {
    /// The section's part of the window.
    pub view: Rect,
    /// The surface's list; none while the panel covers it.
    pub list: Option<ListLayout>,
    /// The panel, where it is beside the list.
    pub panel: Option<Rect>,
    /// Whether the panel covers the list when it is open.
    pub covers: bool,
    /// The panel's body, how far it is scrolled, and the furthest it can be.
    pub panel_scroll: (f32, f32),
    /// Each button in the picture that opens a card, and the card it opens.
    pub cards: Vec<(Card, Rect)>,
}

/// What the section is drawn from.
#[derive(Clone, Copy)]
pub(super) struct Page<'a> {
    pub w: &'a Workspace,
    /// What is being dragged.
    pub drag: Option<&'a QuickDrag>,
    /// The part of the window it scrolls in.
    pub view: Rect,
}

/// How tall the section is in `column`.
pub(super) fn height(c: &mut Canvas, page: Page, column: Rect) -> f32 {
    let mut measured = Scene::default();
    let mut scratch = Canvas { s: &mut measured, look: c.look, fonts: c.fonts };
    draw(&mut scratch, page, column) - column.y + 16.0
}

/// Draw the section in `column`, from its top: where it ends.
pub(super) fn draw(c: &mut Canvas, page: Page, column: Rect) -> f32 {
    let covers = column.w < LEAST_BESIDE;
    c.s.quick_actions = Some(Drawn { view: page.view, covers, ..Drawn::default() });
    let y = surfaces::switcher(c, page.w, column) + 10.0;
    let y = preview::draw(c, page, Rect { y, ..column }) + 24.0;
    if covers {
        let at = Rect { y, ..column };
        return if page.w.quick_actions.panel_open {
            panel::draw_over_list(c, page, at)
        } else {
            list::draw(c, page, at)
        };
    }
    let list = Rect { y, w: column.w - PANEL - BESIDE, ..column };
    let beside = Rect::new(list.right() + BESIDE, y, PANEL, 0.0);
    let (list, panel) = (list::draw(c, page, list), panel::draw_beside(c, page, beside));
    list.max(panel)
}

/// Whether the pointer is over a part of the section `target` names.
pub(super) fn hit_of(target: &Target) -> Option<&Hit> {
    match target {
        Target::QuickActionsSettings(hit) => Some(hit),
        _ => None,
    }
}
