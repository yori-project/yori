//! Clickable and draggable targets in a rendered frame.

use crate::model::files::{FolderNavHit, InTree};
use crate::model::layout::{PaneId, TabId};

use super::NodeId;

/// Something that can be clicked or dragged.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// The Jump anywhere button.
    Jump,
    /// A microphone control (top-bar pill, pane-bar button, or Settings test).
    Mic(crate::model::mic::MicHit),
    /// The settings button.
    Settings,
    /// A session's row under its machine.
    Session {
        /// Its machine.
        machine: crate::model::machines::MachineId,
        /// The session.
        session: yori_client::SessionId,
    },
    /// Something in the chat panel shown.
    Chat(crate::model::chat::panel::Hit),
    /// An `http(s)://` address in a chat message.
    ChatLink(String),
    /// A pane bar's chat button: opens or closes its session's chat panel.
    ChatButton(PaneId),
    /// Helper shells button in a pane bar, or a hit in its side panel.
    Shells(crate::model::shells::Hit),
    /// A session's unread chat count in the sidebar: opens its chat panel.
    ChatUnread {
        /// Its machine.
        machine: crate::model::machines::MachineId,
        /// The session.
        session: yori_client::SessionId,
    },
    /// A machine's row: collapses or expands it, dragged to reorder.
    Machine(crate::model::machines::MachineId),
    /// A machine's star.
    Star(crate::model::machines::MachineId),
    /// "Remove…" on a machine that no longer trusts this one.
    RemoveMachine(crate::model::machines::MachineId),
    /// "Update" on a machine running another version than this app.
    MachineUpdate(crate::model::machines::MachineId),
    /// "Update all" in the settings tab's App section.
    UpdateAll,
    /// The privacy policy, on the settings tab's usage reports row.
    PrivacyPolicy,
    /// "Edit" on the settings tab's language file row.
    EditLanguageFile,
    /// The sidebar footer's update pill.
    UpdatePill,
    /// "1 not updated" beside it: why, in Settings → App.
    NotUpdated,
    /// What the footer says, cut to fit: its tooltip has the rest.
    FooterNote,
    /// A row under "Shared with you".
    Shared {
        /// Its machine.
        machine: crate::model::machines::MachineId,
        /// The session.
        session: yori_client::SessionId,
    },
    /// "Leave…" on a row under "Shared with you".
    LeaveShared {
        /// Its machine.
        machine: crate::model::machines::MachineId,
        /// The session.
        session: yori_client::SessionId,
    },
    /// An agent's row: goes to its pane.
    Agent {
        /// Its machine.
        machine: crate::model::machines::MachineId,
        /// The session.
        session: yori_client::SessionId,
        /// The terminal.
        terminal: yori_client::TerminalId,
    },
    /// "+ Add machine".
    AddMachine,
    /// A machine in the rail: opens the sidebar at its row.
    RailMachine(crate::model::machines::MachineId),
    /// A machine row's +: a shell in its home.
    MachineTerminal(crate::model::machines::MachineId),
    /// A terminal row focuses its pane.
    SessionTerminal {
        /// Its machine.
        machine: crate::model::machines::MachineId,
        /// The session.
        session: yori_client::SessionId,
        /// The terminal.
        terminal: yori_client::TerminalId,
    },
    /// The sidebar's collapse button, and the rail's logo that opens it.
    ToggleSidebar,
    /// "Shared with you" in the rail.
    RailShared,
    /// Agents in the rail: opens the Agents view.
    RailAgents,
    /// The agents section's heading ("Your Agents"): opens the Agents view.
    AgentsHeading,
    /// The Agents view's page, anywhere not on a row or a control.
    AgentsPage,
    /// "By urgency" or "By machine" in the Agents view.
    AgentsOrder(crate::model::agents_view::Order),
    /// "Mine only" in the Agents view.
    AgentsMine,
    /// A row of the Agents view: goes to its pane.
    AgentsRow {
        /// Its machine.
        machine: crate::model::machines::MachineId,
        /// The session.
        session: yori_client::SessionId,
        /// The terminal.
        terminal: yori_client::TerminalId,
    },
    /// A row's button: Answer, Ask to drive, Take, Review or Open.
    AgentsButton {
        /// Its machine.
        machine: crate::model::machines::MachineId,
        /// The session.
        session: yori_client::SessionId,
        /// The terminal.
        terminal: yori_client::TerminalId,
    },
    /// A tab, and its place in the strip.
    Tab(TabId, usize),
    /// A hovered tab's x: closes the tab, each of its panes as ⌘W does.
    CloseTab(TabId),
    /// A group's label: its first tab. Dragging it moves the group.
    GroupLabel(TabId),
    /// The `+` after the tabs: opens the new-tab menu.
    NewTab,
    /// An item of the new-tab menu, by its place and reload fingerprint.
    NewTabItem(usize, u64),
    /// Outside the new-tab menu: a click closes it.
    NewTabOutside,
    /// The new-tab menu's card itself.
    NewTabCard,
    /// A quick action button on a sidebar row or pane bar, bound to the
    /// rendered target/plan it was drawn for.
    QuickAction(
        crate::model::quick_actions::Placed,
        crate::model::workspace::quick_actions::PressedAt,
        crate::model::workspace::quick_actions::QuickTarget,
    ),
    /// A quick action group trigger on a sidebar row or pane bar.
    QuickGroup(String, crate::model::workspace::quick_actions::PressedAt, crate::model::layout::Rect),
    /// A sidebar row's `···` or narrow pane bar's `⚡` overflow button.
    MoreActions(crate::model::workspace::quick_actions::MoreAnchor, crate::model::layout::Rect),
    /// Something in the open `···` quick-actions popover.
    MoreMenu(crate::ui::quick_actions::MoreHit),
    /// Something in an open quick action group dropdown or flyout submenu.
    GroupMenu(crate::ui::quick_actions_group::GroupHit),
    /// A pane action captured when drawn, or a positional port row.
    PaneMenuItem(crate::model::workspace::PaneMenuSelection),
    /// Outside the pane menu: a click closes it.
    PaneMenuOutside,
    /// The pane menu's card itself.
    PaneMenuCard,
    /// A settings row's drop-down button: opens its list, or closes it.
    DropdownButton(crate::model::workspace::DropdownRow),
    /// A row of the open drop-down list, by its place among all of them.
    DropdownItem(usize),
    /// Outside the open drop-down list: a click closes it.
    DropdownOutside,
    /// The open drop-down list's card itself.
    DropdownCard,
    /// A tab's echo mark: a click stops the voice.
    StopEcho(TabId),
    /// A pane's card.
    Pane(PaneId),
    /// A pane's bar where nothing on it is a button: drags to lift the pane.
    PaneBar(PaneId),
    /// A pane's split button.
    Split(PaneId),
    /// A pane's split-browser button (beside split).
    SplitBrowser(PaneId),
    /// A control or viewport inside an embedded Browser pane.
    Browser(crate::model::browser::Hit),
    /// A pane's close button.
    Close(PaneId),
    /// A pane's zoom button.
    Zoom(PaneId),
    /// Something in a pane's find field.
    Find(PaneId, crate::ui::terminal::find::FindHit),
    /// A pane's "Move pane to a new tab" button in a solo session's split.
    ToTab(PaneId),
    /// A person's avatar, or a "+N": opens their person card or overflow list.
    Person(crate::model::person_card::Place),
    /// Something on the card about the window's layout.
    LayoutCard(crate::ui::layout_card::Hit),
    /// Something on the open person card or "+N"'s list.
    PersonCard(crate::model::person_card::Hit),
    /// The link in a pane bar's driver words ("ask", "take", "cancel", "hand back").
    DriveLink(PaneId),
    /// The driver's card, but for its buttons.
    DriverCard,
    /// The driver's card's "Hand over".
    HandOver(PaneId),
    /// A pane bar's invite button: its session's Share dialog.
    Invite(PaneId),
    /// Something in the Share dialog.
    Share(crate::ui::share::Hit),
    /// The driver's card's "Not now".
    NotNow(PaneId),
    /// A divider between panes: its split's path and axis.
    Divider(Vec<bool>, crate::model::layout::Axis),
    /// The side dragged to size a node.
    Edge {
        /// The node.
        node: NodeId,
        /// It is dragged across.
        across: bool,
    },
    /// A click puts focus in this empty group.
    EmptyPanes,
    /// The button that folds a column, or a folded node.
    TurnFold(NodeId),
    /// A name in a stack's switcher: the stack, and the node it shows then.
    TurnStack(NodeId, NodeId),
    /// The selector on an empty block, anchored at its button.
    BlockMenu(NodeId, crate::model::layout::Rect),
    /// Where a press moves the window.
    MoveWindow,
    /// One of the layout's three window controls.
    WindowButton(crate::model::commands::Command),
    /// Resize the native window from this side or corner.
    ResizeWindow(winit::window::ResizeDirection),
    /// The question's confirming button.
    PromptYes,
    /// The question's cancel button.
    PromptNo,
    /// Outside Jump anywhere's card: a click closes it.
    JumpOutside,
    /// Jump anywhere's card itself.
    JumpCard,
    /// A Jump anywhere result, by its place and rendered item.
    JumpItem(usize, Box<crate::model::jump::Listed>),
    /// Outside the SSH address card: a click closes it.
    SshOutside,
    /// The SSH address card itself, and its field.
    SshCard,
    /// One of the card's suggestions, from `~/.ssh/config`.
    SshSuggest(String),
    /// The card's button: save, and open what it was opened for.
    SshSave,
    /// The settings tab's page.
    SettingsPage,
    /// A choice in the settings form: the setting's key and what it becomes.
    Setting(&'static str, crate::ui::form::Choice),
    /// The settings form's terminal font field.
    FontField,
    /// A section or one of its controls.
    SettingsAction(crate::ui::form::Action),
    /// The narrow settings tab's section button, or its menu.
    SettingsMenu(crate::model::workspace::SectionMenuHit),
    /// Something in the Snippets section.
    Snippets(crate::ui::snippets::Hit),
    /// Something in the Quick actions section.
    QuickActionsSettings(crate::ui::quick_actions_settings::Hit),
    /// A Machines card's field: its name or its SSH address.
    CardField(crate::model::machines::MachineId, crate::model::workspace::CardField),
    /// One of `~/.ssh/config`'s hosts under a card's SSH address field.
    CardSuggest(String),
    /// A card's Copy: its fingerprint onto the clipboard.
    CardCopy(crate::model::machines::MachineId),
    /// A card's Clear: its SSH address taken away.
    CardClear(crate::model::machines::MachineId),
    /// A card's "Update to a version…": its version field.
    CardUpdate(crate::model::machines::MachineId),
    /// A card's "Update to match this machine".
    CardMatch(crate::model::machines::MachineId),
    /// A card's "Remove…", "Leave…" or "Remove anyway…".
    CardAsk(crate::model::machines::MachineId, crate::model::workspace::Question),
    /// The card's question answered yes.
    CardConfirm,
    /// The card's question cancelled.
    CardCancel,
    /// A card's "Reach from anywhere" switch.
    CardRelay(crate::model::machines::MachineId),
    /// A card's "Reset to default" button beside its relay address field.
    CardRelayReset(crate::model::machines::MachineId),
    /// A card's "Choose…" button beside this machine's default folder.
    CardFolderPick(crate::model::machines::MachineId),
    /// A card's "Reset to default" button beside its default folder field.
    CardFolderReset(crate::model::machines::MachineId),
    /// Relay warning: "Keep it on", close, or outside.
    KeepRelayOn,
    /// Something on Add a machine's card.
    Connect(crate::ui::connect::Hit),
    /// A machine's folders button: shows or hides its folder tree.
    Folders(crate::model::machines::MachineId),
    /// A control inside the Browse-mode folder navigation bar or `"Go to ~"`.
    FolderNav(FolderNavHit),
    /// A pin row's pushpin: unpins it.
    PinUnpin {
        /// Its machine.
        machine: crate::model::machines::MachineId,
        /// The pin.
        pin: yori_client::PinId,
    },
    /// A pin's row: click toggles files; drag joins a pin or group.
    Pin {
        /// Its machine.
        machine: crate::model::machines::MachineId,
        /// The pin.
        pin: yori_client::PinId,
    },
    /// A pin's first quick action: a new terminal tab there.
    PinTerminal(crate::model::machines::MachineId, yori_client::PinId),
    /// A pin's second quick action: its machine's most-used agent there.
    PinAgent(crate::model::machines::MachineId, yori_client::PinId),
    /// A pin's third quick action: its folder in the editor.
    PinEditor(crate::model::machines::MachineId, yori_client::PinId),
    /// A group's editor action: each of its pins in the editor.
    GroupEditor(crate::model::machines::MachineId, yori_client::GroupId),
    /// A group's row: click collapses/expands, double-click renames.
    Group {
        /// Its machine.
        machine: crate::model::machines::MachineId,
        /// The group.
        group: yori_client::GroupId,
    },
    /// A group's quick action: a terminal tab in each of its pins.
    GroupTerminal(crate::model::machines::MachineId, yori_client::GroupId),
    /// The field a group is renamed in.
    GroupName {
        /// Its machine.
        machine: crate::model::machines::MachineId,
        /// The group.
        group: yori_client::GroupId,
    },
    /// Show or hide hidden entries in a machine's tree (legacy command target).
    HiddenFiles(crate::model::machines::MachineId),
    /// An entry of a tree: a folder expands, a file opens in a viewer.
    Entry {
        /// Where it is.
        at: InTree,
        /// It is a folder.
        folder: bool,
    },
    /// A folder's Pin (or Unpin, once pinned).
    EntryPin(InTree),
    /// A folder's New terminal tab here.
    EntryTerminal(InTree),
    /// An entry's Copy path.
    EntryCopy(InTree),
    /// "N more" in a folder: shows every row.
    EntryMore(InTree),
    /// Something in a changes view.
    Changes(PaneId, crate::model::changes::Hit),
    /// Something in a session history tab.
    History(PaneId, crate::ui::history::Hit),
    /// Something in a machine's worktrees tab.
    Worktrees(PaneId, crate::model::worktrees::Hit),
    /// The worktrees icon on a machine's row in the sidebar: opens its tab.
    MachineWorktrees(crate::model::machines::MachineId),
    /// A pane bar's branch: opens the branch switcher.
    Branch(PaneId),
    /// A pane bar's diff: opens the changes view.
    Diff(PaneId),
    /// A port chip or "+N" on a pane's bar, or a forward on a machine's card.
    Forwards(crate::model::forwards::Hit),
    /// A row of the branch switcher, by its place.
    SwitcherItem(usize),
    /// The branch switcher's card.
    SwitcherCard,
    /// Outside the branch switcher: a click closes it.
    SwitcherOutside,
    /// Something of the git menu or one of its pickers.
    GitMenu(crate::model::git_menu::Hit),
    /// Something on the floating quick start guide card.
    QuickStart(crate::model::quick_start::Hit),
    /// Something on the modal preferred agent picker card.
    AgentPicker(crate::model::agent_picker::Hit),
    /// Something of the setup screen, or the mark that opens it.
    Setup(crate::model::setup::Hit),
    /// Clear a local unsent input notice without changing IME state.
    DismissInputWarning,
    /// A private panel control, scoped to the current window.
    Panel(u64, crate::panel::Hit),
    /// A control in the memory-only handover editor.
    Handover(crate::model::handover::Hit),
    /// A row, card, or outside click of the sidebar context menu.
    SidebarMenu(crate::ui::sidebar_menu::Hit),
    /// An inline file/folder create or rename field in the sidebar.
    SidebarInlineField,
    /// A rich viewer pane-bar control or Markdown preview link.
    ViewerControl(crate::ui::viewer_controls::ControlHit),
    /// A control on the Settings → Machines local sandbox VM card (M10j).
    Sandbox(crate::model::sandbox::SandboxHit),
}
