//! The app's scenarios: every one with app people, one file per area. Each
//! is listed in [`all`]: one that isn't would be dead code, which `just
//! check` refuses.

use yori_scenario::Scenario;

mod agent_tools;
mod agents;
mod app;
mod chat_from_the_join;
mod chat_kept;
mod chat_writers;
mod conversation;
mod diff_syntax;
mod discard;
mod find;
mod forwards;
mod git_actions;
mod languages;
mod layout_editor;
mod layout_look;
mod layout_pieces;
mod layout_views;
mod layouts;
mod links;
mod mic;
mod native_fork;
mod private_panel;
mod quick_actions;
mod quick_actions_dragging;
mod quick_actions_groups;
mod quick_actions_pane_bar;
mod quick_actions_settings;
mod rich_viewer;
mod saved_windows;
mod sidebar_drags;
mod sidebar_files;
mod snippet_targets;
mod snippets;
mod stage_all;
mod terminal_files;
mod tools;
mod update_pill;
mod usage;
mod webs_changes;
mod worktree_sizes_app;
mod worktrees_app;

pub(crate) fn all() -> Vec<&'static Scenario> {
    native_app_and_collaboration().into_iter().chain(later()).collect()
}

/// The native app's stories (M5) and the collaboration UI's (M6), with
/// the app's that followed them.
fn native_app_and_collaboration() -> Vec<&'static Scenario> {
    vec![
        &app::EVERY_MACHINE_IN_ONE_SIDEBAR,
        &app::A_FAR_FLAKY_MACHINE,
        &app::THE_SAME_WORKSPACE_ON_A_SECOND_DEVICE,
        &app::TABS_FROM_EVERY_MACHINE_IN_ONE_STRIP,
        &app::SHARED_WITH_YOU,
        &app::FILES_ON_ANOTHER_MACHINE,
        &app::PINS_A_GROUP_AND_QUICK_ACTIONS_ON_TWO_MACHINES,
        &app::A_PINS_CLICK_SHOWS_ITS_FILES,
        &app::THE_PANE_BAR_ON_ANOTHER_MACHINE,
        &app::BRANCH_AND_CHANGES_ON_ANOTHER_MACHINE,
        &app::AGENTS_ACROSS_MACHINES_IN_THE_SIDEBAR,
        &app::WHO_IS_HERE_AND_WHERE_THEY_LOOK,
        &app::SHARING_A_SERVERS_SESSION_FROM_THE_LAPTOP,
        &app::ROLES_CHANGED_PEOPLE_REMOVED,
        &app::THE_SESSION_HISTORY,
        &app::ASK_HAND_OVER_HAND_BACK,
        &app::NOT_NOW_CANCEL_UNANSWERED,
        &app::AN_OWNER_TAKES,
        &app::THE_OWNERS_APP_STARTED_AGAIN_TYPES_INTO_WHAT_IT_DROVE,
        &app::WHO_MOVED_CONTROL_AS_THE_DAEMON_TELLS_IT,
        &app::WHO_HAS_ACCESS_TOLD_WHEN_IT_CHANGES,
        &app::A_MACHINE_FORGOTTEN_WHILE_THE_APP_SHOWS_IT,
        &app::MACHINES_IN_THE_SETTINGS_TAB,
        &app::A_SERVER_ADDED_OVER_SSH_IN_THE_CARD,
        &app::THE_BELL_SOUNDS_ONCE_UNTIL_SEEN_AND_MARKS_ITS_TAB,
        &app::THE_SELECTION_IS_ECHOED_AND_A_RIGHT_CLICK_OPENS_THE_PANE_MENU,
        &app::THE_TERMINALS_THE_APP_STARTS_ARE_KEPT_UNLESS_ITS_SETTING_SAYS_NOT,
        &app::TWO_HOMES_FOR_A_LAYOUT,
        &app::AN_OWNER_TAKES_A_PANE_OF_A_SHARED_SESSION_PRIVATE_IN_THE_APP,
        &app::A_MACHINE_REACHED_BEFORE_EVERYTHING_RESTARTED_SAYS_WHEN,
        &app::A_CONNECTED_MACHINE_WHOSE_DAEMON_DIES_SAYS_OFFLINE,
        &app::A_MACHINE_WHOSE_DAEMON_RESTARTS_IS_NEVER_SAID_TO_BE_OFFLINE,
    ]
}

