//! App people: someone using the real app at a machine,
//! `w.person("alice").on(&laptop).app()`, driven through its automation
//! socket (`crate::app`). Their steps are extension traits on the core's
//! `Person` (`at_app.rs` and the files beside it), each reaching their app
//! through the client the core holds for them.

mod at_app;
mod conversation;
mod drawn_words;
mod find;
mod forwards;
mod git_menu;
mod languages;
mod layout_look;
mod layouts;
mod links;
mod pointing;
mod quick_actions;
mod quick_actions_settings;
mod saved_windows;
mod snippet_targets;
mod snippets;
mod update_pill;
mod usage;

pub(crate) use at_app::native_fork;

pub use at_app::{
    AddOverSshSteps, AgentSteps, AppChatSteps, AppControlSteps, AppExpectations, AppFileSteps, AppPersonBuilder,
    AppSteps, AppTerminalSteps, AppTypingSteps, BellSteps, EndQuestionSteps, HistorySteps, MachineState, MachineSteps,
    MachineWatch, NotificationSteps, PaneBarGitSteps, PaneMenuSteps, PersonCardSteps, PredictionSteps,
    PrivatePaneSteps, ShareSteps, SidebarFileSteps, SizedAppPersonBuilder, TabSteps, WorktreeSteps,
};
pub use conversation::ConversationSteps;
pub use drawn_words::{DrawnWordSteps, View};
pub use find::FindSteps;
pub use forwards::{ForwardSteps, WebServerInPane};
pub use git_menu::GitMenuSteps;
pub use languages::LanguageSteps;
pub use layout_look::LayoutLookSteps;
pub use layouts::{DrivingPane, LayoutSteps};
pub use links::LinkSteps;
pub use pointing::PointingSteps;
pub use quick_actions::QuickActionSteps;
pub use quick_actions_settings::{Held, Part, QuickActionSettingsSteps};
pub use saved_windows::{SavedWindowSteps, Windows};
pub use snippet_targets::SnippetTargetSteps;
pub use snippets::SnippetSteps;
pub use update_pill::UpdatePillSteps;
pub use usage::{UsageSetting, UsageSteps};
