//! The cards and menus that take every click while they are open, and
//! which of them takes it when more than one is.

use crate::model::person_card;
use crate::model::workspace::Workspace;
use crate::ui::scene::Target;
use crate::ui::{App, connect, share};

/// A card or menu open over the window, which takes every click while it
/// is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpenCard {
    Share,
    SshCard,
    AgentPicker,
    Setup,
    Jump,
    Connect,
    NewTabMenu,
    MoreMenu,
    GroupMenu,
    PaneMenu,
    SidebarMenu,
    Switcher,
    PersonCard,
}

/// Which of the cards are open in the window: what decides which one takes
/// a click.
#[derive(Debug, Default, Clone, Copy)]
struct Open {
    share: bool,
    ssh_card: bool,
    agent_picker: bool,
    setup: bool,
    jump: bool,
    connect: bool,
    new_tab_menu: bool,
    quick_more: bool,
    quick_group: bool,
    pane_menu: bool,
    sidebar_menu: bool,
    switcher: bool,
    person_card: bool,
}

impl Open {
    fn of(w: &Workspace) -> Open {
        let win = w.win();
        Open {
            share: win.share.is_some(),
            ssh_card: win.ssh_card.is_some(),
            agent_picker: win.agent_picker.is_some(),
            setup: win.setup.is_some(),
            jump: win.jump.is_some(),
            connect: w.connect_here(),
            new_tab_menu: win.new_tab_menu.is_some(),
            quick_more: win.quick_more.is_some(),
            quick_group: win.quick_group.as_ref().is_some_and(|g| g.pinned),
            pane_menu: win.pane_menu.is_some(),
            sidebar_menu: win.sidebar_menu.is_some(),
            switcher: win.switcher.is_some(),
            person_card: win.person_card.is_some(),
        }
    }

    /// The card that takes a click before the settings tab's drop-down
    /// list and the git menu are asked: the Share dialog and the SSH
    /// address card, unless Jump anywhere is open over them, then Jump
    /// anywhere, Add a machine's card, the new-tab menu and a person card
    /// (which closes as any of the others opens).
    fn card_over_menus(self) -> Option<OpenCard> {
        let order = [
            (self.share && !self.jump, OpenCard::Share),
            (self.ssh_card && !self.jump, OpenCard::SshCard),
            (self.agent_picker && !self.jump, OpenCard::AgentPicker),
            (self.setup && !self.jump, OpenCard::Setup),
            (self.jump, OpenCard::Jump),
            (self.connect, OpenCard::Connect),
            (self.new_tab_menu, OpenCard::NewTabMenu),
            (self.quick_more, OpenCard::MoreMenu),
            (self.quick_group, OpenCard::GroupMenu),
            (self.person_card, OpenCard::PersonCard),
        ];
        order.into_iter().find_map(|(open, card)| open.then_some(card))
    }

    /// The card that takes a click the menus left: the pane menu, the sidebar
    /// context menu, then the branch switcher.
    fn card_under_menus(self) -> Option<OpenCard> {
        if self.pane_menu {
            return Some(OpenCard::PaneMenu);
        }
        if self.sidebar_menu {
            return Some(OpenCard::SidebarMenu);
        }
        if self.switcher {
            return Some(OpenCard::Switcher);
        }
        None
    }
}

impl App {
    /// A click on `target` while a card or a menu is open: the one open
    /// takes it, whatever it is on. Whether one took it.
    pub(super) fn open_card_takes(&mut self, target: &Target, button: yori_vt::MouseButton) -> bool {
        if matches!(target, Target::Handover(crate::model::handover::Hit::Review))
            && self.workspace.win().jump.is_none()
        {
            if button == yori_vt::MouseButton::Left
                && let Some(review) = self.workspace.win().handover.as_ref().map(|d| d.review_id())
            {
                self.focus_review_window(review);
            }
            return true;
        }
        if !self.layout_captures() && self.panel_click(target, button) {
            return true;
        }
        if let Some(card) = Open::of(&self.workspace).card_over_menus() {
            self.open_card_click(card, target, button);
            return true;
        }
        // So does the settings tab's drop-down list, and the
        // git menu or its picker.
        if self.menu_click(target, button) {
            return true;
        }
        let Some(card) = Open::of(&self.workspace).card_under_menus() else { return false };
        self.open_card_click(card, target, button);
        true
    }

    fn open_card_click(&mut self, card: OpenCard, target: &Target, button: yori_vt::MouseButton) {
        match card {
            OpenCard::Share => self.share_takes(target, button),
            OpenCard::SshCard => self.ssh_card_takes(target, button),
            OpenCard::AgentPicker => self.agent_picker_takes(target, button),
            OpenCard::Setup => self.setup_takes(target, button),
            OpenCard::Jump => self.jump_takes(target, button),
            OpenCard::Connect => self.connect_takes(target, button),
            other => self.open_menu_click(other, target, button),
        }
    }