/// The app's stories of the milestones after M6: git, links, agents, updates,
/// worktrees, find, conversations, tools, a session's chat, closing a
/// pane others watch, forwards, and files in the sidebar and the viewer.
fn later() -> Vec<&'static Scenario> {
    let mut all = vec![
        &agent_tools::AGENT_OPENS_KEEP_FOCUS_AND_EDITS,
        &agent_tools::HELPER_SHELLS_USE_AN_ANCESTOR_AND_NARROW_PANES_USE_A_TAB,
        &agent_tools::A_PAIRED_MACHINE_OPENS_ITS_OWN_FILE_BESIDE_THE_REMOTE_SHELL,
        &private_panel::A_PRIVATE_PANEL_KEEPS_ITS_DRAFT_ACROSS_MACHINES,
        &git_actions::PUBLISH_PUSH_PULL_FETCH_AND_SYNC_FROM_THE_CHANGES_VIEW,
        &git_actions::STASHES_FROM_THE_GIT_MENU,
        &git_actions::BRANCHES_AND_THE_LAST_COMMIT_FROM_THE_GIT_MENU,
        &links::A_LINK_A_PROGRAM_MARKS_OPENS_WITH_THE_LINK_KEY_FROM_ANY_PANE,
        &diff_syntax::THE_CHANGES_VIEWS_DIFF_IS_COLOURED_BY_EACH_SIDES_WHOLE_FILE,
        &agents::AN_AGENT_NEEDING_YOU_OR_FINISHING_SOUNDS_AND_MARKS_ITS_TAB,
        &agents::A_FINISHED_TURN_IS_SEEN_PER_PERSON,
        &agents::AGENTS_SOUND_BY_THE_NOTIFY_SETTING_PANE_OR_NOT,
        &agents::THE_AGENTS_VIEW_LISTS_EVERY_AGENT_MOST_URGENT_FIRST,
        &update_pill::THE_UPDATE_PILL_UPDATES_EVERY_MACHINE_AND_OFFERS_TO_REOPEN,
        &worktrees_app::THE_WORKTREES_TAB_LISTS_THE_LINKED_WORKTREES_AS_CARDS,
        &worktrees_app::CLICKING_A_WORKTREE_SHOWS_ITS_FILES_AND_DIFFS,
        &worktrees_app::CLEAN_UP_ASKS_FIRST_AND_FORCES_ONLY_AFTER_GITS_REFUSAL,
        &worktrees_app::A_MEMBER_OF_A_SHARED_SESSION_SEES_NO_WORKTREES_ICON,
        &worktree_sizes_app::THE_CARDS_SAY_THEIR_SIZES_ONCE_MEASURED_THE_BIGGEST_FIRST,
        &find::FIND_IN_A_TERMINAL_COUNTS_LIGHTS_AND_STEPS_TO_EVERY_MATCH,
        &conversation::AN_AGENTS_CONVERSATION_IS_RESUMED_FROM_THE_SESSION_HISTORY,
        &native_fork::THE_FORK_MENU_STARTS_NATIVE_CHILDREN_AND_KEEPS_THE_SOURCES,
        &tools::RUNNING_TOOLS_SHOW_THEIR_PACKAGED_MARKS_IN_PANE_BAR_TABS_AND_SIDEBAR,
        &chat_kept::WHAT_IS_SAID_WHILE_A_CHAT_IS_CLOSED_WAITS_AND_AN_ENDED_SESSIONS_CHAT_GOES_30_DAYS_ON,
        &chat_writers::YORI_CHAT_READS_AND_SENDS_AND_FROM_A_TERMINAL_ONLY_ITS_OWN_USERS,
        &app::A_PERSON_CARD_FROM_AN_AVATAR,
        &chat_from_the_join::A_MEMBERS_CHAT_BUTTON_FROM_THE_JOIN_AND_THE_OWNERS_APP_OPENS_THE_CHAT_BY_ITSELF,
        &stage_all::STAGE_ALL_STAGES_EXACTLY_THE_FILES_LISTED,
        &discard::DISCARD_ASKS_FIRST_AND_THROWS_AWAY_ONLY_WHAT_WAS_READ,
        &app::CLOSING_A_WATCHED_PANE_ASKS_AND_ENDS_IT_FOR_EVERYONE,
        &app::A_WATCHER_THE_APP_HADNT_HEARD_OF_IS_NAMED_BY_THE_REFUSAL,
        &app::AN_EDITORS_OWN_TERMINAL_AND_YOUR_OTHER_DEVICE_ARE_ASKED_ABOUT,
        &forwards::A_SERVER_STARTED_IN_A_PANE_SHOWS_ITS_CHIP_AND_ONE_CLICK_OPENS_IT,
        &forwards::A_PORT_FORWARDED_BY_NUMBER_FROM_THE_CARD_AND_STOPPED,
        &forwards::A_LINK_TO_THE_MACHINES_LOOPBACK_OPENS_THROUGH_A_FORWARD,
        &forwards::A_FORWARD_OPENED_IN_THE_APP_OUTLIVES_IT,
    ];
    all.extend(files_in_the_sidebar_and_the_viewer());
    all.extend(layouts_and_windows());
    all.extend(snippets_and_actions());
    all
}

