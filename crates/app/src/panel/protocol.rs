//! The app validates every guest value independently of the authoring crate.
use super::object;
use crate::language::{Message, messages::extensions as says};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Action {
    Open,
    Submit { id: u16 },
    Move { item: u16, column: u16 },
    Selection { text: String },
    Project { name: String },
}
fn valid_board(lists: &[List], selected: u16) -> bool {
    let mut ids = BTreeSet::new();
    (1..=3).contains(&lists.len())
        && lists.iter().all(|l| l.id != 0 && ids.insert(l.id) && label(&l.label))
        && (selected == 0 || lists.iter().any(|l| l.items.iter().any(|i| i.id == selected)))
}

impl View {
    pub fn can_move(&self, item: u16, column: u16) -> bool {
        self.components.iter().any(|c| matches!(c,Component::Board{lists,..} if lists.iter().any(|l|l.id==column) && lists.iter().any(|l|l.id!=column && l.items.iter().any(|i|i.id==item))))
    }
}

pub(super) use super::manifest::API;
pub(super) const MAX_LINE: usize = 2 * 1024 * 1024;

#[derive(Serialize)]
pub(super) struct Request {
    pub api: u8,
    pub turn: u64,
    pub action: Action,
    pub fields: Vec<Field>,
    pub state: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Field {
    pub id: u16,
    pub value: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    api: u8,
    #[serde(deserialize_with = "object::objects")]
    pub fields: Vec<Field>,
    pub state: String,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self { api: API, fields: vec![], state: String::new() }
    }
}

impl Snapshot {
    pub fn opening(&self) -> Result<Request, Message> {
        let mut ids = BTreeSet::new();
        if self.api != API
            || self.fields.len() > 8
            || !valid_state(&self.state)
            || !self.fields.iter().all(|f| f.id > 0 && ids.insert(f.id) && valid_value(&f.value, true))
        {
            return Err(says::cannot_restore());
        }
        Ok(Request { api: API, turn: 0, action: Action::Open, fields: self.fields.clone(), state: self.state.clone() })
    }

