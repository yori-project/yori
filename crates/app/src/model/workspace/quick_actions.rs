//! The quick actions in the window's model: those read from `actions.toml`,
//! the person's icons for them, how each surface resolves them, their `···`
//! overflow popover, and the customised `+` new-tab menu.

mod button;
mod dimmed;
mod flyout;
mod group;
mod jump;
mod more;
mod new_tab;
mod ops;
mod preview;
mod run;
mod settings;
mod spot;
#[cfg(test)]
mod targeting_tests;
#[cfg(test)]
mod tests;

pub use button::{ActionLook, QuickButton, panel_title};
pub use dimmed::Dimmed;
pub use flyout::GroupFlyout;
pub use group::GroupMenu;
pub use more::{
    INLINE_CAP, INLINE_CAP_NARROW, MoreAnchor, MoreMenu, MoreRow, NARROW_SIDEBAR, inline_cap, split_inline,
};
pub use new_tab::{NewTabRow, NewTabRowKind, NewTabSection, NewTabSelection};
pub use run::QuickOutcome;
pub use spot::{ActionRow, PressedAt};

use super::snippets::QuickOp;
use super::{Section, Workspace};
use crate::model::quick_actions::icon_file::ActionIcon;
use crate::model::quick_actions::{Change, Placed, QuickActionDraft, QuickActions, Surface};
use settings::PendingSnippetSave;
use std::collections::VecDeque;

/// What is known of the quick actions.
#[derive(Debug, Default)]
pub struct QuickActionsRead {
    /// The actions, and what each surface shows, as last read.
    pub file: QuickActions,
    /// The person's icons for them.
    pub icons: Vec<ActionIcon>,
    /// Which surface tab Settings → Quick actions is showing.
    pub surface: Surface,
    /// The draft being created or edited in Settings → Quick actions.
    pub draft: Option<QuickActionDraft>,
    /// The placed row selected by keyboard in Settings → Quick actions.
    pub row: Option<Placed>,
    /// Result of the last write to `actions.toml`.
    pub said: Option<Result<(), String>>,
    /// True while a write to `actions.toml` (or prerequisite snippet id write) is in flight.
    pub(super) writing: bool,
    /// Queued change waiting to be handed to the config thread.
    change: Option<Change>,
    /// Pending quick-action save waiting on a hand-written snippet getting an id.
    pub(super) pending_snippet: Option<PendingSnippetSave>,
    /// FIFO queue of surface list edits clicked while a write is in flight.
    pub(super) pending_ops: VecDeque<QuickOp>,
    /// Whether the UI is currently reading the clipboard for a paste (blocks
    /// send-to-pane snippets from overtaking an in-flight paste, M5u rule).
    pub(super) paste_reading: bool,
    /// Draft number that currently has a native icon file chooser open (M6).
    pub icon_chooser_draft: Option<u64>,
    /// Draft number waiting on an in-flight `config.add_icon` copy (M6).
    pub pending_icon_draft: Option<u64>,
    /// Group handles that existed before a drag-to-group write, so once the
    /// write succeeds the newly created group opens for naming/icon editing.
    pub(super) open_new_group_after: Option<Vec<String>>,
    /// Monotonic draft counter.
    pub(super) drafts: u64,
}

impl QuickActionsRead {
    /// Whether a write is currently in flight.
    pub fn is_writing(&self) -> bool {
        self.writing
    }

    /// Status line for Settings header ("saved", or why the last write failed).
    pub fn status(&self) -> Option<String> {
        Some(match self.said.as_ref()? {
            Ok(()) => "saved".into(),
            Err(why) => format!("couldn't save: {why}"),
        })
    }

    /// Take a pending write to hand to the config thread.
    pub fn take_change(&mut self) -> Option<Change> {
        self.change.take()
    }

    pub(super) fn write(&mut self, change: Change) {
        self.writing = true;
        self.change = Some(change);
        self.said = None;
    }
}

impl Workspace {
    /// Keep the paste-reading guard synced with the window layer.
    pub fn set_paste_reading(&mut self, reading: bool) {
        self.quick_actions.paste_reading = reading;
    }

    /// Open Settings on the Quick actions section, showing `surface`.
    pub fn open_quick_actions_settings(&mut self, surface: Surface) {
        self.quick_actions.surface = surface;
        self.settings_section = Section::QuickActions;
        self.settings_scroll = 0.0;
        self.open_settings();
    }

    /// Re-check every window's open `+` menu, `···` popover, and group
    /// dropdown after config or snippet changes.
    pub fn settle_quick_action_menus(&mut self) {
        let here = self.layout.current();
        for window in self.layout.windows().to_vec() {
            if self.enter(window) {
                self.settle_new_tab_menu();
                self.settle_more_menu();
                self.settle_group_menu();
            }
        }
        self.enter(here);
    }
}