fn files_in_the_sidebar_and_the_viewer() -> Vec<&'static Scenario> {
    vec![
        &sidebar_files::A_RIGHT_CLICK_ON_A_SIDEBAR_ROW_OPENS_ITS_MENU,
        &sidebar_files::A_NEW_FILE_AND_FOLDER_ARE_NAMED_IN_THE_SIDEBAR,
        &sidebar_files::A_RENAME_AND_A_DELETE_IN_THE_SIDEBAR_REACH_THE_OPEN_TABS,
        &rich_viewer::A_PICTURE_OPENS_AS_A_PICTURE,
        &rich_viewer::AN_SVG_IS_DRAWN_AND_EDITED,
        &rich_viewer::MARKDOWN_IS_SHOWN_FORMATTED_AND_EDITED,
        &sidebar_drags::A_ROW_DRAGGED_ONTO_A_FOLDER_MOVES_THERE,
        &sidebar_drags::FILES_DROPPED_FROM_THE_OS_OPEN_OR_GO_INTO_A_FOLDER,
        &terminal_files::A_PATH_IN_A_TERMINAL_OPENS_BESIDE_IT_AT_ITS_LINE,
    ]
}

fn layouts_and_windows() -> Vec<&'static Scenario> {
    vec![
        &layouts::NO_PLACE_FOR_A_FILE_OR_TERMINAL,
        &layouts::ONLY_PANES_AND_A_JOIN_REQUEST,
        &layouts::BREAK_MEND_AND_RESET_A_LAYOUT,
        &layouts::EACH_WINDOW_KEEPS_ITS_OWN_DRAGS,
        &layouts::SWITCH_WHILE_A_WATCHED_TERMINAL_PRINTS,
        &layout_pieces::INSIDE_THE_BLOCKS,
        &layout_editor::BUILD_AGENTS,
        &layout_views::ONE_AGENT_IN_TWO_PLACES_HAS_ONE_SIZE,
        &saved_windows::WINDOWS_AND_TABS_SURVIVE_AN_OLDER_RELEASE_AND_THIS_ONE_TURN_ABOUT,
        &layout_look::A_STRANGERS_PICTURE_IS_REFUSED_WITH_A_NOTICE_AND_THE_WINDOW_STILL_WORKS,
        &layout_look::EVERY_LOOK_FIELD_AND_BACK,
        &layouts::PANE_SIZES_CHANGE_A_SHARED_TERMINAL_ONCE,
    ]
}

