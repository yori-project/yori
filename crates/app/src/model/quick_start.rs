//! The first-launch quick start guide: a five-step interactive tour anchored
//! beside the sidebar that introduces connecting a machine, the folder viewer,
//! pins, groups, and picking and quick-starting a preferred agent.

/// The five steps of the quick start guide, in order.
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
    /// Picking a preferred agent and quick-starting it.
    QuickAgent,
}

impl Step {
    /// All steps in order.
    pub const ALL: [Step; 5] = [Step::Connect, Step::Folders, Step::Pins, Step::Groups, Step::QuickAgent];

    /// 0-based index in [`Step::ALL`].
    pub fn index(self) -> usize {
        match self {
            Step::Connect => 0,
            Step::Folders => 1,
            Step::Pins => 2,
            Step::Groups => 3,
            Step::QuickAgent => 4,
        }
    }

    /// Stable identifier for automation `state`.
    pub fn id(self) -> &'static str {
        match self {
            Step::Connect => "connect",
            Step::Folders => "folders",
            Step::Pins => "pins",
            Step::Groups => "groups",
            Step::QuickAgent => "quick-agent",
        }
    }

    /// The step's heading.
    pub fn title(self) -> &'static str {
        match self {
            Step::Connect => "Connect a machine",
            Step::Folders => "Browse folders",
            Step::Pins => "Pin your projects",
            Step::Groups => "Group related pins",
            Step::QuickAgent => "Pick your preferred agent",
        }
    }

    /// Short description shown in the floating guide card.
    pub fn body(self) -> &'static str {
        match self {
            Step::Connect => {
                "Yori keeps terminals running across your laptops, desktops, and servers. Click + in the sidebar footer to pair a nearby machine, connect over SSH, or add one from anywhere."
            }
            Step::Folders => {
                "Click the folder icon on any machine to browse its files right in the sidebar. Click a file to view or edit it, or hover a folder to open a terminal there."
            }
            Step::Pins => {
                "Hover any folder in the tree and click its pushpin to pin it. Click a pin to show or hide its files, or hover it for quick actions: terminal, agent, and editor."
            }
            Step::Groups => {
                "Drag one pin onto another to make a named group. Double-click a group's name to rename it, click to collapse it, or drag a pin back out to ungroup."
            }
            Step::QuickAgent => {
                "Choose your preferred coding agent below. Yori saves it as your favourite agent for pin quick actions and starts it right away."
            }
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
    /// Open Add a machine from Step 1.
    OpenConnect,
    /// Show This machine's folders from Step 2 or Step 3.
    ShowFolders,
    /// Select a catalog agent by id on Step 5.
    SelectAgent(String),
    /// Save the chosen agent as preferred and start it from Step 5.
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