    pub fn accept(&mut self, view: &View) -> Result<(), Message> {
        let fields = view.fields();
        if view.turn == 0 && !self.fields.is_empty() && self.fields != fields {
            return Err(says::cannot_restore());
        }
        self.fields = fields;
        self.state.clone_from(&view.state);
        Ok(())
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct View {
    api: u8,
    pub turn: u64,
    #[serde(deserialize_with = "object::objects")]
    pub components: Vec<Component>,
    state: String,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Component {
    Section {
        label: String,
        #[serde(deserialize_with = "object::objects")]
        items: Vec<Item>,
    },
    Heading {
        label: String,
    },
    Text {
        label: String,
    },
    Input {
        #[serde(skip_serializing_if = "Option::is_none")]
        enter: Option<u16>,
        id: u16,
        label: String,
        multiline: bool,
        value: String,
    },
    Actions {
        #[serde(deserialize_with = "object::objects")]
        items: Vec<Item>,
    },
    List {
        label: String,
        #[serde(deserialize_with = "object::objects")]
        items: Vec<Item>,
    },
    Board {
        selected: u16,
        #[serde(deserialize_with = "object::objects")]
        lists: Vec<List>,
    },
    Columns {
        #[serde(deserialize_with = "object::objects")]
        lists: Vec<List>,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct List {
    pub id: u16,
    pub label: String,
    #[serde(deserialize_with = "object::objects")]
    pub items: Vec<Item>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Item {
    pub id: u16,
    pub label: String,
}

impl View {
    pub(super) fn parse(bytes: &[u8], turn: u64) -> Result<Self, Message> {
        if bytes.len() > MAX_LINE {
            return Err(says::bad_reply());
        }
        let view: Self = object::parse(bytes).map_err(|_| says::bad_reply())?;
        if view.api != API || view.turn != turn || !view.valid() {
            return Err(says::bad_reply());
        }
        Ok(view)
    }

    fn valid_binding(&self, index: usize, component: &Component) -> bool {
        let Component::Input { enter: Some(id), multiline, .. } = component else { return true };
        !multiline
            && matches!(self.components.get(index + 1),
            Some(Component::Actions{items}) if items.len() <= 2 && items.iter().any(|item|item.id == *id))
    }

    fn valid(&self) -> bool {
        let mut ids = BTreeSet::new();
        (1..=24).contains(&self.components.len())
            && valid_state(&self.state)
            && self.components.iter().filter(|c| matches!(c, Component::Board { .. })).count() <= 1
            && self.components.iter().enumerate().all(|(i, c)| c.valid() && self.valid_binding(i, c))
            && self.inputs().count() <= 8
            && self.actions().count() <= 128
            && self.inputs().all(|(id, _, _)| id > 0 && ids.insert(id))
            && self.actions().all(|a| a.id > 0 && ids.insert(a.id) && label(&a.label))
    }

    pub(super) fn actions(&self) -> impl Iterator<Item = &Item> {
        self.components.iter().flat_map(|c| {
            let (items, lists): (&[Item], &[List]) = match c {
                Component::Section { items, .. } | Component::Actions { items } | Component::List { items, .. } => {
                    (items, &[])
                }
                Component::Columns { lists } | Component::Board { lists, .. } => (&[], lists),
                _ => (&[], &[]),
            };
            items.iter().chain(lists.iter().flat_map(|l| &l.items))
        })
    }

    pub(super) fn inputs(&self) -> impl Iterator<Item = (u16, bool, &str)> {
        self.components.iter().filter_map(|c| match c {
            Component::Input { id, multiline, value, .. } => Some((*id, *multiline, value.as_str())),
            _ => None,
        })
    }

    pub(super) fn fields(&self) -> Vec<Field> {
        self.inputs().map(|(id, _, s)| Field { id, value: s.into() }).collect()
    }
}

impl Component {
    fn valid(&self) -> bool {
        match self {
            Self::Section { label: s, items } => label(s) && (1..=2).contains(&items.len()),
            Self::Heading { label: s } | Self::Text { label: s } | Self::List { label: s, .. } => label(s),
            Self::Input { label: s, multiline, value, .. } => label(s) && valid_value(value, *multiline),
            Self::Actions { items } => (1..=4).contains(&items.len()),
            Self::Board { lists, selected } => valid_board(lists, *selected),
            Self::Columns { lists } => (1..=3).contains(&lists.len()) && lists.iter().all(|l| label(&l.label)),
        }
    }
}

fn label(s: &str) -> bool {
    !s.trim().is_empty() && valid_value(s, false)
}
fn valid_state(s: &str) -> bool {
    s.len() <= 640 * 1024 && !s.chars().any(char::is_control)
}
pub(crate) fn valid_value(s: &str, multiline: bool) -> bool {
    let limit = if multiline { 8192 } else { 256 };
    s.len() <= limit && !s.chars().any(|c| c.is_control() && !(multiline && c == '\n'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn enter_only_binds_a_single_line_to_an_action_group() {
        let mut components = json!([
            {"kind":"section","label":"Results","items":[{"id":2,"label":"More"}]},
            {"kind":"input","id":3,"multiline":false,"label":"Filter","value":"","enter":4},
            {"kind":"actions","items":[{"id":4,"label":"Apply"}]},
            {"kind":"list","label":"Items","items":[{"id":5,"label":"Row"}]}
        ]);
        let accepts = |components: &serde_json::Value| {
            let view = json!({"api":4,"turn":0,"components":components,"state":""});
            View::parse(view.to_string().as_bytes(), 0).is_ok()
        };
        assert!(accepts(&components));
        for id in [0, 2, 3, 5, 6] {
            components[1]["enter"] = json!(id);
            assert!(!accepts(&components));
        }
        components[1]["enter"] = json!(4);
        components[1]["multiline"] = json!(true);
        assert!(!accepts(&components));
        components[1]["multiline"] = json!(false);
        components.as_array_mut().unwrap().swap(2, 3);
        assert!(!accepts(&components));
        components.as_array_mut().unwrap().swap(2, 3);
        for bad in [
            json!([]),
            json!([[2, "More"]]),
            json!([{"id":4,"label":"Collision"}]),
            json!([{"id":0,"label":"Zero"}]),
            json!([{"id":2,"label":"One"},{"id":6,"label":"Two"},{"id":7,"label":"Three"}]),
        ] {
            components[0]["items"] = bad;
            assert!(!accepts(&components));
        }
    }

    #[test]
    fn moves_require_a_present_item_and_distinct_board_destination() {
        let mut board = json!({"kind":"board","selected":1,"lists":[{"id":1,"label":"First","items":[{"id":1,"label":"Item"}]},{"id":2,"label":"Next","items":[]}]});
        let parse = |component: &serde_json::Value| {
            View::parse(json!({"api":4,"turn":0,"components":[component],"state":""}).to_string().as_bytes(), 0)
        };
        let view = parse(&board).unwrap();
        assert!(view.can_move(1, 2));
        assert!(!view.can_move(1, 1));
        assert!(!view.can_move(1, 3));
        assert!(!view.can_move(3, 2));
        board["selected"] = 3.into();
        assert!(parse(&board).is_err());
        board["selected"] = 0.into();
        board["lists"][1]["id"] = 1.into();
        assert!(parse(&board).is_err());
    }

    #[test]
    fn only_current_typed_components_with_distinct_ids() {
        let view = r#"{"api":4,"turn":0,"components":[{"kind":"text","label":"Ready"}],"state":""}"#;
        assert!(View::parse(view.as_bytes(), 0).is_ok());
        assert!(View::parse(view.as_bytes(), 1).is_err());
        for bad in [
            view.replace("\"api\":4", "\"api\":2"),
            view.replace("text", "shell"),
            view.replace("Ready", &"x".repeat(257)),
            view.replace("\"label\"", "\"label\":\"a\",\"label\""),
            view.replace("\"kind\"", "\"exec\":true,\"kind\""),
            view.replace("Ready", "bad\\n"),
        ] {
            assert!(View::parse(bad.as_bytes(), 0).is_err(), "{bad}");
        }
        let field = json!({"kind":"input","id":1,"multiline":false,"label":"Search","value":""});
        let item = json!({"id":1,"label":"Open"});
        for components in [
            json!([]),
            json!([{"kind":"columns","lists":[]}]),
            json!([["text", "Ready"]]),
            json!([{"kind":"actions","items":[[1,"Open"]]}]),
            json!([{"kind":"list","label":"Items","items":[{"id":0,"label":"A"}]}]),
            json!([field,{"kind":"columns","lists":[{"id":1,"label":"A","items":[item]}]}]),
            json!([{"kind":"actions","items":[]}]),
            json!([{"kind":"actions","items":[item,item]}]),
            json!(vec![json!({"kind":"text","label":"A"}); 25]),
        ] {
            let bad = json!({"api":4,"turn":0,"components":components,"state":""});
            assert!(View::parse(bad.to_string().as_bytes(), 0).is_err(), "{bad}");
        }
        let mut saved = Snapshot { fields: vec![Field { id: 1, value: "private".into() }], ..Default::default() };
        assert!(saved.accept(&View::parse(view.as_bytes(), 0).unwrap()).is_err());
        assert_eq!(saved.fields[0].value, "private");
    }
}
