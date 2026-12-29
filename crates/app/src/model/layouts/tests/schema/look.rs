//! Draft 7 definitions for the root look. References keep a list of colour names in one place.

use crate::model::highlight::Role;
use crate::model::layouts::fields::PLACES;
use crate::model::look::{MAX_LAYERS, MAX_STOPS};
use crate::model::presence::COLOURS;
use crate::model::theme::UI_KEYS;
use serde_json::{Map, Value, json};

pub(super) fn add_to(defs: &mut Map<String, Value>) {
    let names = colour_names();
    let hex = json!({"type":"string","pattern":"^#[0-9A-Fa-f]{6}([0-9A-Fa-f]{2})?$"});
    let literal = json!({"anyOf":[hex, {"const":"none"}, {"enum":names}]});
    let tinted = object(json!({"color":reference("literal"), "opacity":fraction()}), &["color"]);
    let colour = json!({"anyOf":[reference("literal"), tinted]});
    defs.insert("literal".into(), literal);
    defs.insert("colour".into(), variant(colour));
    defs.insert("layer".into(), layer());
    let layers = json!({"type":"array","maxItems":MAX_LAYERS,"items":variant(reference("layer"))});
    defs.insert("background".into(), variant(json!({"anyOf":[reference("layer"),layers]})));
    let pane = object(
        json!({
            "background":reference("background"),
            "program-background":variant(fraction()),
        }),
        &[],
    );
    let theme = json!({"type":"string","maxLength":64,"pattern":r"^[^./\\\u0000][^/\\\u0000]*$"});
    defs.insert(
        "look".into(),
        object(
            json!({
                "theme":variant(theme),
                "colors":assignments(names),
                "background":reference("background"),
                "each-pane":pane,
            }),
            &[],
        ),
    );
}

fn colour_names() -> Vec<String> {
    let mut names = vec!["chrome.desk".to_owned()];
    for table in ["ui", "chrome.sidebar", "chrome.strip"] {
        names.extend(UI_KEYS.iter().map(|key| format!("{table}.{key}")));
    }
    names.extend(Role::ALL.map(|role| format!("syntax.{}", role.key())));
    let theme: toml::Table = include_str!("../../../../../themes/yori-dark.toml").parse().unwrap();
    names.extend(
        theme["look"].as_table().unwrap().iter().filter(|(_, v)| v.is_str()).map(|(key, _)| format!("look.{key}")),
    );
    names
}

fn assignments(names: Vec<String>) -> Value {
    let mut entries: Map<_, _> = names.into_iter().map(|key| (key, reference("colour"))).collect();
    let list = |n| json!({"type":"array","minItems":n,"maxItems":n,"items":reference("colour")});
    for key in ["members.colours", "members.dulled", "members.text"] {
        entries.insert(key.into(), variant(list(COLOURS)));
    }
    entries.insert("look.palette".into(), variant(json!({"anyOf":[list(16),list(256)]})));
    object(Value::Object(entries), &[])
}

fn layer() -> Value {
    let color = object(json!({"color":reference("colour"),"opacity":fraction()}), &["color"]);
    let image = object(
        json!({
            "image":picture_path(),
            "fit":{"enum":["cover","contain","stretch","center","tile"]},
            "at":{"enum":PLACES},
            "scale":{"type":"number","minimum":0.01,"maximum":100},
            "opacity":fraction(),
        }),
        &["image"],
    );
    let stop = object(json!({"at":fraction(), "color":reference("colour")}), &["color"]);
    let stops = json!({"type":"array","minItems":2,"maxItems":MAX_STOPS,"items":stop});
    let required = ["gradient", "stops"];
    let linear = object(
        json!({
            "gradient":{"const":"linear"}, "stops":stops, "opacity":fraction(), "angle":{"type":"number"}
        }),
        &required,
    );
    let radial = object(
        json!({
            "gradient":{"const":"radial"}, "stops":stops, "opacity":fraction(),
            "from":{"type":"array","minItems":2,"maxItems":2,"items":fraction()},
            "radius":{"type":"number","minimum":f64::from(f32::MIN_POSITIVE),"maximum":f64::from(f32::MAX)}
        }),
        &required,
    );
    json!({"anyOf":[reference("literal"), color, image, linear, radial]})
}

fn picture_path() -> Value {
    let plain = r#"[^/\\:<>"|?*\u0000-\u001f\u007f-\u009f\u061c\u200b-\u200f\u2028-\u202e\u2060-\u2069\ufeff]"#;
    let device = r"([Cc][Oo][Nn](([Ii][Nn]|[Oo][Uu][Tt])\$)?|[Pp][Rr][Nn]|[Aa][Uu][Xx]|[Nn][Uu][Ll]|([Cc][Oo][Mm]|[Ll][Pp][Tt])[0-9¹²³])";
    let part = format!(r"(?![.~])(?!{device}\s*([./]|$))(?!{plain}*[. ](?:/|$)){plain}{{1,64}}");
    json!({"type":"string","pattern":format!("^{part}(?:/{part}){{0,3}}$")})
}

fn fraction() -> Value {
    json!({"type":"number","minimum":0,"maximum":1})
}

fn reference(name: &str) -> Value {
    json!({"$ref":format!("#/definitions/{name}")})
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({"type":"object","properties":properties,"required":required,"additionalProperties":false})
}

fn variant(value: Value) -> Value {
    let mut by_scheme = object(json!({"light":value,"dark":value}), &[]);
    by_scheme["minProperties"] = json!(1);
    json!({"anyOf":[value,by_scheme]})
}
