//! The narrow settings tab's section button and its menu (the
//! `SettingsNarrow` board and its notes): where the pane is too narrow
//! for the section list, a button names the section shown and opens a
//! menu of them all. The button has the keys once clicked, or once its
//! menu closes by a pick or Escape; the app has no other way to it.

use super::super::settings_width::SettingsWidth;
use super::{Section, Workspace};
use serde_json::{Value, json};

/// The section button and its menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectionMenu {
    /// Closed, and the button hasn't the keys.
    #[default]
    Idle,
    /// Closed, and the button has the keys: its focus ring drawn.
    Button,
    /// Open, the keys on a row.
    Open {
        /// The row the keys are on.
        active: Section,
    },
}

/// Where a click on the section button or its menu landed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionMenuHit {
    /// The button: opens its menu, or closes it.
    Button,
    /// A section's row in the menu.
    Row(Section),
    /// The menu's card, between its rows.
    Card,
    /// Outside the open menu: a click closes it.
    Outside,
}

impl Workspace {
    /// Whether the settings tab shows in a pane too narrow for its section
    /// list, which is then the menu.
    pub fn settings_narrow(&self) -> bool {
        let Some(tab) = self.settings_tab else { return false };
        let rect = self.pane_rects().into_iter().find(|(pane, _)| *pane == tab).map(|(_, r)| r);
        rect.is_some_and(|r| SettingsWidth::of(r.w) == SettingsWidth::Narrow)
    }

    /// The menu as it is now: closed and without the keys unless the
    /// settings tab is shown, narrow.
    pub fn section_menu(&self) -> SectionMenu {
        if self.settings_shown() && self.settings_narrow() { self.settings_menu } else { SectionMenu::Idle }
    }

    /// A click on the section button: its menu opens on the section shown,
    /// or closes, the button keeping the keys.
    pub fn section_button_clicked(&mut self) {
        self.settings_menu = match self.section_menu() {
            SectionMenu::Open { .. } => SectionMenu::Button,
            SectionMenu::Idle | SectionMenu::Button => SectionMenu::Open { active: self.settings_section },
        };
    }

    /// A row of the menu picked: its section shown, the menu closed and
    /// the button keeping the keys.
    pub fn section_picked(&mut self, section: Section) {
        self.show_section(section);
        self.settings_menu = SectionMenu::Button;
    }

    /// A click anywhere but the button and its menu, or an app chord run
    /// while the menu is open: the menu closes and the button lets the
    /// keys go.
    pub fn section_menu_left(&mut self) {
        self.settings_menu = SectionMenu::Idle;
    }

    /// A key (as `KeyPress::chord_key` names it) while the button or its
    /// menu may have the keys: whether it took it. Open, the menu takes
    /// every key.
    pub fn section_menu_key(&mut self, key: Option<&str>) -> bool {
        match self.section_menu() {
            SectionMenu::Idle => false,
            SectionMenu::Button => self.section_button_key(key),
            SectionMenu::Open { active } => {
                self.section_list_key(active, key);
                true
            }
        }
    }

    /// A key on the button: ↑, ↓, Enter or Space open the menu, Tab lets
    /// the keys go; any other goes on (Page Down still scrolls).
    fn section_button_key(&mut self, key: Option<&str>) -> bool {
        match key {
            Some("up" | "down" | "enter" | "space") => {
                self.settings_menu = SectionMenu::Open { active: self.settings_section };
                true
            }
            Some("tab") => {
                self.settings_menu = SectionMenu::Idle;
                true
            }
            _ => false,
        }
    }

    /// A key in the open menu, the keys on `active`: ↑ and ↓ move, held at
    /// the ends, Home and End go to the first and last; Enter or Space
    /// pick; Escape closes it, the button keeping the keys; Tab closes it
    /// and lets them go.
    fn section_list_key(&mut self, active: Section, key: Option<&str>) {
        let last = Section::ALL.len() - 1;
        let at = Section::ALL.iter().position(|s| *s == active).unwrap_or(0);
        let to = match key {
            Some("up") => at.saturating_sub(1),
            Some("down") => (at + 1).min(last),
            Some("home") => 0,
            Some("end") => last,
            Some("enter" | "space") => return self.section_picked(active),
            Some("escape") => {
                self.settings_menu = SectionMenu::Button;
                return;
            }
            Some("tab") => return self.section_menu_left(),
            _ => return,
        };
        self.settings_menu = SectionMenu::Open { active: Section::ALL[to] };
    }

    /// `state`'s `settings.menu`: whether the tab is narrow, whether the
    /// button has the keys and its menu is open, and each section,
    /// whether it is the one shown and the one the keys are on.
    pub fn section_menu_json(&self) -> Value {
        let menu = self.section_menu();
        let options: Vec<Value> = Section::ALL
            .iter()
            .map(|s| {
                json!({
                    "section": s.as_str(),
                    "name": self.languages.show(&s.name().into()).text(),
                    "selected": *s == self.settings_section,
                    "active": menu == SectionMenu::Open { active: *s },
                })
            })
            .collect();
        json!({
            "narrow": self.settings_narrow(),
            "focused": menu == SectionMenu::Button,
            "expanded": matches!(menu, SectionMenu::Open { .. }),
            "options": options,
        })
    }
}

#[cfg(test)]
mod tests;
