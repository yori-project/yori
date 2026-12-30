//! Draft 7 definitions for a node’s look. References keep a list of colour names in one place.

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
    let fields = box_fields(defs);
    let mut pane = fields.clone();
    pane["focused"] = object(fields.clone(), &[]);
    pane["program-background"] = variant(fraction());
    let sizes = crate::model::theme::SIZES
        .into_iter()
        .map(|k| (k.to_string(), number(0, crate::model::theme::MAX_SIZE as i32)))
        .collect();
    let theme = json!({"type":"string","maxLength":64,"description":"At most 64 UTF-8 bytes. JSON Schema counts characters, so Yori also checks the encoded length.","pattern":r"^[^./\\\u0000][^/\\\u0000]*$"});
    let mut look = fields;
    for role in crate::model::look::fonts::Role::ALL {
        look[role.name()] = font(role);
    }
    look["theme"] = variant(theme);
    look["sizes"] = object(Value::Object(sizes), &[]);
    look["colors"] = assignments(names);
    look["each-pane"] = object(pane, &[]);
    defs.insert("look".into(), object(look, &[]));
}

fn font(role: crate::model::look::fonts::Role) -> Value {
    let (low, high) = role.sizes();
    let mut props = json!({
        "file":picture_path(),"bold":picture_path(),"italic":picture_path(),"bold-italic":picture_path(),
        "family":{"type":"string"},"weight":{"type":"integer","minimum":100,"maximum":900},
        "size":number(low,high),"line-height":{"type":"number","minimum":0.5,"maximum":5}
    });
    if role == crate::model::look::fonts::Role::Terminal {
        props["cell-width"] = json!({"type":"number","minimum":0.25,"maximum":5});
    }
    let mut font = object(props, &[]);
    font["not"] = json!({"required":["family","file"]});
    font["dependencies"] = json!({"bold":["file"],"italic":["file"],"bold-italic":["file"]});
    font
}

fn number(lo: i32, hi: i32) -> Value {
    json!({"type":"number","minimum":lo,"maximum":hi})
}

fn box_fields(defs: &mut Map<String, Value>) -> Value {
    use crate::model::look::boxes::{CORNERS, MAX_SHADOWS};
    let border = object(json!({"width":number(0,200),"color":reference("colour")}), &["width", "color"]);
    let corners = CORNERS.into_iter().map(|k| (k.into(), number(0, 10000))).collect();
    let shadow = object(
        json!({"x":number(-1000,1000),"y":number(-1000,1000),"blur":number(0,400),
        "spread":number(-400,400),"color":reference("colour")}),
        &["color"],
    );
    defs.insert("shadow".into(), shadow);
    json!({"background":reference("background"),"border":border,
      "corners":{"anyOf":[number(0,10000),object(Value::Object(corners),&[])]},
      "shadow":{"anyOf":[{"const":"none"},reference("shadow"),{"type":"array","maxItems":MAX_SHADOWS,"items":reference("shadow")}]},
      "blur-behind":number(0,200)})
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
            "image":picture_path(),"blur":fraction(),
            "plays":{"enum":["always","focused","never"],"default":"always"},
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
