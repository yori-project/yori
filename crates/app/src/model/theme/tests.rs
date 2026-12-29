//! Tests of themes: the shipped ones, what a theme file sets, and colours.

use super::*;
use crate::model::member_colour::{INITIALS_CONTRAST, contrast};

#[test]
fn yori_darks_look_sets_every_default_colour_and_the_full_palette() {
    let colors = Theme::dark().look.default_colors();
    assert_eq!(colors.background, Some(yori_vt::Rgb::new(0x1B, 0x1C, 0x1F)), "the panes' layer");
    assert_eq!(colors.cursor, Some(yori_vt::Rgb::new(0xD7, 0xF2, 0x5A)), "the lime");
    let palette = colors.palette.expect("Yori Dark has a palette");
    assert_eq!(palette[2], yori_vt::Rgb::new(0x4C, 0xC3, 0x8A), "green is Yori Dark's info green");
    assert_eq!(palette[16], yori_vt::Rgb::new(0, 0, 0));
    assert_eq!(palette[21], yori_vt::Rgb::new(0, 0, 255));
    assert_eq!(palette[196], yori_vt::Rgb::new(255, 0, 0));
    assert_eq!(palette[255], yori_vt::Rgb::new(238, 238, 238));
}

#[test]
fn yori_dark_is_the_designs_and_parses_cleanly() {
    let mut theme = Theme::empty();
    assert_eq!(theme.apply(DARK), vec![]);
    assert_eq!(theme.name, "Yori Dark");
    assert_eq!(theme.ui.window, Rgba::rgb(0x16, 0x17, 0x19), "the chrome's cards");
    assert_eq!(
        theme.ui.focus,
        theme.ui.accent.with_alpha(0xCC as f32 / 255.0),
        "the focused pane's ring: the accent at 80%"
    );
    assert_eq!(theme.pane.radius, 14.0);
    assert_eq!(theme.pane.gap, 10.0, "the cards' one gap");
    assert_eq!(theme.pane.bar_height, 40.0);
    assert_eq!((theme.pane.padding_y, theme.pane.padding_x), (10.0, 14.0));
}

#[test]
fn yori_light_sets_every_value_and_parses_cleanly() {
    let mut theme = Theme::empty();
    assert_eq!(theme.apply(LIGHT), vec![]);
    assert_eq!(theme.name, "Yori Light");
    assert_eq!(theme.look.palette.len(), 16);
    assert_eq!(theme.pane, Theme::dark().pane, "the same metrics");
    assert_eq!(
        theme.ui.focus,
        Rgba::rgb(0x7F, 0x9A, 0x10),
        "the focused pane's ring: the lime's olive, which reads on white"
    );
    // Every colour set: none left as the empty theme's.
    let empty = Theme::empty();
    let mut unset = Vec::new();
    for key in UI_KEYS {
        let (mut a, mut b) = (theme.ui.clone(), empty.ui.clone());
        if a.slot(key).copied() == b.slot(key).copied() {
            unset.push(*key);
        }
    }
    assert!(unset.is_empty(), "{unset:?}");
    assert_eq!(theme.scheme(), Scheme::Light);
    assert_eq!(Theme::dark().scheme(), Scheme::Dark);
}

#[test]
fn both_themes_set_eight_member_colours_none_alike_and_never_the_accent() {
    for theme in [Theme::dark(), Theme::light()] {
        let colours: std::collections::BTreeSet<String> = theme.members.iter().map(|m| m.colour.to_hex()).collect();
        assert_eq!(colours.len(), super::super::presence::COLOURS, "{}", theme.name);
        for m in &theme.members {
            assert_ne!(m.colour, theme.ui.accent, "{}: a member colour is the accent", theme.name);
            assert!(m.colour.a == 255 && m.dulled.a == 255 && m.text.a == 255, "{}: {m:?}", theme.name);
            assert_ne!(m.dulled, Rgba::default());
        }
    }
    // The boards' three first; each dulled one darker than its colour
    // but brighter than the board's (`#4A7BAA` for `#5AA9FF`: the
    // owner asked for them brightened).
    let dark = Theme::dark();
    let first: Vec<String> = dark.members[..3].iter().map(|m| m.colour.to_hex()).collect();
    assert_eq!(first, ["#5AA9FF", "#4CC38A", "#C9A0FF"]);
    let sum = |c: Rgba| u32::from(c.r) + u32::from(c.g) + u32::from(c.b);
    for (m, board) in dark.members.iter().zip(["#4A7BAA", "#4C8A6C", "#8E78B0"]) {
        assert!(sum(m.dulled) < sum(m.colour) && sum(m.dulled) > sum(Rgba::parse(board).unwrap()), "{m:?}");
    }
    // Every avatar's initials reach 4.5:1 on it, full and dulled, in
    // both themes.
    for theme in [Theme::dark(), Theme::light()] {
        for (i, m) in theme.members.iter().enumerate() {
            let t = theme.initials(i);
            let least = contrast(t, m.colour).min(contrast(t, m.dulled));
            assert!(least >= INITIALS_CONTRAST, "{}: {m:?} with {t:?}: {least:.2}", theme.name);
        }
    }
    // Yori Light's white initials gave way to its dark text.
    let light = Theme::light();
    assert!((0..8).all(|i| light.initials(i) == light.ui.text));
    assert!((0..8).all(|i| Theme::dark().initials(i) == Theme::dark().members[i].text));
    // A theme sets all eight of a kind, or none.
    let (_, problems) = Theme::from_file("[members]\ncolours = [\"#000000\"]\nsparkle = 1\n");
    assert_eq!(problems.len(), 2, "{problems:?}");
}

