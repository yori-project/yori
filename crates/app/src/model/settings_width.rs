//! How the settings tab is laid out for its pane's width (the `Settings`
//! and `SettingsNarrow` boards): the section list at the left while the
//! pane has room for it beside the least a card takes, else a menu button
//! at the top and the cards the pane's width. And how many columns the
//! Machines section lays its cards in (the `RelayToggle` board): two where
//! two of the least a card takes fit side by side, else one.

/// The pane's padding at either side, wide.
pub const WIDE_SIDE_PAD: f32 = 32.0;
/// The pane's padding at either side, narrow.
pub const NARROW_SIDE_PAD: f32 = 16.0;
/// The section list's column.
pub const SECTIONS_COLUMN: f32 = 200.0;
/// Between the section list and the section.
pub const SECTIONS_GAP: f32 = 32.0;
/// The least a card takes.
const CARD_LEAST: f32 = 360.0;
/// Between the Machines section's cards, across and down.
pub const CARD_GAP: f32 = 12.0;
/// The narrowest pane the section list fits in, beside the least card.
const WIDE_FROM: f32 = WIDE_SIDE_PAD + SECTIONS_COLUMN + SECTIONS_GAP + CARD_LEAST + WIDE_SIDE_PAD;
/// The narrowest pane that holds the least card at the narrow padding:
/// what the sidebar leaves the panes before it gives way (the owner,
/// 2026-11-27).
pub const NARROW_PANE_LEAST: f32 = NARROW_SIDE_PAD + CARD_LEAST + NARROW_SIDE_PAD;
/// The narrowest Machines column that holds two of the least card side by side.
const TWO_CARDS_FROM: f32 = CARD_LEAST + CARD_GAP + CARD_LEAST;

/// The settings tab's layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsWidth {
    /// The section list at the left, the section beside it.
    Wide,
    /// The menu button at the top, the section under it.
    Narrow,
}

impl SettingsWidth {
    /// The layout for a settings pane `pane_width` wide.
    pub fn of(pane_width: f32) -> SettingsWidth {
        if pane_width < WIDE_FROM { SettingsWidth::Narrow } else { SettingsWidth::Wide }
    }
}

/// How many columns the Machines section lays the cards of the machines
/// this home dials in, for its column `width` wide.
pub fn machine_card_columns(width: f32) -> usize {
    if width < TWO_CARDS_FROM { 1 } else { 2 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_section_list_fits_from_656_px_and_is_a_menu_below() {
        assert_eq!(WIDE_FROM, 656.0, "32 + 200 + 32 + 360 + 32");
        assert_eq!(SettingsWidth::of(656.0), SettingsWidth::Wide);
        assert_eq!(SettingsWidth::of(1200.0), SettingsWidth::Wide);
        assert_eq!(SettingsWidth::of(655.9), SettingsWidth::Narrow);
        assert_eq!(SettingsWidth::of(392.0), SettingsWidth::Narrow);
        assert_eq!(NARROW_PANE_LEAST, 392.0, "16 + 360 + 16");
    }

    #[test]
    fn the_machines_cards_go_in_two_columns_from_732_px() {
        assert_eq!(TWO_CARDS_FROM, 732.0, "360 + 12 + 360");
        assert_eq!(machine_card_columns(732.0), 2);
        assert_eq!(machine_card_columns(780.0), 2, "the widest the section's column grows");
        assert_eq!(machine_card_columns(731.9), 1);
        assert_eq!(machine_card_columns(360.0), 1);
    }
}
