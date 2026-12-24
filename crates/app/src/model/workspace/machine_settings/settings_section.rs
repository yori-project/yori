//! The settings sections available in this build, kept for this run.

/// Which part of the settings tab is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    /// This app's version, and what stays when a terminal is closed.
    #[default]
    General,
    /// The theme and the interface's font.
    Appearance,
    /// How terminals look and take keys.
    Terminal,
    /// Which agent a pin starts, and how agents get attention.
    Agents,
    /// The machines this home dials.
    Machines,
    /// Commands kept under a name.
    Snippets,
    /// Reusable one-click triggers placed on rows, pane bars and the `+` menu.
    QuickActions,
    /// Discover and manage private extensions.
    Extensions,
}

impl Section {
    /// Every one, in the settings tab's order.
    pub const ALL: &'static [Section] = {
        use Section::*;
        let sections: &[Section] =
            &[General, Appearance, Terminal, Agents, Machines, Snippets, QuickActions, Extensions];
        if crate::panel::SUPPORTED { sections } else { sections.split_at(sections.len() - 1).0 }
    };

    /// As `state` says it.
    pub fn as_str(self) -> &'static str {
        match self {
            Section::General => "general",
            Section::Appearance => "appearance",
            Section::Terminal => "terminal",
            Section::Agents => "agents",
            Section::Machines => "machines",
            Section::Snippets => "snippets",
            Section::QuickActions => "quick-actions",
            Section::Extensions => "extensions",
        }
    }

    /// Its name, as the settings tab shows it.
    pub fn name(self) -> &'static str {
        match self {
            Section::General => "General",
            Section::Appearance => "Appearance",
            Section::Terminal => "Terminal",
            Section::Agents => "Agents & sounds",
            Section::Machines => "Machines",
            Section::Snippets => "Snippets",
            Section::QuickActions => "Quick actions",
            Section::Extensions => "Extensions",
        }
    }

    /// The glyph drawn before its name, in the section list and the
    /// narrow menu (the `Settings` and `SettingsNarrow` boards).
    pub fn icon(self) -> SectionIcon {
        match self {
            Section::General => SectionIcon::Rings,
            Section::Appearance => SectionIcon::HalfDisc,
            Section::Terminal => SectionIcon::Terminal,
            Section::Agents => SectionIcon::Note,
            Section::Machines => SectionIcon::Screen,
            Section::Snippets => SectionIcon::Lines,
            Section::QuickActions => SectionIcon::Bolt,
            Section::Extensions => SectionIcon::Grid,
        }
    }

    /// What it holds, under its name.
    pub fn about(self) -> &'static str {
        match self {
            Section::General => "This app, and what stays when you close a terminal.",
            Section::Appearance => "The window's colours and the interface's font.",
            Section::Terminal => "How terminals look and take your keys.",
            Section::Agents => "Which agent a pin starts, and how agents get your attention.",
            Section::Machines => "This machine, and the machines this home dials.",
            Section::Snippets => "Commands kept under a name, to run from Jump anywhere in the terminal you are in.",
            Section::QuickActions => "One-click triggers for snippets, agents, panels and extensions across the app.",
            Section::Extensions => "Discover, install and manage private extensions.",
        }
    }
}

/// A section's glyph, drawn as the window's icons are (client.md, Icons).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionIcon {
    /// `◎`: a ring round a smaller one.
    Rings,
    /// `◐`: a ring, its left half filled.
    HalfDisc,
    /// `›_`: the terminal icon, a chevron and an underscore.
    Terminal,
    /// `♪`: a note, its head filled, its stem and flag stroked.
    Note,
    /// `▭`: a rectangle wider than it is tall.
    Screen,
    /// `≡`: three lines, the last the shortest.
    Lines,
    /// `⚡`: a lightning bolt.
    Bolt,
    /// Four tiles.
    Grid,
}

impl super::super::Workspace {
    /// Whether the settings tab shows one of the app's sections (not
    /// Machines), which take its keys.
    pub fn app_settings_shown(&self) -> bool {
        self.settings_shown() && self.settings_section != Section::Machines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_section_has_the_boards_glyph_and_no_two_share_one() {
        let icons: Vec<(Section, SectionIcon)> = Section::ALL.iter().copied().map(|s| (s, s.icon())).collect();
        let mut expected = vec![
            (Section::General, SectionIcon::Rings),
            (Section::Appearance, SectionIcon::HalfDisc),
            (Section::Terminal, SectionIcon::Terminal),
            (Section::Agents, SectionIcon::Note),
            (Section::Machines, SectionIcon::Screen),
            (Section::Snippets, SectionIcon::Lines),
            (Section::QuickActions, SectionIcon::Bolt),
        ];
        if crate::panel::SUPPORTED {
            expected.push((Section::Extensions, SectionIcon::Grid));
        }
        assert_eq!(icons, expected);
    }
}
