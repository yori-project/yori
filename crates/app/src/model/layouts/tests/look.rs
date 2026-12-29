use super::*;

fn layout(look: &str) -> Result<Layout, Mistake> {
    read(&file(&format!(r#"{{"type":"panes","look":{look}}}"#)))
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
    let look = r#"{"background":[{"image":"one","fit":"zoom","glow":0},{"pattern":"curves"},{"gradient":"conic"}],"sizes":{}}"#;
    let parsed = layout(look).unwrap();
    assert_eq!(parsed.notices.len(), 5, "{parsed:?}");
    assert_eq!(parsed.more_notices, 0);
    let nested = read(&file(r#"{"type":"row","children":[{"type":"panes","look":false}]}"#)).unwrap();
    assert_eq!(nested.notices.len(), 1);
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
