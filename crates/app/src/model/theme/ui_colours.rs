//! The UI's colours: every key a theme file may set under `[ui]`.

use super::Rgba;

macro_rules! colours {
    ($(#[$doc:meta] $name:ident),* $(,)?) => {
        /// The UI's colours.
        #[derive(Debug, Clone, PartialEq)]
        pub struct UiColours {
            $(#[$doc] pub $name: Rgba,)*
        }

        /// Every UI colour's key, as a theme file names it.
        pub const UI_KEYS: &[&str] = &[$(stringify!($name)),*];

        impl UiColours {
            /// Every colour `c`.
            pub(super) fn filled(c: Rgba) -> UiColours {
                UiColours { $($name: c,)* }
            }

            pub(in crate::model) fn slot(&mut self, key: &str) -> Option<&mut Rgba> {
                match key {
                    $(stringify!($name) => Some(&mut self.$name),)*
                    _ => None,
                }
            }
        }
    };
}

colours! {
    /// The window behind everything.
    window,
    /// Text.
    text,
    /// Sidebar rows; the tab strip's group labels.
    secondary,
    /// The Jump anywhere button.
    muted,
    /// Section labels, counts, meta.
    label,
    /// A pane's card.
    pane,
    /// A pane's border; the sidebar's tree guide line.
    border,
    /// The focused pane's border.
    focus,
    /// The line under a pane bar.
    pane_bar_border,
    /// Pane bar text.
    pane_bar_text,
    /// Pane bar title.
    pane_bar_title,
    /// Pane bar icon buttons.
    pane_bar_action,
    /// A hovered row and tab, and the selected one's fill unless `current` says otherwise.
    selected,
    /// The current row and tab: the focused pane's session, the shown tab.
    current,
    /// Text on `current`.
    current_text,
    /// Icons and meta on `current`.
    current_label,
    /// The Jump anywhere button's border.
    button_border,
    /// Between groups of tabs.
    tab_divider,
    /// The accent.
    accent,
    /// Text on the accent.
    text_on_accent,
    /// State dot: running.
    running,
    /// State dot: exited.
    exited,
    /// State dot: unreachable.
    unreachable,
    /// State dot: needs you.
    needs_you,
    /// State text: needs you.
    needs_you_text,
    /// Pane bar dot: running.
    bar_running,
    /// Pane bar dot: an agent working.
    bar_working,
    /// Pane bar dot: an agent that needs you, dulled.
    bar_needs_you,
    /// Pane bar dot: an agent that finished a turn you haven't seen.
    bar_finished,
    /// Pane bar dot: who drives.
    bar_driver,
    /// Pane bar diff count: lines added.
    bar_added,
    /// Pane bar diff count: lines removed.
    bar_removed,
    /// Jump anywhere's card, and dialogs like it.
    dialog,
    /// Its border, and the settings form's controls'.
    dialog_border,
    /// A text field's inside.
    field,
    /// Lines between a dialog's parts.
    divider,
    /// The changes view: an added line's background.
    diff_added,
    /// An added line's text.
    diff_added_text,
    /// A changed word in an added line.
    diff_added_word,
    /// An added line's number.
    diff_added_number,
    /// A removed line's background.
    diff_removed,
    /// A removed line's text.
    diff_removed_text,
    /// A changed word in a removed line.
    diff_removed_word,
    /// A removed line's number.
    diff_removed_number,
    /// An unchanged line's number.
    diff_number,
    /// A hunk's header's background.
    diff_hunk,
    /// The file list's count of lines added.
    diff_count_added,
    /// Its count of lines removed.
    diff_count_removed,
    /// "new" beside a new file.
    diff_new,
    /// A quick action's icon tinted blue.
    blue,
    /// One tinted purple.
    purple,
    /// A warning's words, and its card at a tenth.
    warning,
    /// A chat message's bubble.
    bubble,
    /// The person's own message's bubble.
    bubble_yours,
}