    fn open_menu_click(&mut self, card: OpenCard, target: &Target, button: yori_vt::MouseButton) {
        match card {
            OpenCard::NewTabMenu => self.new_tab_menu_takes(target, button),
            OpenCard::MoreMenu => self.more_menu_takes(target, button),
            OpenCard::GroupMenu => self.group_menu_takes(target, button),
            OpenCard::PaneMenu => self.pane_menu_takes(target, button),
            OpenCard::SidebarMenu => self.sidebar_menu_takes(target, button),
            OpenCard::Switcher => self.switcher_takes(target, button),
            OpenCard::PersonCard => self.person_card_takes(target, button),
            _ => unreachable!("dialog cards handled in open_card_click"),
        }
    }

    /// The Share dialog takes every click while it's open.
    fn share_takes(&mut self, target: &Target, button: yori_vt::MouseButton) {
        self.redraw();
        if let Target::Share(hit) = target
            && (button == yori_vt::MouseButton::Left || *hit == share::Hit::Outside)
        {
            self.share_click(hit.clone());
        }
    }

    /// The SSH address card takes every click while it's open.
    fn ssh_card_takes(&mut self, target: &Target, button: yori_vt::MouseButton) {
        self.redraw();
        match target {
            Target::SshSuggest(host) => {
                if let Err(why) = self.workspace.ssh_card_suggest(host) {
                    self.workspace.say(why);
                }
            }
            // A refusal is said in the card.
            Target::SshSave if button == yori_vt::MouseButton::Left => {
                let _ = self.workspace.ssh_card_save();
            }
            Target::SshOutside => self.workspace.win_mut().ssh_card = None,
            _ => {}
        }
    }

    /// Jump anywhere takes every click while it's open.
    fn jump_takes(&mut self, target: &Target, button: yori_vt::MouseButton) {
        self.redraw();
        match target {
            Target::JumpItem(i, expected) if button == yori_vt::MouseButton::Left => {
                if self.workspace.win_mut().jump.as_mut().is_some_and(|jump| select_jump_item(jump, *i, expected)) {
                    self.jump_pick();
                }
            }
            Target::JumpOutside => self.workspace.win_mut().jump = None,
            _ => {}
        }
    }

    /// Add a machine's card takes every click while it's open.
    fn connect_takes(&mut self, target: &Target, button: yori_vt::MouseButton) {
        match target {
            Target::Connect(hit) if button == yori_vt::MouseButton::Left => self.connect_click(hit.clone()),
            Target::Connect(connect::Hit::Outside) => self.workspace.close_connect(),
            _ => {}
        }
        self.redraw();
    }

    /// The new-tab menu takes every click while it's open.
    fn new_tab_menu_takes(&mut self, target: &Target, button: yori_vt::MouseButton) {
        use crate::ui::quick_actions_group::GroupHit;
        self.redraw();
        match target {
            Target::NewTabItem(i, fp) if button == yori_vt::MouseButton::Left => {
                let row_rect = self.hit_rect(target);
                let _ = self.workspace.new_tab_menu_pick_checked(Some((*i, *fp)), row_rect);
                self.flush_copy_out();
            }
            Target::GroupMenu(GroupHit::FlyoutItem(i, fp)) if button == yori_vt::MouseButton::Left => {
                let res = self.workspace.new_tab_flyout_pick_checked(Some((*i, *fp)));
                self.finish_quick_outcome(res);
            }
            Target::NewTabCard | Target::GroupMenu(GroupHit::FlyoutItem(..) | GroupHit::FlyoutCard) => {}
            _ => self.workspace.win_mut().new_tab_menu = None,
        }
    }

    /// A sidebar row's `···` overflow popover takes every click while open.
    fn more_menu_takes(&mut self, target: &Target, button: yori_vt::MouseButton) {
        use crate::ui::quick_actions::MoreHit;
        use crate::ui::quick_actions_group::GroupHit;
        self.redraw();
        match target {
            Target::MoreMenu(MoreHit::Item(i, fp)) if button == yori_vt::MouseButton::Left => {
                let row_rect = self.hit_rect(target);
                let res = self.workspace.more_menu_pick_checked(Some((*i, *fp)), row_rect);
                self.finish_quick_outcome(res);
            }
            Target::GroupMenu(GroupHit::FlyoutItem(i, fp)) if button == yori_vt::MouseButton::Left => {
                let res = self.workspace.more_flyout_pick_checked(Some((*i, *fp)));
                self.finish_quick_outcome(res);
            }
            Target::MoreMenu(MoreHit::Item(..) | MoreHit::Card)
            | Target::GroupMenu(GroupHit::FlyoutItem(..) | GroupHit::FlyoutCard) => {}
            _ => self.workspace.close_more_menu(),
        }
    }

    /// A pinned quick action group dropdown takes every click while open.
    fn group_menu_takes(&mut self, target: &Target, button: yori_vt::MouseButton) {
        use crate::ui::quick_actions_group::GroupHit;
        self.redraw();
        match target {
            Target::GroupMenu(GroupHit::Item(i, fp)) if button == yori_vt::MouseButton::Left => {
                let res = self.workspace.group_menu_pick_checked(Some((*i, *fp)));
                self.finish_quick_outcome(res);
            }
            Target::GroupMenu(GroupHit::Item(..) | GroupHit::Card) => {}
            _ => self.workspace.close_group_menu(),
        }
    }

