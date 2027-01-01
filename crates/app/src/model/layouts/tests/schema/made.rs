//! The schema, from what the reader goes by. A field's meaning is said here
//! for editors to show; its limits and words are `fields`'s.

use super::super::super::fields::{
    ACROSS, DOWN, LISTS, LONGEST_ID, MOST_PIXELS, MOST_PRIORITY, MOST_WEIGHT, PLACES, SHOWS, SMALLEST, SWITCHERS,
};
use super::super::super::read::{BLOCKS, MOST_NARROW};
use crate::model::blocks::{Block, LayoutPiece, pieces};
use serde_json::{Map, Value, json};

/// A node's name.
fn id_pattern() -> String {
    format!("^[a-z0-9_-]{{1,{LONGEST_ID}}}$")
}

/// What a node is in.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Site {
    Window,
    Row,
    Column,
    Stack,
    Over,
}

impl Site {
    pub(super) const ALL: [Site; 5] = [Site::Window, Site::Row, Site::Column, Site::Stack, Site::Over];

    fn name(self) -> &'static str {
        match self {
            Site::Window => "root",
            Site::Row => "node-in-row",
            Site::Column => "node-in-column",
            Site::Stack => "node-in-stack",
            Site::Over => "floating-node",
        }
    }

    fn reference(self) -> Value {
        json!({ "$ref": format!("#/definitions/{}", self.name()) })
    }

    fn is_along(self) -> bool {
        matches!(self, Site::Row | Site::Column)
    }
}

pub(super) fn schema() -> Value {
    let mut defs = lengths();
    use crate::model::layouts::window::{BAR, BEHIND, FALLBACK};
    super::look::add_to(&mut defs);
    piece_definitions(&mut defs);
    for site in Site::ALL {
        defs.insert(site.name().into(), node(site));
    }
    json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "title": "A layout of Yori's window",
        "description": "What is in a window and where: a tree of rows, columns, stacks and blocks. The guide beside this file has an example of each field.",
        "type": "object",
        "required": ["format", "root"],
        "additionalProperties": false,
        "properties": {
            "$schema": said("This schema, for editors. Yori never opens it.", json!({ "type": "string" })),
            "format": said("The format of this file: 1.", json!({ "const": 1 })),
            "note": note(),
            "root": Site::Window.reference(),
            "window": { "type":"object", "additionalProperties":false, "properties":{
                "behind": said("What shows through the background. Leave out for a solid window.", one_of(&BEHIND.map(|p|p.0))),
                "if-no-blur": said("When blur is unavailable. Defaults to see-through.", one_of(&FALLBACK.map(|p|p.0))),
                "title-bar": said("The system title bar or window buttons.", one_of(&BAR.map(|p|p.0)))
            }},
        },
        "definitions": defs,
    })
}

/// `schema`, with `description` for editors to show.
fn said(description: &str, mut schema: Value) -> Value {
    schema["description"] = json!(description);
    schema
}

fn note() -> Value {
    said("For people: Yori passes over it.", json!({ "type": "string" }))
}

fn one_of(words: &[&str]) -> Value {
    json!({ "enum": words })
}

fn object_of(field: &str, value: Value) -> Value {
    json!({ "type": "object", "required": [field], "additionalProperties": false, "properties": { field: value } })
}

/// The values fields share, by name.
fn lengths() -> Map<String, Value> {
    let pixels = json!({ "type": "number", "minimum": 0, "maximum": MOST_PIXELS });
    let share = json!({ "type": "number", "minimum": SMALLEST, "maximum": 1 });
    let wide = json!({ "type": "number", "minimum": SMALLEST, "maximum": MOST_PIXELS });
    let rest = object_of("rest", json!({ "type": "number", "minimum": SMALLEST, "maximum": MOST_WEIGHT }));
    let size = json!([{ "$ref": "#/definitions/pixels" }, { "const": "rest" }, rest]);
    let mut by_rows = size.as_array().unwrap().clone();
    by_rows.push(object_of("content", json!({ "$ref": "#/definitions/share" })));
    let distance = json!({ "$ref": "#/definitions/distance" });
    let sides = json!({ "left": distance, "top": distance, "right": distance, "bottom": distance });
    let defs = json!({
        "pixels": pixels,
        "share": share,
        "width": wide,
        "distance": { "anyOf": [{ "$ref": "#/definitions/pixels" }, { "enum": ["gap", "inset"] }] },
        "size": { "anyOf": size },
        "size-by-rows": { "anyOf": by_rows },
        "bound": { "anyOf": [{ "$ref": "#/definitions/pixels" }, object_of("inside", json!({ "$ref": "#/definitions/pixels" }))] },
        "extent": { "anyOf": [{ "$ref": "#/definitions/width" }, object_of("share", json!({ "$ref": "#/definitions/share" }))] },
        "padding": { "anyOf": [distance, { "type": "object", "additionalProperties": false, "properties": sides }] },
    });
    let Value::Object(defs) = defs else { unreachable!("an object") };
    defs
}

