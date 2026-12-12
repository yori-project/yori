//! The app's user stories: S-050…S-059, each across
//! several machines through the run's network, with app people;
//! and M6's collaboration stories, S-060 onwards, with two app actors.
//!
//! Alice owns a laptop (where she runs the app), a desktop (a second
//! device of hers) and two servers, studio and build; Kai is someone else,
//! with his own kai-box. Each story waited for the tasks of part 2 it
//! needed (`w.needs`, listed in `MAY_PEND`), and ran
//! from the day the last of them landed; the task that first needed it
//! saw it fail first. Every one of those tasks is built, so every
//! story runs, against the `state` the tasks draw (scenarios.md, "App
//! people").

mod access;
mod across_machines;
mod bell;
mod closing_watched;
mod control;
mod files;
mod history;
mod kept_terminals;
mod machine_settings;
mod offline;
mod pane_bar;
mod pane_menu;
mod person_card;
mod pin_files;
mod pins;
mod private;
mod sharing;
mod workspaces;

pub(super) use access::{ROLES_CHANGED_PEOPLE_REMOVED, WHO_HAS_ACCESS_TOLD_WHEN_IT_CHANGES};
pub(super) use across_machines::{
    A_FAR_FLAKY_MACHINE, AGENTS_ACROSS_MACHINES_IN_THE_SIDEBAR, EVERY_MACHINE_IN_ONE_SIDEBAR, SHARED_WITH_YOU,
    TABS_FROM_EVERY_MACHINE_IN_ONE_STRIP,
};
pub(super) use bell::THE_BELL_SOUNDS_ONCE_UNTIL_SEEN_AND_MARKS_ITS_TAB;
pub(super) use closing_watched::{
    A_WATCHER_THE_APP_HADNT_HEARD_OF_IS_NAMED_BY_THE_REFUSAL,
    AN_EDITORS_OWN_TERMINAL_AND_YOUR_OTHER_DEVICE_ARE_ASKED_ABOUT,
    CLOSING_A_WATCHED_PANE_ASKS_AND_ENDS_IT_FOR_EVERYONE,
};
pub(super) use control::{
    AN_OWNER_TAKES, ASK_HAND_OVER_HAND_BACK, NOT_NOW_CANCEL_UNANSWERED,
    THE_OWNERS_APP_STARTED_AGAIN_TYPES_INTO_WHAT_IT_DROVE, WHO_MOVED_CONTROL_AS_THE_DAEMON_TELLS_IT, kai_edits_api,
};
pub(super) use files::FILES_ON_ANOTHER_MACHINE;
pub(super) use history::THE_SESSION_HISTORY;
pub(super) use kept_terminals::THE_TERMINALS_THE_APP_STARTS_ARE_KEPT_UNLESS_ITS_SETTING_SAYS_NOT;
pub(super) use machine_settings::{
    A_MACHINE_FORGOTTEN_WHILE_THE_APP_SHOWS_IT, A_SERVER_ADDED_OVER_SSH_IN_THE_CARD, MACHINES_IN_THE_SETTINGS_TAB,
};
pub(super) use offline::{
    A_CONNECTED_MACHINE_WHOSE_DAEMON_DIES_SAYS_OFFLINE, A_MACHINE_REACHED_BEFORE_EVERYTHING_RESTARTED_SAYS_WHEN,
    A_MACHINE_WHOSE_DAEMON_RESTARTS_IS_NEVER_SAID_TO_BE_OFFLINE,
};
pub(super) use pane_bar::{
    BRANCH_AND_CHANGES_ON_ANOTHER_MACHINE, THE_PANE_BAR_ON_ANOTHER_MACHINE, cd, has_a_repository,
};
pub(super) use pane_menu::THE_SELECTION_IS_ECHOED_AND_A_RIGHT_CLICK_OPENS_THE_PANE_MENU;
pub(super) use person_card::A_PERSON_CARD_FROM_AN_AVATAR;
pub(super) use pin_files::A_PINS_CLICK_SHOWS_ITS_FILES;
pub(super) use pins::PINS_A_GROUP_AND_QUICK_ACTIONS_ON_TWO_MACHINES;
pub(super) use private::AN_OWNER_TAKES_A_PANE_OF_A_SHARED_SESSION_PRIVATE_IN_THE_APP;
pub(super) use sharing::{SHARING_A_SERVERS_SESSION_FROM_THE_LAPTOP, WHO_IS_HERE_AND_WHERE_THEY_LOOK};
pub(super) use workspaces::{THE_SAME_WORKSPACE_ON_A_SECOND_DEVICE, TWO_HOMES_FOR_A_LAYOUT};
