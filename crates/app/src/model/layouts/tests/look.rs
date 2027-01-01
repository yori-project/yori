use super::*;

fn layout(look: &str) -> Result<Layout, Mistake> {
    read(&file(&format!(r#"{{"type":"panes","look":{look}}}"#)))
}

#[test]
fn glass_light_panes_stay_in_the_guides_opacity_range() {
    let (_, text) = shipped("glass").unwrap();
    let look = read(text).unwrap().root.look.unwrap();
    let Some([crate::model::look::Paint::Color(color)]) = look.light.panes.as_deref() else {
        panic!("expected a single pane colour");
    };
    assert!((0.35..=0.50).contains(&color.opacity), "{color:?}");
}

#[test]
fn both_lights_of_a_windows_look_are_checked() {
    let look = r##"{"background":{"dark":{"gradient":"linear","stops":[{"color":"#808080"},{"color":"none"}]},"light":{"image":"images/day.png"}},"each-pane":{"background":{"color":"ui.pane","opacity":0.75},"program-background":0.6}}"##;
    assert_eq!(layout(look).unwrap().notices, []);
    for bad in [
        r##"{"background":"#12345"}"##,
        r#"{"background":{"light":{"image":"../out"}}}"#,
        r#"{"background":{"image":"one","gradient":"linear"}}"#,
        r#"{"background":{"image":"one","scale":0}}"#,
        r#"{"each-pane":{"program-background":1.01}}"#,
        r#"{"background":{"gradient":"radial","stops":[]}}"#,
        r#"{"background":{"gradient":"linear","stops":[{"color":"none","at":1},{"color":"none","at":0}]}}"#,
    ] {
        assert!(layout(bad).is_err(), "{bad}");
    }
}

#[test]
fn future_fields_kinds_and_words_are_local_notices() {
    let look = r#"{"background":[{"image":"one","fit":"zoom","glow":0},{"pattern":"curves"},{"gradient":"conic"}],"future-font":{}}"#;
    let parsed = layout(look).unwrap();
    assert_eq!(parsed.notices.len(), 5, "{parsed:?}");
    assert_eq!(parsed.more_notices, 0);
    let nested = read(&file(r#"{"type":"row","children":[{"type":"panes","look":false}]}"#)).unwrap_err();
    assert_eq!(nested.at.unwrap().path, "root.children[0].look");
}

#[test]
fn s251_layers_stops_and_files_have_independent_limits() {
    let stops = |n| vec![r#"{"color":"none"}"#; n].join(",");
    let pictures = |n| (0..n).map(|i| format!(r#"{{"image":"{i}"}}"#)).collect::<Vec<_>>().join(",");
    for n in [64, 65] {
        let layers = format!(r#"{{"background":[{}]}}"#, stops(n));
        let gradient = format!(r#"{{"background":{{"gradient":"linear","stops":[{}]}}}}"#, stops(n));
        let files = format!(r#"{{"background":[{}],"each-pane":{{"background":{{"image":"0"}}}}}}"#, pictures(64));
        let other = files.replace(r#""image":"0"}}}"#, &format!(r#""image":"{}"}}}}}}"#, n - 1));
        for input in [layers, gradient, other] {
            assert_eq!(layout(&input).is_ok(), n == 64, "{input}");
        }
    }
}

#[test]
fn the_root_theme_and_its_colours_are_checked_in_both_lights() {
    let good = r##"{"theme":{"light":"light","dark":"dark"},"colors":{"ui.accent":"#ffbb00","look.cursor":"ui.accent","chrome.sidebar.current":{"color":"ui.current","opacity":0.5}}}"##;
    assert!(layout(good).unwrap().notices.is_empty());
    for bad in [
        r#"{"theme":3}"#,
        r#"{"colors":{"look.palette":[]}}"#,
        r#"{"colors":{"ui.text":"ui.accent","ui.accent":{"light":"ui.text"}}}"#,
    ] {
        assert!(layout(bad).is_err(), "{bad}");
    }
}

use crate::model::theme::{Rgba, Scheme, Theme};

fn changed(colors: &str, mut theme: Theme) -> Theme {
    let file = layout(&format!(r#"{{"colors":{{{colors}}}}}"#)).unwrap();
    assert_eq!(file.notices, []);
    let incoming = theme.clone();
    file.root.look.unwrap().in_scheme(theme.scheme()).colors.apply(&mut theme, incoming);
    theme
}

#[test]
fn names_follow_final_values_and_self_gets_the_incoming_value() {
    for order in [
        r##""ui.text":"ui.accent","ui.accent":{"dark":"#121212","light":"#343434"}"##,
        r##""ui.accent":{"dark":"#121212","light":"#343434"},"ui.text":"ui.accent""##,
    ] {
        for before in [Theme::dark(), Theme::light()] {
            let v = match before.scheme() {
                Scheme::Dark => 18,
                Scheme::Light => 52,
            };
            let after = changed(order, before);
            assert_eq!(after.ui.text, Rgba::rgb(v, v, v));
        }
    }
    let before = Theme::dark();
    let after = changed(r#""ui.text":{"color":"ui.text","opacity":0.5},"look.background":"ui.text""#, before.clone());
    assert_eq!(after.ui.text, before.ui.text.with_alpha(0.5));
    assert_eq!(after.look.background, before.ui.text);
    assert!(layout(r#"{"colors":{"ui.current":"chrome.strip.current"}}"#).is_err());
}

#[test]
fn the_four_levels_of_card_colours() {
    use crate::model::look::colours::named;
    let mut theme = Theme::dark();
    theme.apply("[ui]\ncurrent='#111111'\n[chrome.sidebar]\ncurrent='#222222'\n[chrome.strip]\ncurrent='#333333'");
    let cards = |theme: &mut Theme, expected: [u8; 3]| {
        for (key, v) in ["ui.current", "chrome.sidebar.current", "chrome.strip.current"].into_iter().zip(expected) {
            assert_eq!(named(theme, key), Some(Rgba::rgb(v, v, v)), "{key}");
        }
    };
    cards(&mut theme, [17, 34, 51]);
    let mut ui = changed(r##""ui.current":"#444444","ui.text":"chrome.strip.current""##, theme.clone());
    cards(&mut ui, [68; 3]);
    assert_eq!(ui.ui.current, ui.ui.text);
    let mut both = changed(
        r##""chrome.sidebar.current":"#555555","ui.current":"#444444","chrome.strip.current":"#666666""##,
        theme,
    );
    cards(&mut both, [68, 85, 102]);
}

#[test]
fn all_shipped_theme_colours_through_both_readers() {
    fn collect(table: &toml::Table, prefix: &str, out: &mut Vec<String>) {
        for (k, v) in table {
            let name = format!("{prefix}{k}");
            match v {
                toml::Value::Table(t) => collect(t, &format!("{name}."), out),
                toml::Value::String(_) | toml::Value::Array(_) if name != "name" => {
                    out.push(format!(r#""{name}":{}"#, serde_json::to_string(v).unwrap()))
                }
                _ => {}
            }
        }
    }
    for source in
        [include_str!("../../../../themes/yori-dark.toml"), include_str!("../../../../themes/yori-light.toml")]
    {
        let mut keys = Vec::new();
        collect(&source.parse().unwrap(), "", &mut keys);
        let mut base = Theme::dark();
        base.chrome = None;
        let mut expected = base.clone();
        assert!(expected.apply(source).is_empty());
        base.name = expected.name.clone();
        base.pane = expected.pane;
        let actual = changed(&keys.join(","), base);
        assert_eq!(expected, actual);
    }
}

#[test]
fn a_future_palette_name_never_hides_a_malformed_entry() {
    let mut colors = vec!["none"; 16];
    colors[0] = "future";
    colors[1] = "#oops";
    for _ in 0..2 {
        let look = serde_json::json!({"colors":{"look.palette":colors}});
        assert!(layout(&look.to_string()).is_err());
        colors.reverse();
    }
}

#[test]
fn a_known_option_alone_is_not_a_future_layer_and_errors_name_the_field() {
    assert!(layout(r#"{"background":{"opacity":1}}"#).is_err());
    assert!(layout(r#"{"background":{"pattern":"dots","opacity":1}}"#).is_ok());
    let error = layout(r#"{"each-pane":{"background":[{"light":{"image":"test","scale":0}}]}}"#).unwrap_err();
    assert_eq!(error.at.unwrap().path, "root.look.each-pane.background[0].light.scale");
}

#[test]
fn three_levels_and_a_float_resolve_in_the_panes_light() {
    use crate::model::look::Paint;
    let layout = read(&file(
        r##"{"type":"row","look":{"colors":{"ui.accent":"#112233","ui.text":"#334455"},
       "each-pane":{"background":{"light":"ui.accent","dark":"ui.text"},"program-background":0.25}},
       "children":[{"type":"stack","look":{"colors":{"ui.accent":"#556677"},"background":"#222222"},
       "children":[{"type":"panes","look":{"colors":{"ui.text":"#445566"}}}],
       "floats":[{"type":"terminal","width":300,"height":200,"look":{"theme":"light"}}]}]}"##,
    ))
    .unwrap();
    assert!(layout.notices.is_empty());
    let nodes = layout.resolve_looks(&Theme::dark(), |_| Theme::light());
    let panes = &nodes[&NodeId::from("panes")];
    assert_eq!(panes.theme.ui.accent, Rgba::rgb(85, 102, 119));
    assert_eq!(panes.theme.ui.text, Rgba::rgb(68, 85, 102));
    assert!(panes.backgrounds.root.is_none() && panes.over_background);
    assert_eq!(*panes.backgrounds.panes.as_ref().unwrap()[0], Paint::Color(panes.theme.ui.text));
    let float = &nodes[&NodeId::from("terminal")];
    assert_eq!(float.theme, Theme::light());
    assert_eq!(float.backgrounds.program, 0.25);
    assert_eq!(*float.backgrounds.panes.as_ref().unwrap()[0], Paint::Color(Theme::light().ui.accent));
}

#[test]
fn sizes_stop_at_a_theme() {
    let layout = read(&file(
        r#"{"type":"column","look":{"sizes":{"pane.padding_x":84,"pane.gap":72,"chrome.inset":36}},
        "children":[{"type":"panes","look":{"theme":"light","sizes":{"pane.gap":64,"chrome.radius":67}}}]}"#,
    ))
    .unwrap();
    let nodes = layout.resolve_looks(&Theme::dark(), |_| Theme::light());
    let mut expected = Theme::light();
    assert!(expected.apply("[pane]\ngap=64\n[chrome]\nradius=67").is_empty());
    assert_eq!(nodes[&NodeId::from("panes")].theme, expected);
}

#[test]
fn regional_references() {
    for block in ["machines", "tabs"] {
        let layout =
            read(&file(&format!(r#"{{"type":"{block}","look":{{"colors":{{"ui.text":"ui.current"}}}}}}"#))).unwrap();
        let mut theme = Theme::dark();
        theme.apply("[chrome.sidebar]\ncurrent='#222222'\n[chrome.strip]\ncurrent='#333333'");
        let nodes = layout.resolve_looks(&theme, |_| unreachable!());
        let node = &nodes[&NodeId::from(block)];
        let expected = if block == "machines" { 34 } else { 51 };
        assert_eq!(node.theme.ui.text, Rgba::rgb(expected, expected, expected));
    }
}

#[test]
fn picture_variants_count_towards_the_limit() {
    let layers = (0..64).map(|i| serde_json::json!({"image":"same","blur":i as f32 / 100.})).collect::<Vec<_>>();
    let value = serde_json::json!({"background":layers,"each-pane":{"background":{"image":"same","blur":0.64}}});
    assert!(layout(&value.to_string()).is_err());
}

#[test]
fn signed_zero_is_one_picture() {
    use crate::model::look::Source;
    assert_eq!(Source::new("same".into(), 0.), Source::new("same".into(), -0.));
}

#[test]
fn font_fields_and_limits() {
    for bad in [
        r#"{"ui-font":{"cell-width":1}}"#,
        r#"{"ui-font":{"size":25}}"#,
        r#"{"heading-font":{"size":8}}"#,
        r#"{"terminal-font":{"size":73}}"#,
        r#"{"terminal-font":{"file":"../bad.ttf"}}"#,
        r#"{"terminal-font":{"family":"a","file":"x.ttf"}}"#,
        r#"{"terminal-font":{"bold":"b.ttf"}}"#,
        r#"{"terminal-font":{"line-height":0.49}}"#,
        r#"{"terminal-font":{"weight":99}}"#,
        r#"{"terminal-font":{"cell-width":5.1}}"#,
    ] {
        assert!(layout(bad).is_err(), "{bad}");
    }
    for (key, limit) in [("family", 8), ("file", 16)] {
        let nodes = (0..=limit)
            .map(|i| format!(r#"{{"type":"panes","look":{{"ui-font":{{"{key}":"{i}.ttf"}}}}}}"#))
            .collect::<Vec<_>>();
        let parse = |n: usize| read(&file(&format!(r#"{{"type":"row","children":[{}]}}"#, nodes[..n].join(","))));
        assert!(parse(limit).is_ok());
        assert!(parse(limit + 1).is_err());
    }
}

#[test]
fn image_playback_words_are_forward_compatible_but_types_are_checked() {
    for word in ["always", "focused", "never"] {
        let text = format!(r#"{{"background":{{"image":"sky","plays":"{word}"}}}}"#);
        assert!(layout(&text).unwrap().notices.is_empty());
    }
    assert_eq!(layout(r#"{"background":{"image":"sky","plays":"later"}}"#).unwrap().notices.len(), 1);
    assert!(layout(r#"{"background":{"image":"sky","plays":false}}"#).is_err());
}
