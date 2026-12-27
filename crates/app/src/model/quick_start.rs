//! The first-launch quick start guide: a six-step interactive tour anchored
//! beside the sidebar that introduces connecting a machine, the folder viewer,
//! pins, groups, customisable quick actions, and picking and quick-starting a
//! preferred agent.

use crate::language::messages::quick_start;
use crate::language::{Message, Tag};

/// The six steps of the quick start guide, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Connecting another machine (`+ Add machine`).
    Connect,
    /// Browsing a machine's files in the sidebar folder viewer.
    Folders,
    /// Pinning folders and using a pin's files and quick actions.
    Pins,
    /// Dragging one pin onto another to create a named group.
    Groups,
    /// Customising quick actions across machine rows, sidebar rows, bars, and menus.
    QuickActions,
    /// Picking a preferred agent and quick-starting it.
    QuickAgent,
}

impl Step {
    /// All steps in order.
    pub const ALL: [Step; 6] =
        [Step::Connect, Step::Folders, Step::Pins, Step::Groups, Step::QuickActions, Step::QuickAgent];

    /// 0-based index in [`Step::ALL`].
    pub fn index(self) -> usize {
        match self {
            Step::Connect => 0,
            Step::Folders => 1,
            Step::Pins => 2,
            Step::Groups => 3,
            Step::QuickActions => 4,
            Step::QuickAgent => 5,
        }
    }

    /// Stable identifier for automation `state`.
    pub fn id(self) -> &'static str {
        match self {
            Step::Connect => "connect",
            Step::Folders => "folders",
            Step::Pins => "pins",
            Step::Groups => "groups",
            Step::QuickActions => "quick-actions",
            Step::QuickAgent => "quick-agent",
        }
    }

    /// The step's heading.
    pub fn title(self) -> Message {
        match self {
            Step::Connect => quick_start::connect(),
            Step::Folders => quick_start::folders(),
            Step::Pins => quick_start::pins(),
            Step::Groups => quick_start::groups(),
            Step::QuickActions => quick_start::quick_actions(),
            Step::QuickAgent => quick_start::agent(),
        }
    }

    /// Short description shown in the floating guide card.
    pub fn body(self) -> Message {
        match self {
            Step::Connect => quick_start::connect_help(),
            Step::Folders => quick_start::folders_help(),
            Step::Pins => quick_start::pins_help(),
            Step::Groups => quick_start::groups_help(),
            Step::QuickActions => quick_start::quick_actions_help(),
            Step::QuickAgent => quick_start::agent_help(),
        }
    }

    /// The next step, if any.
    pub fn next(self) -> Option<Step> {
        Step::ALL.get(self.index() + 1).copied()
    }

    /// The previous step, if any.
    pub fn prev(self) -> Option<Step> {
        self.index().checked_sub(1).map(|i| Step::ALL[i])
    }
}

/// Something clickable on the floating quick start card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// The card body itself (absorbs clicks without closing).
    Card,
    /// Close `✕` button.
    Close,
    /// Skip the guide.
    Skip,
    /// Previous step.
    Back,
    /// Next step.
    Next,
    /// Use the language of this tag, from Step 1.
    Language(Tag),
    /// Open Add a machine from Step 1.
    OpenConnect,
    /// Show This machine's folders from Step 2 or Step 3.
    ShowFolders,
    /// Open Settings → Quick actions from Step 5.
    OpenQuickActions,
    /// Select a catalog agent by id on Step 6.
    SelectAgent(String),
    /// Save the chosen agent as preferred and start it from Step 6.
    StartAgent,
    /// Finish the guide without starting an agent.
    Done,
}

/// The window's quick start guide state while open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickStart {
    /// Current step.
    pub step: Step,
    /// Catalog agent id selected on the Quick Agent step (`None` falls back to
    /// the current favourite agent or the first installed agent).
    pub selected_agent: Option<String>,
}

impl Default for QuickStart {
    fn default() -> QuickStart {
        QuickStart::new()
    }
}

impl QuickStart {
    /// A new guide starting at Step 1.
    pub fn new() -> QuickStart {
        QuickStart { step: Step::Connect, selected_agent: None }
    }

    /// Move to the next step if there is one.
    pub fn next(&mut self) {
        if let Some(step) = self.step.next() {
            self.step = step;
        }
    }

    /// Move to the previous step if there is one.
    pub fn prev(&mut self) {
        if let Some(step) = self.step.prev() {
            self.step = step;
        }
    }
}
