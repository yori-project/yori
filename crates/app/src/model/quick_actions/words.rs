//! The words `actions.toml` uses, and what each stands for.

/// An enum whose values each have one word in the file.
macro_rules! words {
    ($(#[$doc:meta])* $type:ident { $($(#[$value_doc:meta])* $value:ident = $word:literal,)* }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $type {
            $($(#[$value_doc])* $value,)*
        }

        impl $type {
            /// Every one, in the order they are offered.
            pub const ALL: &'static [$type] = &[$($type::$value),*];

            /// Its word in the file.
            pub fn word(self) -> &'static str {
                match self {
                    $($type::$value => $word,)*
                }
            }

            /// What `word` stands for.
            pub fn parse(word: &str) -> Option<$type> {
                Self::ALL.iter().copied().find(|v| v.word() == word)
            }
        }
    };
}

words! {
    /// Where an action's terminal opens when it is pressed on a pane's bar.
    /// Anywhere else it is a tab.
    Opens {
        /// A tab of its own.
        NewTab = "new-tab",
        /// Beside the pane.
        SplitRight = "split-right",
        /// Under the pane.
        SplitDown = "split-down",
    }
}

words! {
    /// One of the app's own views.
    Panel {
        /// The changes view.
        Changes = "changes",
        /// A machine's worktrees.
        Worktrees = "worktrees",
        /// A session's history.
        History = "history",
        /// A session's chat.
        Chat = "chat",
        /// The Agents view.
        Agents = "agents",
        /// Settings.
        Settings = "settings",
        /// A machine's folders in the sidebar.
        Folders = "folders",
        /// Frameless TailRemote remote desktop for a remote machine.
        RemoteDesktop = "remote-desktop",
    }
}

words! {
    /// What one of the app's own buttons does.
    Builtin {
        /// A new terminal tab in the folder.
        NewTerminal = "new-terminal",
        /// The folder or file in the editor.
        OpenEditor = "open-editor",
        /// Its path on the clipboard.
        CopyPath = "copy-path",
        /// The folder pinned, or unpinned.
        PinToggle = "pin-toggle",
        /// A terminal under the pane.
        SplitDown = "split-down",
        /// The pane's terminal kept, or no longer.
        KeepTerminal = "keep-terminal",
        /// The pane's find field.
        Find = "find",
    }
}

words! {
    /// An icon the app draws for a snippet's action.
    Glyph {
        /// A lightning bolt.
        Bolt = "bolt",
        /// A play button's triangle.
        Play = "play",
        /// A flask.
        Beaker = "beaker",
        /// A rocket.
        Rocket = "rocket",
        /// A beetle.
        Bug = "bug",
        /// A spanner.
        Wrench = "wrench",
        /// A cylinder of disks.
        Database = "database",
        /// Two units of a rack.
        Server = "server",
        /// A branch leaving a line of commits.
        Git = "git",
        /// An arrow round a circle.
        Refresh = "refresh",
        /// An eye.
        Eye = "eye",
        /// A shield.
        Shield = "shield",
        /// A parcel.
        Package = "package",
        /// A flame.
        Flame = "flame",
        /// A bin.
        Trash = "trash",
        /// A five-pointed star.
        Star = "star",
    }
}

words! {
    /// The colour of a snippet's glyph: a name for one of the theme's.
    Tint {
        /// The accent.
        Lime = "lime",
        /// Blue.
        Blue = "blue",
        /// Purple.
        Purple = "purple",
        /// Amber.
        Amber = "amber",
        /// Coral.
        Coral = "coral",
        /// Green.
        Green = "green",
        /// As quiet as the row's own icons.
        Neutral = "neutral",
    }
}
