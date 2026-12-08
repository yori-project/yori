//! Floating chrome: a theme's `[chrome]` table. With it the sidebar and
//! the tab strip are cards set in from the window's edge, on a desk of
//! their own colour; without it they sit flush on the window, as Yori Dark
//! and Yori Light draw them.

use super::Problem;
use super::theme::{Rgba, Theme, UI_KEYS};

/// How far the sidebar's and the tab strip's cards sit from the window's
/// edge, how round they are, the desk behind them, and the UI colours
/// each card has of its own (`[chrome.sidebar]`, `[chrome.strip]`), so a
/// dark sidebar and a light strip can sit beside dark panes.
#[derive(Debug, Clone, PartialEq)]
pub struct Chrome {
    /// What shows between the cards and around the panes.
    pub desk: Rgba,
    /// From the window's edge to the cards, and between them.
    pub inset: f32,
    /// The sidebar card's corner radius.
    pub radius: f32,
    /// The sidebar's own UI colours, over the theme's.
    pub sidebar: Vec<(String, Rgba)>,
    /// The tab strip's own UI colours, over the theme's.
    pub strip: Vec<(String, Rgba)>,
}

/// What a `[chrome]` table leaves out.
const DEFAULT_INSET: f32 = 10.0;
const DEFAULT_RADIUS: f32 = 18.0;
const MAX_INSET: f32 = 24.0;
const MAX_RADIUS: f32 = 28.0;

impl Chrome {
    /// A `[chrome]` table over `start` (or the defaults on a `desk` of
    /// `window`), and what in it couldn't apply.
    pub fn apply(start: Option<Chrome>, window: Rgba, table: &toml::Table, text: &str) -> (Chrome, Vec<Problem>) {
        let mut chrome = start.unwrap_or(Chrome {
            desk: window,
            inset: DEFAULT_INSET,
            radius: DEFAULT_RADIUS,
            sidebar: Vec::new(),
            strip: Vec::new(),
        });
        let mut problems = Vec::new();
        for (k, v) in table {
            if k == "sidebar" || k == "strip" {
                problems.extend(chrome.card_colours(k, v, text));
            } else if let Err(why) = chrome.set(k, v) {
                problems.push(Problem::at(text, k, why));
            }
        }
        (chrome, problems)
    }

    /// One of the table's own settings, or why it can't apply.
    fn set(&mut self, k: &str, v: &toml::Value) -> Result<(), String> {
        match k {
            "desk" => {
                self.desk = v
                    .as_str()
                    .and_then(Rgba::parse)
                    .ok_or_else(|| format!("`{k}` should be a colour like \"#1A1E25\""))?
            }
            "inset" => {
                self.inset =
                    number_upto(v, MAX_INSET).ok_or(format!("`inset` should be a number from 0 to {MAX_INSET}"))?
            }
            "radius" => {
                self.radius =
                    number_upto(v, MAX_RADIUS).ok_or(format!("`radius` should be a number from 0 to {MAX_RADIUS}"))?
            }
            _ => return Err(format!("no chrome setting called `{k}`")),
        }
        Ok(())
    }

    /// `[chrome.sidebar]` or `[chrome.strip]`, and what in it couldn't apply.
    fn card_colours(&mut self, k: &str, v: &toml::Value, text: &str) -> Vec<Problem> {
        let Some(colours) = v.as_table() else {
            return vec![Problem::at(text, k, format!("`{k}` should be a table of UI colours"))];
        };
        let into = if k == "sidebar" { &mut self.sidebar } else { &mut self.strip };
        let mut problems = Vec::new();
        region(into, colours, text, &mut problems);
        problems
    }
}

/// `v` as a number from 0 to `most`, if it is one.
fn number_upto(v: &toml::Value, most: f32) -> Option<f32> {
    let n = v.as_integer().map(|n| n as f64).or_else(|| v.as_float())? as f32;
    (0.0..=most).contains(&n).then_some(n)
}