fn snippets_and_actions() -> Vec<&'static Scenario> {
    vec![
        &snippets::A_COMMAND_SELECTED_IN_A_PANE_IS_KEPT_AND_RUN_FROM_JUMP_ANYWHERE,
        &snippets::SEVERAL_LINES_RUN_WHOLE_OR_NOT_AT_ALL,
        &snippets::A_SNIPPET_THAT_CANT_RUN_SAYS_WHY_AND_SENDS_NOTHING,
        &snippets::A_SNIPPET_NEVER_WAITS_FOR_A_MACHINE_THAT_ISNT_ANSWERING,
        &snippets::A_HAND_EDIT_SHOWS_AT_ONCE_AND_THE_APPS_EDIT_KEEPS_THE_REST,
        &snippets::ONE_BAD_ENTRY_COSTS_ONLY_ITSELF_AND_A_BROKEN_FILE_NOTHING_LOADED,
        &snippets::A_SNIPPET_CHANGED_IN_THE_FILE_WHILE_EDITED_IS_NEVER_WRITTEN_OVER,
        &snippets::DELETE_ASKS_FIRST_AND_A_FAILED_WRITE_KEEPS_THE_SNIPPET,
        &snippets::AN_UNSAVED_DRAFT_IS_ASKED_ABOUT_WHERE_SETTINGS_IS,
        &snippets::A_SNIPPET_IS_FOUND_AMONG_MORE_MATCHING_PLACES_THAN_ARE_LISTED,
        &snippet_targets::A_SNIPPET_FOR_A_SHELL_ON_ANOTHER_MACHINE_RUNS_THERE,
        &snippet_targets::A_SNIPPETS_NEW_SHELL_TAB_CAN_BE_GONE_ON_IN,
        &snippet_targets::A_SNIPPET_FOR_A_MACHINE_IT_CANT_RUN_ON_IS_REFUSED,
        &snippet_targets::A_SNIPPET_FOR_AN_AGENT_STARTS_IT_OR_TYPES_INTO_THE_ONE_IN_FRONT,
        &snippet_targets::A_SNIPPET_RETARGETED_UNDER_THE_KEYS_IS_DESELECTED,
        &snippet_targets::A_PLAIN_SNIPPET_NEVER_OPENS_A_TAB,
        &quick_actions::QUICK_ACTIONS_WRITTEN_BY_HAND_SHOW_AT_ONCE_AND_A_BAD_FILE_COSTS_NOTHING,
        &quick_actions::THE_SIDEBARS_ROWS_SHOW_THE_PERSONS_QUICK_ACTIONS,
        &quick_actions_pane_bar::PANE_BAR_QUICK_ACTIONS_INLINE_LIT_AND_NARROW_COLLAPSE,
        &quick_actions::THE_NEW_TAB_MENU_LISTS_THE_PERSONS_QUICK_ACTIONS,
        &quick_actions_pane_bar::PANE_BAR_SNIPPETS_SEND_OR_SPLIT_FOLLOWING_M5U_RULES,
        &quick_actions_pane_bar::SHARED_PANE_WATCHING_DIMS_SEND_SNIPPETS_WHILE_PANELS_STAY_READY,
        &quick_actions_pane_bar::UNAVAILABLE_TARGETS_DIM_OR_HIDE_BY_MACHINE_AND_MISSING_SNIPPET,
        &quick_actions_pane_bar::EXTENSION_QUICK_ACTION_TOGGLES_APPROVED_AND_REVIEWS_UNAPPROVED,
        &quick_actions_settings::SETTINGS_QUICK_ACTIONS_UI_PREVIEW_ICONS_AND_DRAFT_GUARD,
        &quick_actions_settings::JUMP_ANYWHERE_RUNS_QUICK_ACTIONS_AND_RELOADS_ACROSS_WINDOWS,
        &quick_actions_groups::QUICK_ACTION_GROUPS_HOVER_DROPDOWN_FLYOUT_AND_DELETE_CLEANUP,
        &quick_actions_dragging::QUICK_ACTIONS_ARE_DRAGGED_BETWEEN_GROUPS_AND_UNDONE,
        &usage::NOTHING_IS_REPORTED_ONCE_TURNED_OFF_OR_WHILE_THE_SETTING_CANT_BE_READ,
        &usage::A_DAY_OF_USE_SENDS_ONE_REPORT_OF_THE_MACHINES_A_PERSON_OWNS,
        &languages::PICKING_JAPANESE_CHANGES_EVERY_WINDOW_AT_ONCE_AND_LASTS,
        &languages::JUMP_ANYWHERE_FINDS_A_COMMAND_IN_JAPANESE_ENGLISH_AND_BY_ITS_ID,
        &languages::EVERY_WORD_YORI_SAYS_IS_FROM_A_LANGUAGE_PACK,
        &languages::JAPANESE_WAITS_FOR_ITS_FONT_WHERE_THE_SYSTEM_HAS_NONE,
        &languages::A_LANGUAGE_IS_ADDED_AND_EDITED_FROM_SETTINGS,
        &mic::GLOBAL_MIC_TOGGLE_FOLLOWS_FOCUS_AND_STREAMS_REAL_AUDIO,
        &mic::SHARED_SESSION_MIC_AUTHORITY_PRESENCE_AND_TAKEOVER,
        &mic::LIFECYCLE_SAFETY_UNFOCUS_DISCONNECT_AND_PANE_CLOSE,
        &mic::SETTINGS_DEVICE_PERSISTENCE_TEST_METER_AND_SHORTCUT,
        &mic::NARROW_PANE_BAR_PINS_LIVE_MIC_AND_SHOWS_LISTENING_MUTED,
    ]
}