fn shared(name: &str, description: &str) -> Value {
    // Beside a `$ref`, draft 7 passes over everything else.
    json!({ "description": description, "allOf": [{ "$ref": format!("#/definitions/{name}") }] })
}

/// A node in `site`.
fn node(site: Site) -> Value {
    let mut fields = everywhere(site);
    fields.extend(by_type());
    fields.insert("look".into(), shared("look", "The look of this node and its panes."));
    let mut required = vec!["type"];
    if site.is_along() {
        fields.extend(along(site));
    }
    if site == Site::Stack {
        fields.insert("min".into(), shared("bound", MIN));
    }
    if site == Site::Over {
        fields.extend(over());
        required.extend(["width", "height"]);
    }
    let mut rules = rules_by_type();
    if site == Site::Column {
        rules.push(json!({
            "if": of_type(&["machines", "files", "agents", "account"]),
            "then": narrow_sizes("size-by-rows"),
            "else": narrow_sizes("size"),
        }));
    }
    json!({ "type": "object", "required": required, "additionalProperties": false, "properties": fields, "allOf": rules })
}

const MIN: &str =
    "It gets no shorter than this, padding included: pixels, or {\"inside\": pixels} without the padding.";

fn object(fields: Value) -> Map<String, Value> {
    let Value::Object(fields) = fields else { unreachable!("an object") };
    fields
}

/// The fields of any node in `site`.
fn everywhere(site: Site) -> Map<String, Value> {
    let kinds: Vec<&str> = ["row", "column", "stack"].into_iter().chain(BLOCKS.map(|block| block.as_str())).collect();
    object(json!({
        "type": said("A row, a column, a stack that shows one of its children, or a block.", one_of(&kinds)),
        "id": said("Its name, once in the file. What a person drags and folds is kept by it.", json!({ "type": "string", "pattern": id_pattern() })),
        "note": note(),
        "padding": shared("padding", "Kept free inside its edges: pixels, \"gap\", \"inset\", or one each for left, top, right and bottom."),
        "hidden": said("It isn't shown.", json!({ "type": "boolean" })),
        "narrow": said("What it is instead in a window narrower than `below`: the smallest `below` that holds has the say.", narrow(site)),
        "floats": said("Nodes over this one.", json!({ "type": "array", "items": Site::Over.reference() })),
    }))
}

fn narrow(site: Site) -> Value {
    let mut fields = object(json!({
        "below": shared("width", "The width of the window, in pixels."),
        "hidden": { "type": "boolean" },
    }));
    if site.is_along() {
        fields.insert(
            "size".into(),
            if site == Site::Row { json!({ "$ref": "#/definitions/size" }) } else { json!(true) },
        );
        fields.insert("folded".into(), json!({ "type": "boolean" }));
    }
    if site == Site::Over {
        fields.insert("width".into(), json!({ "$ref": "#/definitions/extent" }));
        fields.insert("height".into(), json!({ "$ref": "#/definitions/extent" }));
    }
    let entry = json!({ "type": "object", "required": ["below"], "additionalProperties": false, "properties": fields });
    json!({ "type": "array", "maxItems": MOST_NARROW, "items": entry })
}

/// The sizes of a node of a column, and of what it is in narrow windows.
fn narrow_sizes(size: &str) -> Value {
    let size = json!({ "$ref": format!("#/definitions/{size}") });
    json!({ "properties": { "size": size, "narrow": { "items": { "properties": { "size": size } } } } })
}

/// The fields of a node beside others in a row or a column.
fn along(site: Site) -> Map<String, Value> {
    let edges = if site == Site::Row { ACROSS } else { DOWN };
    let size = "How long it is along the row or column: pixels, \"rest\", {\"rest\": weight}, or for a list in a column {\"content\": share}.";
    let cover = object_of("cover", json!({ "$ref": "#/definitions/pixels" }));
    object(json!({
        "size": if site == Site::Row { shared("size", size) } else { json!({ "description": size }) },
        "min": shared("bound", MIN),
        "max": shared("bound", "It gets no longer than this: as `min`."),
        "gap": shared("distance", "Between it and the node before it. The first has none."),
        "drag-edge": said("The edge a person drags to size it.", one_of(edges)),
        "if-no-room": said("What it does once even its `min` doesn't fit.", json!({ "anyOf": [{ "enum": ["shrink", "fold", "close"] }, cover] })),
        "priority": said("The higher keeps its room longer.", json!({ "type": "integer", "minimum": 0, "maximum": MOST_PRIORITY })),
        "folded": said("It starts as a strip of icons.", json!({ "type": "boolean" })),
    }))
}

