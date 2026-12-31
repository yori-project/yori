//! The app's model: everything that decides what the window shows and
//! what a command does, with no winit or wgpu, so it is
//! unit tested without a window. `ui` draws it and turns the OS's events
//! into its commands.

pub mod agent_list;
pub mod agent_picker;
pub mod agents_view;
pub mod blocks;
pub mod browser;
pub mod cache;
pub mod catalog;
pub mod changes;
pub mod chat;
pub mod chrome;
pub mod columns;
pub mod commands;
pub mod connect;
#[cfg(test)]
pub(crate) mod counted;
pub mod dates;
pub mod entry_id;
pub mod files;
pub mod find_keys;
pub mod folder_rows;
pub mod forwards;
pub mod git;
pub mod git_actions;
pub mod git_commands;
pub mod git_menu;
pub mod git_picker;
pub mod git_state;
pub(crate) mod handover;
pub mod highlight;
pub mod history;
pub mod icon;
pub mod jump;
pub mod jump_order;
pub mod keymap;
pub mod layout;
pub mod layout_card;
pub mod layouts;
pub mod link;
pub(crate) mod look;
pub mod machine_path;
pub mod machine_row_fit;
pub mod machines;
pub mod member_colour;
pub mod mic;
pub mod no_relay;
pub mod own_icons;
pub mod pane;
pub mod pane_find;
#[cfg(test)]
mod pane_hears_control;
pub mod panebar;
pub mod panes;
pub mod persist;
pub mod person_card;
pub mod placement;
pub mod predict;
pub mod presence;
pub mod quick_actions;
pub mod quick_start;
pub mod render;
pub mod resume;
pub mod role_words;
pub mod row_text;
pub mod run;
pub mod sandbox;
pub mod settings;
pub mod settings_width;
pub mod setup;
pub mod share;
pub mod shells;
pub mod shown_name;
pub mod sidebar;
pub mod sidebar_note;
pub mod sidebar_top;
pub mod snippets;
pub mod state;
pub mod strip;
pub mod strip_names;
pub mod structure;
pub mod switcher;
pub mod theme;
pub mod theme_choice;
mod toml_text;
pub mod ui_font;
pub mod viewer;
pub mod workspace;
pub mod worktrees;

use crate::language::messages::config;
use crate::language::{self, Said, Theirs};

/// Something wrong in a file the user edits (`settings.toml`, `keys.toml`,
/// a theme), with the line it's on when known. The rest of the file still
/// applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// 1-based.
    pub line: Option<usize>,
    /// What's wrong, in plain words.
    pub message: Said,
}

impl Problem {
    /// `message`, at the line where `key` is set in `text`.
    pub fn at(text: &str, key: &str, message: impl Into<Said>) -> Problem {
        Problem { line: line_of(text, key), message: message.into() }
    }

    /// A file that isn't TOML at all.
    pub fn from_toml(text: &str, error: &toml::de::Error) -> Problem {
        let line = error.span().map(|span| text[..span.start.min(text.len())].matches('\n').count() + 1);
        Problem { line, message: Theirs::error(language::readable(error.message().trim())).into() }
    }

    /// It as said of `file`.
    pub fn of(self, file: impl Into<String>) -> Said {
        let file = Theirs::path(file);
        match self.line {
            Some(line) => config::at_line(file, Theirs::number(line), self.message).into(),
            None => config::of_file(file, self.message).into(),
        }
    }
}

/// The 1-based line where `key` is set (`key =`, `"key" =`) or opened
/// (`[key]`) in `text`.
fn line_of(text: &str, key: &str) -> Option<usize> {
    text.lines()
        .position(|line| {
            let line = line.trim_start();
            let rest = line
                .strip_prefix(&format!("\"{key}\""))
                .or_else(|| line.strip_prefix(&format!("'{key}'")))
                .or_else(|| line.strip_prefix(key));
            match rest {
                Some(rest) => rest.trim_start().starts_with('='),
                None => line.starts_with(&format!("[{key}]")),
            }
        })
        .map(|i| i + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keys_line_is_found_quoted_or_bare() {
        let text = "[app]\n\"cmd-d\" = \"x\"\n  size = 3\n";
        assert_eq!(line_of(text, "cmd-d"), Some(2));
        assert_eq!(line_of(text, "size"), Some(3));
        assert_eq!(line_of(text, "app"), Some(1));
        assert_eq!(line_of(text, "nope"), None);
    }
}
