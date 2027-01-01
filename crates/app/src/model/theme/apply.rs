//! Applying a theme file's text over a theme: each table's keys, and the
//! words for what can't apply.

use super::{Look, PaneMetrics, Rgba, Theme};
use crate::language::Theirs;
use crate::language::messages::config;
use crate::model::Problem;
use crate::model::highlight::Role;
use crate::model::presence::COLOURS;

impl Theme {
    /// A validated dotted name, through the same tables as a theme file.
    pub(crate) fn set_layout_value(&mut self, name: &str, mut value: toml::Value) {
        let (table, keys) = name.split_once('.').expect("a qualified theme key");
        for key in keys.rsplit('.') {
            value = toml::Value::Table(toml::Table::from_iter([(key.to_string(), value)]));
        }
        let problems = self.set(table, &value, "");
        debug_assert!(problems.is_empty(), "{name}: {problems:?}");
    }
    /// Apply what `text` sets; refuse what can't apply, keeping the rest.
    pub fn apply(&mut self, text: &str) -> Vec<Problem> {
        let table: toml::Table = match text.parse() {
            Ok(t) => t,
            Err(e) => return vec![Problem::from_toml(text, &e)],
        };
        let mut problems = Vec::new();
        for (key, value) in &table {
            problems.extend(self.set(key, value, text));
        }
        problems.sort_by_key(|p| p.line);
        problems
    }

    /// One top-level key of a theme file: its name, or one of its tables;
    /// anything else is the rest of the theme's ([`Theme::apply_rest`]).
    fn set(&mut self, key: &str, value: &toml::Value, text: &str) -> Vec<Problem> {
        match (key, value) {
            ("name", toml::Value::String(name)) => {
                self.name = name.clone();
                Vec::new()
            }
            ("ui", toml::Value::Table(t)) => self.apply_ui(t, text),
            ("pane", toml::Value::Table(t)) => self.apply_pane(t, text),
            ("look", toml::Value::Table(t)) => self.apply_look(t, text),
            ("syntax", toml::Value::Table(t)) => self.apply_syntax(t, text),
            ("members", toml::Value::Table(t)) => self.apply_members(t, text),
            _ => self.apply_rest(key, value, text),
        }
    }

    /// `[ui]`: the UI's colours.
    fn apply_ui(&mut self, t: &toml::Table, text: &str) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (k, v) in t {
            match self.ui.slot(k) {
                Some(slot) => problems.extend(set_colour(slot, v, text, k)),
                None => problems.push(Problem::at(text, k, config::no_setting(Theirs::code(k)))),
            }
        }
        problems
    }

    /// `[pane]`: the pane metrics, each within its range.
    fn apply_pane(&mut self, t: &toml::Table, text: &str) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (k, v) in t {
            let n = v.as_integer().map(|n| n as f64).or_else(|| v.as_float());
            match (self.pane.slot(k), n) {
                (Some((slot, lo, hi)), Some(n)) if (lo..=hi).contains(&(n as f32)) => *slot = n as f32,
                (Some((_, lo, hi)), _) => problems.push(Problem::at(
                    text,
                    k,
                    config::number_is(Theirs::code(k), Theirs::number(lo), Theirs::number(hi)),
                )),
                (None, _) => problems.push(Problem::at(text, k, config::no_setting(Theirs::code(k)))),
            }
        }
        problems
    }

    /// `[look]`: terminals' default colours and their palette.
    fn apply_look(&mut self, t: &toml::Table, text: &str) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (k, v) in t {
            match (k.as_str(), self.look.slot(k)) {
                (_, Some(slot)) => problems.extend(set_colour(slot, v, text, k)),
                ("palette", None) => problems.extend(self.look.set_palette(v, text, k)),
                _ => problems.push(Problem::at(text, k, config::no_setting(Theirs::code(k)))),
            }
        }
        problems
    }

    /// `[syntax]`: the file viewer's colour for each highlighted role.
    fn apply_syntax(&mut self, t: &toml::Table, text: &str) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (k, v) in t {
            match Role::ALL.iter().position(|r| r.key() == k) {
                Some(i) => problems.extend(set_colour(&mut self.syntax[i], v, text, k)),
                None => problems.push(Problem::at(text, k, config::no_setting(Theirs::code(k)))),
            }
        }
        problems
    }

    /// `[members]`: the member colours, each list one colour a member.
    fn apply_members(&mut self, t: &toml::Table, text: &str) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (k, v) in t {
            let n = COLOURS;
            let colours = colours_of(v).filter(|c| c.len() == n);
            match (k.as_str(), colours) {
                ("colours" | "dulled" | "text", Some(colours)) => self.set_members(k, colours),
                ("colours" | "dulled" | "text", None) => {
                    problems.push(Problem::at(text, k, config::members_are(Theirs::code(k), Theirs::number(n))))
                }
                _ => problems.push(Problem::at(text, k, config::no_setting(Theirs::code(k)))),
            }
        }
        problems
    }

    /// Each member's colour of kind `k` (`colours`, `dulled` or `text`).
    fn set_members(&mut self, k: &str, colours: Vec<Rgba>) {
        for (m, c) in self.members.iter_mut().zip(colours) {
            match k {
                "colours" => m.colour = c,
                "dulled" => m.dulled = c,
                _ => m.text = c,
            }
        }
    }
}

impl PaneMetrics {
    /// Metric `key`, and the range it may be set within.
    fn slot(&mut self, key: &str) -> Option<(&mut f32, f32, f32)> {
        match key {
            "radius" => Some((&mut self.radius, 0.0, super::MAX_SIZE)),
            "gap" => Some((&mut self.gap, 0.0, super::MAX_SIZE)),
            "padding_y" => Some((&mut self.padding_y, 0.0, super::MAX_SIZE)),
            "padding_x" => Some((&mut self.padding_x, 0.0, super::MAX_SIZE)),
            "bar_height" => Some((&mut self.bar_height, 0.0, super::MAX_SIZE)),
            _ => None,
        }
    }
}

impl Look {
    /// Colour `key`; the palette isn't one.
    pub(crate) fn slot(&mut self, key: &str) -> Option<&mut Rgba> {
        match key {
            "foreground" => Some(&mut self.foreground),
            "background" => Some(&mut self.background),
            "cursor" => Some(&mut self.cursor),
            "cursor_text" => Some(&mut self.cursor_text),
            "selection" => Some(&mut self.selection),
            _ => None,
        }
    }

    /// The palette, from 16 or 256 colours; what's wrong with `v` if not.
    fn set_palette(&mut self, v: &toml::Value, text: &str, k: &str) -> Option<Problem> {
        match colours_of(v) {
            Some(c) if c.len() == 16 || c.len() == 256 => {
                self.palette = c;
                None
            }
            _ => Some(Problem::at(text, k, config::palette_is())),
        }
    }
}

/// Set `slot` to the colour `v` names, or say what's wrong with key `k`.
fn set_colour(slot: &mut Rgba, v: &toml::Value, text: &str, k: &str) -> Option<Problem> {
    match v.as_str().and_then(Rgba::parse) {
        Some(colour) => {
            *slot = colour;
            None
        }
        None => Some(Problem::at(text, k, config::colour_is(Theirs::code(k)))),
    }
}

/// A list of colours, if `v` is one and each is a colour.
fn colours_of(v: &toml::Value) -> Option<Vec<Rgba>> {
    v.as_array().map(|a| a.iter().map(|c| c.as_str().and_then(Rgba::parse)).collect::<Option<Vec<_>>>()).unwrap_or(None)
}
