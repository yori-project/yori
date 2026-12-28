//! Links in panes. With ⌘ held on macOS, Ctrl elsewhere, the link under the
//! pointer is marked and the pointer is a hand; a click opens it on this
//! machine ([`super::link_opener`]), in any pane, driving or watching, and is
//! never the program's, even one that reads the mouse. A link to the
//! loopback of another machine this home owns opens through a forward of
//! its port instead. A right click on a link puts "Copy link" first in the
//! pane menu.

use super::scene::Target;
use super::{App, Drag, platform};
use crate::model::keymap::{Mods, Platform};
use crate::model::layout::PaneId;
use crate::model::link::{self, Link, LinksDone};
use crate::model::machines::MachineId;

impl App {
    /// Mark the link under the pointer as it and the modifiers are now:
    /// drawn again when that changed, and the pointer's shape with it.
    pub(super) fn mark_link(&mut self) {
        let link = self.link_under_pointer();
        if link != self.ui().link {
            self.ui_mut().link = link;
            self.redraw();
        }
        self.update_cursor();
    }

    /// Mark the link under the pointer as the screen is about to be
    /// shown: output may have moved it since the pointer did.
    pub(super) fn mark_link_as_shown(&mut self) {
        if self.ui().link.is_some() || self.link_modifier_held() {
            self.ui_mut().link = self.link_under_pointer();
            self.update_cursor();
        }
    }

    /// `button` went down in `pane`: if it is the left one, on the marked
    /// link, the link is held until it comes up and the press is
    /// nothing else's, not even a program reading the mouse.
    pub(super) fn link_pressed(&mut self, pane: PaneId, button: yori_vt::MouseButton) -> bool {
        if button != yori_vt::MouseButton::Left {
            return false;
        }
        let Some(link) = self.ui().link.clone().filter(|l| l.pane == pane) else { return false };
        self.ui_mut().drag = Some(Drag::Link(pane, link.target));
        true
    }

    /// `button` let go while a link to `target` in `pane` is held: the left
    /// one opens it if the pointer is still on a link to the same place,
    /// whatever is held now (through a forward, if the workspace takes
    /// it); another leaves it held.
    pub(super) fn link_released(&mut self, pane: PaneId, target: String, button: yori_vt::MouseButton) {
        if button != yori_vt::MouseButton::Left {
            self.ui_mut().drag = Some(Drag::Link(pane, target));
            return;
        }
        if let Some(link) = self.link_at_pointer_in(pane).filter(|l| l.target == target) {
            if let Some(hit) = link.file_path {
                self.workspace.open_terminal_file_path(pane, &hit);
            } else {
                match self.workspace.open_link(pane, &target) {
                    crate::model::workspace::LinkAction::Forwarded | crate::model::workspace::LinkAction::Refused => {
                        self.redraw()
                    }
                    crate::model::workspace::LinkAction::OpenedInBrowser => {
                        self.links.record_opened(&target);
                        self.redraw();
                    }
                    crate::model::workspace::LinkAction::System => self.links.open(&target),
                }
            }
        }
        self.mark_link();
    }

    /// Where the link at the pointer in `pane` leads, with or without the
    /// modifier: for the pane menu's "Copy link".
    pub(super) fn link_target_at_pointer(&self, pane: PaneId) -> Option<String> {
        let (x, y) = self.ui().pointer;
        let (_, (col, row), _) = self.cell_at(x, y).filter(|(p, ..)| *p == pane)?;
        self.workspace.panes.get(&pane)?.screen.hyperlink_at(col, row)
    }

    /// A clickable file path under the pointer in `pane` (OSC 8 `file://` or
    /// plain-text path), for the terminal pane right-click menu.
    pub(super) fn file_path_at_pointer(&self, pane: PaneId) -> Option<link::FilePathHit> {
        self.link_at_pointer_in(pane).and_then(|l| l.file_path)
    }

    /// Put the pane menu's link, `target`, on the clipboard ("Copy link");
    /// `state` says it was copied only once it is there.
    pub(super) fn copy_link(&mut self, target: Option<String>) {
        let Some(target) = target else { return };
        let written = self.clipboard.as_ref().map_err(|why| why.clone()).and_then(|c| c.write(&target));
        match written {
            Ok(()) => self.links.copied = Some(target),
            Err(why) => self.workspace.say(why),
        }
    }

    /// What was done with links, for `state`.
    pub(super) fn links_done(&self) -> LinksDone {
        LinksDone {
            opened: self.links.opened,
            last: self.links.last.clone(),
            copied: self.links.copied.clone(),
            opens_with: self.links.opens_with(),
        }
    }

    /// The link under the pointer, while only the link's modifier is held,
    /// the pointer is on a pane's terminal (nothing drawn over it) and
    /// nothing but a link is held.
    pub(super) fn link_under_pointer(&self) -> Option<Link> {
        if !self.link_modifier_held() || self.overlay_open() || !matches!(self.ui().drag, None | Some(Drag::Link(..))) {
            return None;
        }
        let (x, y) = self.ui().pointer;
        let Some(Target::Pane(pane)) = self.ui().scene.hit(x, y).map(|h| h.target.clone()) else { return None };
        self.link_at_pointer_in(pane)
    }

    /// Whether the modifiers held are the link's alone: ⌘ on macOS,
    /// Ctrl elsewhere (not the Ctrl+Shift that stands for ⌘ in keys).
    pub(super) fn link_modifier_held(&self) -> bool {
        let alone = match self.platform {
            Platform::Mac => Mods { logo: true, ..Mods::default() },
            Platform::Other => Mods { ctrl: true, ..Mods::default() },
        };
        self.modifiers.held == alone
    }

    /// The link or file path at the pointer, if it is on one in `pane`.
    fn link_at_pointer_in(&self, pane: PaneId) -> Option<Link> {
        let (x, y) = self.ui().pointer;
        let (_, cell, _) = self.cell_at(x, y).filter(|(p, ..)| *p == pane)?;
        let shown = self.workspace.panes.get(&pane)?;
        link::link_at(pane, cell, &shown.screen, &self.host_names(&shown.machine))
            .or_else(|| link::file_path_at(pane, cell, &shown.frame.rows))
    }

    /// The host names a program running on `machine` may give it: its name,
    /// and for this machine, the one the OS has.
    fn host_names(&self, machine: &MachineId) -> Vec<String> {
        let Some(m) = self.workspace.machines.get(machine) else { return Vec::new() };
        let mut names = vec![m.name.clone()];
        if self.workspace.machines.local().id == *machine {
            names.push(platform::machine_name());
        }
        names
    }
}