#[test]
fn yori_dark_sets_every_ui_colour() {
    let (theme, empty) = (Theme::dark(), Theme::empty());
    for key in UI_KEYS {
        let (mut a, mut b) = (theme.ui.clone(), empty.ui.clone());
        assert_ne!(a.slot(key).copied(), b.slot(key).copied(), "{key}");
    }
}

#[test]
fn a_users_theme_changes_what_it_sets_and_reports_the_rest() {
    let text = "name = \"Mine\"\n[ui]\naccent = \"#5AA9FF\"\nwindow = \"blue\"\nsparkle = \"#000000\"\n[pane]\ngap = 8\nradius = 10001\n";
    let (theme, problems) = Theme::from_file(text);
    assert_eq!(theme.name, "Mine");
    assert_eq!(theme.ui.accent, Rgba::rgb(0x5A, 0xA9, 0xFF));
    assert_eq!(theme.ui.window, Theme::dark().ui.window);
    assert_eq!(theme.pane.gap, 8.0);
    assert_eq!(theme.pane.radius, Theme::dark().pane.radius, "10001 is refused: Yori Dark's stays");
    let lines: Vec<Option<usize>> = problems.iter().map(|p| p.line).collect();
    assert_eq!(lines, vec![Some(4), Some(5), Some(8)], "{problems:?}");
}

#[test]
fn colours_read_and_write_back() {
    assert_eq!(Rgba::parse("#1a1e25"), Some(Rgba::rgb(0x1A, 0x1E, 0x25)));
    assert_eq!(Rgba::parse("#F2A93B33").map(Rgba::to_hex).as_deref(), Some("#F2A93B33"));
    assert_eq!(Rgba::parse("1A1E25"), None);
    assert_eq!(Rgba::parse("#12345"), None);
    assert_eq!(Rgba::parse("#ééé"), None);
}

/// The words of each problem `text` has, applied over Yori Dark.
fn problems_of(text: &str) -> Vec<String> {
    Theme::from_file(text).1.into_iter().map(|p| p.message.in_english()).collect()
}

/// A colour as a theme file writes it, and as it is read.
const COLOUR: &str = "\"#123456\"";
const READ: Rgba = Rgba::rgb(0x12, 0x34, 0x56);

// Every key of every table a theme file has but `[ui]` (its keys are
// [`UI_KEYS`]) and `[chrome]`: what each takes, and the exact words of what
// each refuses.

#[test]
fn a_themes_name_and_ui_colours_are_read_or_refused_in_their_own_words() {
    let (theme, none) = Theme::from_file(&format!("name = \"Mine\"\n[ui]\naccent = {COLOUR}\n"));
    assert_eq!((theme.name.as_str(), theme.ui.accent, none), ("Mine", READ, vec![]));
    assert_eq!(problems_of("[ui]\naccent = \"blue\"\n"), ["`accent` should be a colour like \"#1A1E25\""]);
    assert_eq!(problems_of("[ui]\nsparkle = \"#000000\"\n"), ["no setting called `sparkle`"]);
}

