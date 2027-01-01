//! The quick actions in the window's model: those read from `actions.toml`,
//! the person's icons for them, how each surface resolves them, their `···`
//! overflow popover, the customised `+` new-tab menu, and what Settings →
//! Quick actions shows and does.

mod button;
mod dimmed;
mod editing;
mod flyout;
mod group;
mod jump;
mod look;
mod more;
mod new_tab;
mod run;
mod snippet_plan;
mod spot;
mod target;
#[cfg(test)]
mod targeting_tests;
#[cfg(test)]
mod tests;

pub use button::{ActionLook, QuickButton, panel_title};
pub use dimmed::Dimmed;
pub use editing::{LibraryRow, MenuItem, MenuOf, QuickItem, QuickOp, QuickPanel, RowCommand, RowMenu};
pub use flyout::GroupFlyout;
pub use group::GroupMenu;
pub use more::{
    INLINE_CAP, INLINE_CAP_NARROW, MoreAnchor, MoreMenu, MoreRow, NARROW_SIDEBAR, inline_cap, split_inline,
};
pub use new_tab::{NewTabRow, NewTabRowKind, NewTabSection, NewTabSelection};
pub use run::QuickOutcome;
pub use spot::{ActionRow, PressedAt};
pub use target::QuickTarget;

use super::{Section, Workspace};
use crate::model::quick_actions::icon_file::ActionIcon;
use crate::model::quick_actions::{Change, History, QuickActionDraft, QuickActions, RowAt, Surface};
use crate::model::snippets::Input;
use editing::snippet_id::PendingSnippet;
use editing::writing::Doing;
use std::collections::{BTreeSet, VecDeque};
use std::time::{Duration, Instant};

/// How long what was said stays.
const SAID_FOR: Duration = Duration::from_secs(8);

/// Which part of Settings → Quick actions the keys are in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeysIn {
    /// The surface's list.
    #[default]
    List,
    /// The form's name.
    Name,
    /// The search of what can be added.
    Search,
}

/// What was last said about the quick actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// What was done.
    Done(String),
    /// Why something wasn't.
    Refused(String),
}

/// What is known of the quick actions.
#[derive(Debug)]
pub struct QuickActionsRead {
    /// The actions, and what each surface shows, as last read.
    pub file: QuickActions,
    /// The person's icons for them.
    pub icons: Vec<ActionIcon>,
    /// The surface Settings → Quick actions shows.
    pub surface: Surface,
    /// The form open in Settings → Quick actions.
    pub draft: Option<QuickActionDraft>,
    /// The entry selected in the surface's list.
    pub selected: Option<RowAt>,
    /// The groups closed in the list, by their handles.
    pub shut: BTreeSet<String>,
    /// The group what can be added goes into, if not the surface.
    pub adding_to: Option<String>,
    /// What is searched for in what can be added.
    pub search: Input,
    /// Where the keys are.
    pub keys: KeysIn,
    /// Whether the panel was asked for: where it covers the list, it does.
    pub panel_open: bool,
    /// Whether the panel covers the list, as last drawn: the window is narrow.
    pub panel_covers: bool,
    /// How far the panel is scrolled.
    pub panel_scroll: f32,
    /// The open menu of an entry.
    pub menu: Option<RowMenu>,
    /// What was last said over the list, for a while.
    pub said: Option<Note>,
    /// When it goes.
    pub said_until: Option<Instant>,
    /// How the last write to `actions.toml` went.
    wrote: Option<Result<(), String>>,
    /// What can be undone and done again.
    history: History,
    /// Whether an edit is being written, or a snippet's id that it waits for.
    writing: bool,
    /// The change to hand to the config folder's thread.
    change: Option<Change>,
    /// What that change does.
    doing: Option<Doing>,
    /// An edit waiting for a hand-written snippet to get an id.
    pending_snippet: Option<PendingSnippet>,
    /// Edits made while another is being written, in order.
    pending_ops: VecDeque<QuickOp>,
    /// Whether the UI is currently reading the clipboard for a paste (blocks
    /// send-to-pane snippets from overtaking an in-flight paste, M5u rule).
    pub(super) paste_reading: bool,
    /// The draft that has a native icon file chooser open.
    pub icon_chooser_draft: Option<u64>,
    /// The draft an icon is being copied for.
    pub pending_icon_draft: Option<u64>,
    /// How many drafts there were.
    drafts: u64,
}

impl Default for QuickActionsRead {
    fn default() -> QuickActionsRead {
        QuickActionsRead {
            file: QuickActions::default(),
            icons: Vec::new(),
            surface: Surface::default(),
            draft: None,
            selected: None,
            shut: BTreeSet::new(),
            adding_to: None,
            search: Input::new(""),
            keys: KeysIn::default(),
            panel_open: false,
            panel_covers: false,
            panel_scroll: 0.0,
            menu: None,
            said: None,
            said_until: None,
            wrote: None,
            history: History::default(),
            writing: false,
            change: None,
            doing: None,
            pending_snippet: None,
            pending_ops: VecDeque::new(),
            paste_reading: false,
            icon_chooser_draft: None,
            pending_icon_draft: None,
            drafts: 0,
        }
    }
}

impl QuickActionsRead {
    /// Whether an edit is being written.
    pub fn is_writing(&self) -> bool {
        self.writing
    }

    /// How the last write went, once it has.
    pub fn wrote(&self) -> Option<&Result<(), String>> {
        self.wrote.as_ref()
    }

    /// How the last write went: "saved", or why it failed.
    pub fn status(&self) -> Option<String> {
        Some(match self.wrote.as_ref()? {
            Ok(()) => "saved".into(),
            Err(why) => format!("couldn't save: {why}"),
        })
    }

    /// Whether there is something to undo.
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    /// Whether there is something undone to do again.
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// The field with the keys, while there is one.
    pub fn field(&self) -> Option<&Input> {
        match self.keys {
            KeysIn::List => None,
            KeysIn::Name => self.draft.as_ref().map(|d| &d.label),
            KeysIn::Search => self.draft.is_none().then_some(&self.search),
        }
    }

    /// Take a pending write to hand to the config thread.
    pub fn take_change(&mut self) -> Option<Change> {
        self.change.take()
    }

    fn say(&mut self, note: Note) {
        self.said = Some(note);
        self.said_until = Some(Instant::now() + SAID_FOR);
    }

    /// Take away what was last said.
    pub fn unsay(&mut self) {
        self.said = None;
        self.said_until = None;
    }

    fn write(&mut self, change: Change, doing: Doing) {
        self.writing = true;
        self.change = Some(change);
        self.doing = Some(doing);
        self.wrote = None;
    }

    /// `op` waits its turn. A form's edit takes the place of the one before
    /// it when that is still waiting.
    fn queue(&mut self, op: QuickOp) {
        if let QuickOp::Save { draft, .. } = &op
            && let Some(last) = self.pending_ops.back_mut()
            && matches!(last, QuickOp::Save { draft: waiting, .. } if waiting == draft)
        {
            *last = op;
            return;
        }
        self.pending_ops.push_back(op);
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
