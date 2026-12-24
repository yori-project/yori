//! The quick actions in the window's model: those read from `actions.toml`,
//! the person's icons for them, how each surface resolves them, their `···`
//! overflow popover, and the customised `+` new-tab menu.

mod button;
mod dimmed;
mod more;
mod new_tab;
mod run;
mod spot;

pub use button::{ActionLook, QuickButton};
pub use dimmed::Dimmed;
pub use more::{
    INLINE_CAP, INLINE_CAP_NARROW, MoreAnchor, MoreMenu, MoreRow, NARROW_SIDEBAR, inline_cap, split_inline,
};
pub use new_tab::{NewTabRow, NewTabRowKind, NewTabSelection};
pub use run::QuickOutcome;
pub use spot::{ActionRow, PressedAt};

use super::{Section, Workspace};
use crate::model::quick_actions::icon_file::ActionIcon;
use crate::model::quick_actions::{QuickActions, Surface};

/// What is known of the quick actions.
#[derive(Debug, Default)]
pub struct QuickActionsRead {
    /// The actions, and what each surface shows, as last read.
    pub file: QuickActions,
    /// The person's icons for them.
    pub icons: Vec<ActionIcon>,
    /// Which surface tab Settings → Quick actions is showing.
    pub surface: Surface,
}

impl Workspace {
    /// Open Settings on the Quick actions section, showing `surface`.
    pub fn open_quick_actions_settings(&mut self, surface: Surface) {
        self.quick_actions.surface = surface;
        self.settings_section = Section::QuickActions;
        self.settings_scroll = 0.0;
        self.open_settings();
    }

    /// Re-check every window's open `+` menu and `···` popover after config
    /// or snippet changes.
    pub fn settle_quick_action_menus(&mut self) {
        let here = self.layout.current();
        for window in self.layout.windows().to_vec() {
            if self.enter(window) {
                self.settle_new_tab_menu();
                self.settle_more_menu();
            }
        }
        self.enter(here);
    }
}