#[test]
fn every_pane_metric_takes_its_range_and_refuses_in_its_own_words() {
    let pane = [
        ("radius", 0.0, super::MAX_SIZE),
        ("gap", 0.0, super::MAX_SIZE),
        ("padding_y", 0.0, super::MAX_SIZE),
        ("padding_x", 0.0, super::MAX_SIZE),
        ("bar_height", 0.0, super::MAX_SIZE),
    ];
    for (key, lo, hi) in pane {
        let metric = |t: &Theme| match key {
            "radius" => t.pane.radius,
            "gap" => t.pane.gap,
            "padding_y" => t.pane.padding_y,
            "padding_x" => t.pane.padding_x,
            _ => t.pane.bar_height,
        };
        for n in [lo, hi, (lo + hi) / 2.0] {
            let (theme, none) = Theme::from_file(&format!("[pane]\n{key} = {n:?}\n"));
            assert_eq!((metric(&theme), none), (n, vec![]), "{key} = {n}");
        }
        let (theme, none) = Theme::from_file(&format!("[pane]\n{key} = {}\n", hi as i64));
        assert_eq!((metric(&theme), none), (hi, vec![]), "{key} = {hi} as an integer");
        let why = format!("`{key}` should be a number from {lo} to {hi}");
        for bad in [format!("{:?}", lo - 0.5), format!("{:?}", hi + 0.5), "\"wide\"".into()] {
            assert_eq!(problems_of(&format!("[pane]\n{key} = {bad}\n")), std::slice::from_ref(&why), "{key} = {bad}");
        }
    }
    assert_eq!(problems_of("[pane]\nmargin = 1\n"), ["no setting called `margin`"]);
}

#[test]
fn every_look_key_takes_its_colours_and_refuses_in_its_own_words() {
    for key in ["foreground", "background", "cursor", "cursor_text", "selection"] {
        let look = Theme::from_file(&format!("[look]\n{key} = {COLOUR}\n")).0.look;
        let set = match key {
            "foreground" => look.foreground,
            "background" => look.background,
            "cursor" => look.cursor,
            "cursor_text" => look.cursor_text,
            _ => look.selection,
        };
        assert_eq!(set, READ, "{key}");
        let why = format!("`{key}` should be a colour like \"#1A1E25\"");
        assert_eq!(problems_of(&format!("[look]\n{key} = 7\n")), [why], "{key}");
    }
    for n in [16, 256] {
        let palette = vec![COLOUR; n].join(", ");
        let (theme, none) = Theme::from_file(&format!("[look]\npalette = [{palette}]\n"));
        assert_eq!((theme.look.palette, none), (vec![READ; n], vec![]), "{n} colours");
    }
    for bad in ["[\"#123456\"]", "\"#123456\"", "[\"#123456\", 1]"] {
        assert_eq!(problems_of(&format!("[look]\npalette = {bad}\n")), ["`palette` should be 16 (or 256) colours"]);
    }
    assert_eq!(problems_of("[look]\nbold = \"#000000\"\n"), ["no setting called `bold`"]);
}

#[test]
fn every_syntax_colour_is_read_or_refused_in_its_own_words() {
    for (i, role) in crate::model::highlight::Role::ALL.iter().enumerate() {
        let key = role.key();
        assert_eq!(Theme::from_file(&format!("[syntax]\n{key} = {COLOUR}\n")).0.syntax[i], READ, "{key}");
        let why = format!("`{key}` should be a colour like \"#1A1E25\"");
        assert_eq!(problems_of(&format!("[syntax]\n{key} = \"red\"\n")), [why], "{key}");
    }
    assert_eq!(problems_of("[syntax]\nsparkle = \"#000000\"\n"), ["no setting called `sparkle`"]);
}

#[test]
fn every_member_list_takes_eight_colours_and_refuses_in_its_own_words() {
    let eight = [COLOUR; crate::model::presence::COLOURS].join(", ");
    for key in ["colours", "dulled", "text"] {
        let members = Theme::from_file(&format!("[members]\n{key} = [{eight}]\n")).0.members;
        for m in members {
            let set = match key {
                "colours" => m.colour,
                "dulled" => m.dulled,
                _ => m.text,
            };
            assert_eq!(set, READ, "{key}");
        }
        let why = format!("`{key}` should be 8 colours");
        assert_eq!(problems_of(&format!("[members]\n{key} = [{COLOUR}]\n")), [why], "{key}");
    }
    assert_eq!(problems_of(&format!("[members]\nglow = [{eight}]\n")), ["no setting called `glow`"]);
}

#[test]
fn a_key_of_another_shape_or_another_key_is_the_rest_of_the_themes_to_read() {
    for text in
        ["name = 1\n", "ui = 1\n", "pane = 1\n", "look = 1\n", "syntax = 1\n", "members = 1\n", "[other]\nx = 1\n"]
    {
        let table: toml::Table = text.parse().expect("TOML");
        let (key, value) = table.iter().next().expect("a key");
        let rest: Vec<String> =
            Theme::dark().apply_rest(key, value, text).into_iter().map(|p| p.message.in_english()).collect();
        assert_eq!(problems_of(text), rest, "{text}");
    }
}
