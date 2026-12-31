//! The pointer's shape:
//! what it is over or doing says it.

use super::scene::Target;
use super::{App, Drag, connect, share, snippets};
use crate::model::layout::Axis;
use crate::model::workspace::SectionMenuHit;
use winit::window::CursorIcon;

impl App {
    /// The pointer as what it's over or doing says: a closed hand while
    /// dragging something, an open hand over anything that drags, the resize
    /// arrows over an edge, the I-beam over a field, the pointing hand over
    /// what's clicked.
    pub(super) fn cursor_now(&self) -> CursorIcon {
        if let Some(Drag::Layout(held)) = &self.ui().drag
            && let Some(side) = held.resize_side()
        {
            return super::layout_editor::resize_cursor(side);
        }
        if self.drags_something() {
            return CursorIcon::Grabbing;
        }
        if let Some(Target::ResizeWindow(direction)) = self.ui().hover {
            return direction.into();
        }
        if self.ui().link.is_some() {
            return CursorIcon::Pointer;
        }
        if self.ui().hover.is_none() && !self.overlay_open() && self.over_editable_viewer() {
            return CursorIcon::Text;
        }
        hover_cursor(self.ui().hover.as_ref())
    }

    fn over_editable_viewer(&self) -> bool {
        let (x, y) = self.ui().pointer;
        let pane = self.ui().scene.hits.iter().rev().find_map(|h| match h.target {
            Target::Pane(p) if h.rect.contains(x, y) => Some(p),
            _ => None,
        });
        pane.and_then(|id| self.workspace.viewers.get(&id)).is_some_and(|viewer| viewer.is_editable())
    }

    /// Whether something is moved about, held.
    fn drags_something(&self) -> bool {
        self.drags_quick_action()
            || matches!(
                &self.ui().drag,
                Some(
                    Drag::Tab { moved: true, .. }
                        | Drag::PaneBar { moved: true, .. }
                        | Drag::Pin(.., true)
                        | Drag::PinGroup(.., true)
                        | Drag::Entry { moved: true, .. }
                        | Drag::Machine(_, _, true)
                        | Drag::Group(_)
                        | Drag::Layout(_),
                )
            )
    }

    /// Set the pointer as [`App::cursor_now`] says, when it changed.
    pub(super) fn update_cursor(&mut self) {
        let cursor = self.cursor_now();
        if self.ui().cursor == Some(cursor) {
            return;
        }
        self.ui_mut().cursor = Some(cursor);
        if let Some(s) = &self.ui().surface {
            s.window.set_cursor(cursor);
        }
    }
}

/// The pointer over `hover`: an open
/// hand over anything that drags, the resize arrows over an edge, the
/// I-beam over a field, the pointing hand over what's clicked.
fn hover_cursor(hover: Option<&Target>) -> CursorIcon {
    match hover {
        Some(Target::QuickActionsSettings(hit)) => hit.cursor(),
        Some(Target::SettingsAction(super::form::Action::Layout(hit))) => hit.cursor(),
        _ => cursor_over(hover),
    }
}

fn cursor_over(hover: Option<&Target>) -> CursorIcon {
    match hover {
        Some(t) if t.draggable() || matches!(t, Target::PaneBar(_)) => CursorIcon::Grab,
        other => match other {
            Some(Target::Divider(_, Axis::Right)) | Some(Target::Edge { across: true, .. }) => CursorIcon::ColResize,
            Some(Target::Divider(_, Axis::Down)) | Some(Target::Edge { across: false, .. }) => CursorIcon::RowResize,
            Some(
                Target::JumpOutside
                | Target::JumpCard
                | Target::SshOutside
                | Target::SshCard
                | Target::Share(share::Hit::Outside | share::Hit::Card)
                | Target::NewTabOutside
                | Target::NewTabCard
                | Target::DriverCard
                | Target::PaneMenuOutside
                | Target::PaneMenuCard
                | Target::SidebarMenu(super::sidebar_menu::Hit::Outside | super::sidebar_menu::Hit::Card)
                | Target::DropdownOutside
                | Target::DropdownCard
                | Target::SettingsMenu(SectionMenuHit::Outside | SectionMenuHit::Card)
                | Target::SettingsPage
                | Target::AgentsPage
                | Target::FooterNote,
            ) => CursorIcon::Default,
            Some(Target::Connect(connect::Hit::Outside | connect::Hit::Card))
            | Some(Target::QuickStart(crate::model::quick_start::Hit::Card))
            | Some(Target::LayoutCard(super::layout_card::Hit::Card))
            | Some(Target::GroupMenu(
                super::quick_actions_group::GroupHit::Card
                | super::quick_actions_group::GroupHit::Outside
                | super::quick_actions_group::GroupHit::FlyoutCard,
            ))
            | Some(Target::AgentPicker(
                crate::model::agent_picker::Hit::Outside | crate::model::agent_picker::Hit::Card,
            ))
            | Some(Target::Setup(
                crate::model::setup::Hit::Outside
                | crate::model::setup::Hit::Card
                | crate::model::setup::Hit::Problem(_),
            )) => CursorIcon::Default,
            Some(
                Target::FontField
                | Target::SidebarInlineField
                | Target::CardField(..)
                | Target::Connect(connect::Hit::Field(_))
                | Target::Snippets(snippets::Hit::Field(_)),
            ) => CursorIcon::Text,
            Some(_) => CursorIcon::Pointer,
            None => CursorIcon::Default,
        },
    }
}
