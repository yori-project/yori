//! The settings sections available in this build, kept for this run.

use crate::language::Message;
use crate::language::messages::{commands, settings, snippets};

/// Which part of the settings tab is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    /// This app's version, and what stays when a terminal is closed.
    #[default]
    General,
    /// The theme and the interface's font.
    Appearance,
    /// Pick a layout or edit a personal copy.
    Layouts,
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
            &[General, Appearance, Layouts, Terminal, Agents, Machines, Snippets, QuickActions, Extensions];
        if crate::panel::SUPPORTED { sections } else { sections.split_at(sections.len() - 1).0 }
    };

    /// As `state` says it.
    pub fn as_str(self) -> &'static str {
        match self {
            Section::General => "general",
            Section::Appearance => "appearance",
            Section::Layouts => "layouts",
            Section::Terminal => "terminal",
            Section::Agents => "agents",
            Section::Machines => "machines",
            Section::Snippets => "snippets",
            Section::QuickActions => "quick-actions",
            Section::Extensions => "extensions",
        }
    }

    /// Its name, as the settings tab shows it.
    pub fn name(self) -> Message {
        match self {
            Section::General => settings::section_general(),
            Section::Appearance => settings::section_appearance(),
            Section::Layouts => settings::section_layouts(),
            Section::Terminal => settings::section_terminal(),
            Section::Agents => settings::section_agents(),
            Section::Machines => settings::section_machines(),
            Section::Snippets => snippets::title(),
            Section::QuickActions => settings::section_quick_actions(),
            Section::Extensions => commands::extensions(),
        }
    }

    /// The glyph drawn before its name, in the section list and the
    /// narrow menu (the `Settings` and `SettingsNarrow` boards).
    pub fn icon(self) -> SectionIcon {
        match self {
            Section::General => SectionIcon::Rings,
            Section::Appearance => SectionIcon::HalfDisc,
            Section::Layouts => SectionIcon::Layout,
            Section::Terminal => SectionIcon::Terminal,
            Section::Agents => SectionIcon::Note,
            Section::Machines => SectionIcon::Screen,
            Section::Snippets => SectionIcon::Lines,
            Section::QuickActions => SectionIcon::Bolt,
            Section::Extensions => SectionIcon::Grid,
        }
    }

    /// What it holds, under its name.
    pub fn about(self) -> Message {
        match self {
            Section::General => settings::about_general(),
            Section::Appearance => settings::about_appearance(),
            Section::Layouts => settings::about_layouts(),
            Section::Terminal => settings::about_terminal(),
            Section::Agents => settings::about_agents(),
            Section::Machines => settings::about_machines(),
            Section::Snippets => snippets::about(),
            Section::QuickActions => settings::about_quick_actions(),
            Section::Extensions => settings::about_extensions(),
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
    /// A window split into three blocks.
    Layout,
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
            (Section::Layouts, SectionIcon::Layout),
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