    fn hit_rect(&self, target: &Target) -> Option<crate::model::layout::Rect> {
        self.ui().scene.hits.iter().find(|h| &h.target == target).map(|h| h.rect)
    }

    /// The pane menu takes every click while it's open.
    fn pane_menu_takes(&mut self, target: &Target, button: yori_vt::MouseButton) {
        self.redraw();
        match target {
            Target::PaneMenuItem(selection) if button == yori_vt::MouseButton::Left => {
                if let Some(index) = selection.index(&self.workspace.pane_menu_items()) {
                    self.pane_menu_pick(Some(index));
                }
            }
            Target::PaneMenuItem(_) | Target::PaneMenuCard => {}
            _ => self.workspace.win_mut().pane_menu = None,
        }
    }

    /// The sidebar context menu takes every click while it's open.
    fn sidebar_menu_takes(&mut self, target: &Target, button: yori_vt::MouseButton) {
        use crate::ui::sidebar_menu::Hit;
        self.redraw();
        match target {
            Target::SidebarMenu(Hit::Item(i)) if button == yori_vt::MouseButton::Left => {
                self.sidebar_menu_pick(Some(*i));
            }
            Target::SidebarMenu(Hit::Item(_) | Hit::Card) => {}
            _ => self.workspace.win_mut().sidebar_menu = None,
        }
    }

    /// A person card, or "+N"'s list, takes every click while it's open:
    /// its own controls act, and a click anywhere else only closes it.
    fn person_card_takes(&mut self, target: &Target, button: yori_vt::MouseButton) {
        self.redraw();
        match target {
            Target::PersonCard(person_card::Hit::Outside) => self.workspace.close_person_card(),
            Target::PersonCard(hit) if button == yori_vt::MouseButton::Left => self.person_card_click(hit.clone()),
            Target::PersonCard(_) => {}
            _ => self.workspace.close_person_card(),
        }
    }

    /// The branch switcher takes every click while it's open.
    fn switcher_takes(&mut self, target: &Target, button: yori_vt::MouseButton) {
        self.redraw();
        match target {
            Target::SwitcherItem(i) if button == yori_vt::MouseButton::Left => {
                if let Err(why) = self.workspace.switcher_pick(Some(*i)) {
                    self.workspace.say(why);
                }
            }
            Target::SwitcherOutside => self.workspace.win_mut().switcher = None,
            _ => {}
        }
    }
}

/// Select Jump result `i` only when its live target still matches the hit drawn for it.
pub(super) fn select_jump_item(
    jump: &mut crate::model::jump::Jump,
    i: usize,
    expected: &crate::model::jump::Target,
) -> bool {
    if jump.result(i).is_some_and(|listed| &listed.target == expected) {
        jump.selected = Some(i);
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each card alone, then each pair: the one that takes the click.
    #[test]
    fn one_open_card_takes_a_click_before_another() {
        let all = Open {
            share: true,
            ssh_card: true,
            agent_picker: true,
            setup: true,
            jump: true,
            connect: true,
            new_tab_menu: true,
            quick_more: false,
            quick_group: false,
            pane_menu: true,
            sidebar_menu: false,
            switcher: true,
            person_card: true,
        };
        let none = Open::default();
        assert_eq!(none.card_over_menus(), None);
        assert_eq!(none.card_under_menus(), None);
        // Jump anywhere opens over the Share dialog, SSH card and agent picker.
        assert_eq!(all.card_over_menus(), Some(OpenCard::Jump));
        assert_eq!(Open { jump: false, ..all }.card_over_menus(), Some(OpenCard::Share));
        assert_eq!(Open { share: false, jump: false, ..all }.card_over_menus(), Some(OpenCard::SshCard));
        assert_eq!(
            Open { share: false, ssh_card: false, jump: false, ..all }.card_over_menus(),
            Some(OpenCard::AgentPicker)
        );
        let below_jump = Open { share: false, ssh_card: false, agent_picker: false, setup: false, jump: false, ..all };
        assert_eq!(below_jump.card_over_menus(), Some(OpenCard::Connect));
        assert_eq!(Open { connect: false, ..below_jump }.card_over_menus(), Some(OpenCard::NewTabMenu));
        assert_eq!(
            Open { connect: false, new_tab_menu: false, ..below_jump }.card_over_menus(),
            Some(OpenCard::PersonCard)
        );
        let menus_only = Open { connect: false, new_tab_menu: false, person_card: false, ..below_jump };
        assert_eq!(menus_only.card_over_menus(), None);
        assert_eq!(menus_only.card_under_menus(), Some(OpenCard::PaneMenu));
        assert_eq!(Open { pane_menu: false, ..menus_only }.card_under_menus(), Some(OpenCard::Switcher));
        // The cards over the menus never answer for those under them.
        assert_eq!(Open { switcher: false, pane_menu: false, ..all }.card_under_menus(), None);
        assert_eq!(Open { new_tab_menu: true, ..none }.card_under_menus(), None);
    }
}