/// The fields of a node over another.
fn over() -> Map<String, Value> {
    object(json!({
        "at": said("Where over the node: the middle where it doesn't say.", one_of(PLACES)),
        "x": shared("pixels", "How far in from the side it is at."),
        "y": shared("pixels", "How far in from the top or bottom it is at."),
        "width": shared("extent", "Pixels, or {\"share\": 0.5} of the node under it."),
        "height": shared("extent", "Pixels, or {\"share\": 0.5} of the node under it."),
    }))
}

/// The fields only some types have.
fn by_type() -> Map<String, Value> {
    object(json!({
        "children": { "description": "What it holds, in order." },
        "card": said("The sidebar's card behind it.", json!({ "type": "boolean" })),
        "head": shared("head", "The controls at the top of a column, in order."),
        "bar": shared("bar", "Pane bar pieces, left to right. An empty list removes the bar."),
        "drop-order": shared("drop-order", "Which pieces to drop as a pane narrows, first to last."),
        "pieces": { "description": "The pieces of this block in display order." },
        "first": said("The `id` of the child it shows at first.", json!({ "type": "string", "pattern": id_pattern() })),
        "switcher": said("Where its row of names is.", one_of(SWITCHERS)),
        "folders": said("Whether the machines' folders are among the rows.", json!({ "type": "boolean" })),
        "shows": said("The last agent picked in this window (default), or a terminal chosen for this block.", one_of(SHOWS)),
        "lists": said("Every agent, or those of this window's tabs.", one_of(LISTS)),
    }))
}

fn of_type(types: &[&str]) -> Value {
    json!({ "properties": { "type": { "enum": types } }, "required": ["type"] })
}

/// Which types have the fields of [`by_type`], and what each group holds.
fn rules_by_type() -> Vec<Value> {
    let holds = |kind: &str, inside: Site| {
        let mut children = json!({ "type": "array", "minItems": 1, "items": inside.reference() });
        if inside.is_along() {
            // Draft 7 tuple validation adds a constraint on just the first child.
            children["allOf"] = json!([{ "items": [{ "properties": { "gap": false } }] }]);
        }
        json!({ "if": of_type(&[kind]), "then": { "required": ["children"], "properties": { "children": children } } })
    };
    let only = |fields: &[&str], types: &[&str]| {
        let none: Map<String, Value> = fields.iter().map(|field| ((*field).to_string(), json!(false))).collect();
        json!({ "if": of_type(types), "else": { "properties": none } })
    };
    let mut rules = vec![
        only(&["bar", "drop-order"], &["panes", "terminal"]),
        only(&["pieces"], &LIST_BLOCKS.map(Block::as_str)),
        json!({"$ref":"#/definitions/drop-subset"}),
        holds("row", Site::Row),
        holds("column", Site::Column),
        holds("stack", Site::Stack),
        only(&["children"], &["row", "column", "stack"]),
        only(&["card"], &["row", "column"]),
        only(&["head"], &["column"]),
        only(&["first", "switcher"], &["stack"]),
        only(&["folders"], &["machines"]),
        only(&["shows"], &["terminal"]),
        only(&["lists"], &["agents"]),
    ];
    for kind in LIST_BLOCKS.map(Block::as_str) {
        let schema = json!({"$ref":format!("#/definitions/{kind}-pieces")});
        rules.push(json!({"if":of_type(&[kind]),"then":{"properties":{"pieces":schema}}}));
    }
    rules
}

const LIST_BLOCKS: [Block; 5] = [Block::Tabs, Block::Account, Block::Machines, Block::Files, Block::Agents];

fn piece_definitions(defs: &mut Map<String, Value>) {
    let bar = pieces::available(Block::Panes).unwrap();
    let drops: Vec<_> = bar.iter().copied().filter(|p| p.droppable()).collect();
    defs.insert("bar".into(), piece_list(&bar));
    defs.insert("drop-order".into(), piece_list(&drops));
    defs.insert("head".into(), piece_list(pieces::HEAD));
    for block in LIST_BLOCKS {
        defs.insert(format!("{}-pieces", block.as_str()), piece_list(&pieces::available(block).unwrap()));
    }
    let rules: Vec<_> = drops
        .iter()
        .map(|piece| {
            let contains = json!({"contains":{"const":piece}});
            json!({"if":{"required":["drop-order"],"properties":{"drop-order":contains}},
               "then":{"properties":{"bar":contains}}})
        })
        .collect();
    defs.insert("drop-subset".into(), json!({"allOf":rules}));
}

fn piece_list(allowed: &[LayoutPiece]) -> Value {
    let mut list = json!({"type":"array","items":{"enum":allowed}});
    if allowed.contains(&LayoutPiece::Spacer) {
        list["if"] = json!({"contains":{"const":"spacer"}});
        list["else"] = json!({"uniqueItems":true});
    } else {
        list["uniqueItems"] = json!(true);
    }
    list
}