impl Theme {
    /// A table `apply` doesn't take itself: `[chrome]`, or no such setting.
    pub(super) fn apply_rest(&mut self, key: &str, value: &toml::Value, text: &str) -> Vec<Problem> {
        let Some(table) = value.as_table().filter(|_| key == "chrome") else {
            return vec![Problem::at(text, key, format!("no theme setting called `{key}`"))];
        };
        let (chrome, refused) = Chrome::apply(self.chrome.take(), self.ui.window, table, text);
        self.chrome = Some(chrome);
        refused
    }

    /// This theme with `overrides` over its UI colours: a floating
    /// sidebar's or tab strip's own (`[chrome.sidebar]`, `[chrome.strip]`).
    pub fn with_ui(&self, overrides: &[(String, Rgba)]) -> Theme {
        let mut theme = self.clone();
        for (key, colour) in overrides {
            if let Some(slot) = theme.ui.slot(key) {
                *slot = *colour;
            }
        }
        theme
    }
}

/// One card's UI colours: every key one of `[ui]`'s, every value a colour.
fn region(into: &mut Vec<(String, Rgba)>, colours: &toml::Table, text: &str, problems: &mut Vec<Problem>) {
    for (k, v) in colours {
        match (UI_KEYS.contains(&k.as_str()), v.as_str().and_then(Rgba::parse)) {
            (true, Some(colour)) => {
                into.retain(|(key, _)| key != k);
                into.push((k.clone(), colour));
            }
            (true, None) => problems.push(Problem::at(text, k, format!("`{k}` should be a colour like \"#1A1E25\""))),
            (false, _) => problems.push(Problem::at(text, k, format!("no theme colour called `{k}`"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(text: &str) -> toml::Table {
        text.parse::<toml::Table>().unwrap()["chrome"].as_table().unwrap().clone()
    }

    #[test]
    fn a_table_sets_what_it_names_and_keeps_the_rest() {
        let text = "[chrome]\ndesk = \"#E4E4DE\"\ninset = 12\n";
        let (c, problems) = Chrome::apply(None, Rgba::rgb(0, 0, 0), &table(text), text);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!((c.desk, c.inset, c.radius), (Rgba::rgb(0xE4, 0xE4, 0xDE), 12.0, DEFAULT_RADIUS));
    }

    #[test]
    fn both_shipped_themes_float_with_cards_of_their_own() {
        use super::super::theme::Theme;
        for theme in [Theme::dark(), Theme::light()] {
            let chrome = theme.chrome.as_ref().expect("the shipped themes float");
            assert_eq!((chrome.inset, chrome.radius), (10.0, 18.0), "{}", theme.name);
            assert_ne!(chrome.desk, theme.ui.window, "{}: the cards stand on a desk of their own", theme.name);
            assert!(
                theme.with_ui(&chrome.sidebar).ui.current != theme.ui.current,
                "{}: the current row is lime",
                theme.name
            );
        }
    }

    #[test]
    fn out_of_range_and_unknown_keys_are_refused() {
        let text = "[chrome]\ninset = 99\nradius = \"big\"\nshadow = 1\n";
        let (c, problems) = Chrome::apply(None, Rgba::rgb(1, 2, 3), &table(text), text);
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert_eq!((c.desk, c.inset, c.radius), (Rgba::rgb(1, 2, 3), DEFAULT_INSET, DEFAULT_RADIUS));
    }

    #[test]
    fn a_card_takes_ui_colours_and_refuses_anything_else() {
        let text = "[chrome.strip]\nwindow = \"#F7F7F3\"\nshadow = \"#000000\"\ntext = \"dark\"\n";
        let (c, problems) = Chrome::apply(None, Rgba::rgb(0, 0, 0), &table(text), text);
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert_eq!(c.strip, vec![("window".to_string(), Rgba::rgb(0xF7, 0xF7, 0xF3))]);
        assert!(c.sidebar.is_empty());
    }
}
