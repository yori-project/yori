//! Rearrange source objects, pin unstable names and repair placement fields.
//! Nodes skipped by this reader remain opaque entries in their original lists.
use super::{Block, Edit, NodeId, Side, Value, Verification, WriteError, patch};
use crate::model::layouts::fields;
use std::collections::{HashMap, HashSet};

type Result<T> = std::result::Result<T, WriteError>;
const FLOAT: &[&str] = &["at", "x", "y", "width", "height"];
const SLOT: &[&str] = &["size", "min", "max", "gap", "drag-edge", "if-no-room", "priority", "folded", "narrow"];

pub(super) fn arrange(source: &str, sites: &[(NodeId, Value)], edit: &Edit) -> Result<String> {
    let root = sites.last().ok_or(Verification)?.1;
    let text = root.written();
    let index = sites.iter().map(|(id, at)| (at.range_in(text).start, id)).collect();
    let mut tree = Branch::parse(root, &index, text)?;
    if matches!(edit, Edit::Remove(id) if tree.id() == Some(id)) {
        return blank(text);
    }
    tree.apply(source, sites, edit)?;
    match tree.render()? {
        Some(root) => Ok(root),
        None => blank(text),
    }
}

fn blank(text: &str) -> Result<String> {
    let keys = [
        "id",
        "children",
        "head",
        "bar",
        "drop-order",
        "pieces",
        "card",
        "first",
        "switcher",
        "folders",
        "lists",
        "shows",
        "hidden",
        "narrow",
        "floats",
    ];
    patch::set(&patch::without(text, &keys)?, "type", r#""empty""#)
}

fn added(block: Block, sites: &[(NodeId, Value)], source: &str) -> Result<Branch> {
    let mut node = serde_json::json!({"type": block.as_str()});
    let mut name = block.as_str();
    if block == Block::Terminal {
        let picked = sites.iter().any(|(_, site)| {
            site.field("type").and_then(Value::word).as_deref() == Some("terminal")
                && site.field("shows").and_then(Value::word).as_deref() != Some("chosen")
        });
        node["shows"] = if picked {
            "chosen"
        } else {
            name = "picked";
            "picked"
        }
        .into();
    }
    let mut taken = explicit_ids(source)?;
    taken.extend(sites.iter().map(|(id, _)| id.as_str().to_owned()));
    let id = if taken.contains(name) {
        (2..=taken.len() + 2).map(|i| format!("{name}-{i}")).find(|n| !taken.contains(n)).ok_or(Verification)?
    } else {
        name.into()
    };
    node["id"] = id.as_str().into();
    Ok(Branch::new(node.to_string(), Some(id.as_str().into())))
}

/// Read string tokens from verified JSON without recursing into arbitrarily
/// deep opaque values or treating a quoted example as another node.
fn explicit_ids(mut text: &str) -> Result<HashSet<String>> {
    let mut ids = HashSet::new();
    let mut id_key = false;
    while let Some(start) = text.find('"') {
        let mut token = serde_json::Deserializer::from_str(&text[start..]).into_iter::<String>();
        let word = token.next().ok_or(Verification)?.map_err(|_| Verification)?;
        if id_key && text[..start].trim() == ":" {
            ids.insert(word);
            id_key = false;
        } else {
            id_key = word == "id";
        }
        text = &text[start + token.byte_offset()..];
    }
    Ok(ids)
}

struct Branch {
    raw: String,
    key: Option<NodeId>,
    children: Vec<Branch>,
    floats: Vec<Branch>,
    group: bool,
    floating: bool,
}

impl Branch {
    fn apply(&mut self, source: &str, sites: &[(NodeId, Value)], edit: &Edit) -> Result<()> {
        match edit {
            Edit::Remove(id) => {
                self.take(id).ok_or(Verification)?;
                if !self.has_block() && self.has_opaque() {
                    self.children.push(Self::new(r#"{"type":"empty"}"#.into(), None));
                }
                Ok(())
            }
            Edit::Move { from, to, side } => {
                let branch = self.take(from).ok_or(Verification)?;
                self.insert(to, branch, *side)
            }
            Edit::Add(id, block) => {
                let branch = added(*block, sites, source)?;
                let side = self.parent_axis(id).unwrap_or(Side::Right);
                self.insert(id, branch, side)
            }
            _ => Err(Verification),
        }
    }

    fn new(raw: String, key: Option<NodeId>) -> Self {
        Self { raw, key, children: vec![], floats: vec![], group: false, floating: false }
    }

    fn parse(value: Value, index: &HashMap<usize, &NodeId>, text: &str) -> Result<Self> {
        let key = index.get(&value.range_in(text).start).copied().cloned();
        let mut branch = Self::new(value.written().into(), key);
        let Some(id) = branch.id() else { return Ok(branch) };
        // A new wrapper can claim a group name, and a deletion can renumber siblings.
        if value.field("id").is_none() && (id.as_str().contains('-') || matches!(id.as_str(), "row" | "column")) {
            branch.raw = patch::set(&branch.raw, "id", &format!("\"{}\"", id.as_str()))?;
        }
        branch.children = Self::parse_list(value.field("children"), index, text)?;
        branch.group = !branch.children.is_empty();
        branch.floats = Self::parse_list(value.field("floats"), index, text)?;
        for float in &mut branch.floats {
            float.floating = true;
        }
        Ok(branch)
    }

    fn parse_list(list: Option<Value>, index: &HashMap<usize, &NodeId>, text: &str) -> Result<Vec<Self>> {
        let Some(list) = list else { return Ok(vec![]) };
        list.list().ok_or(Verification)?.into_iter().map(|v| Self::parse(v, index, text)).collect()
    }

    fn id(&self) -> Option<&NodeId> {
        self.key.as_ref()
    }

    fn object(&self) -> Result<Value<'_>> {
        Value::all_of(&self.raw).map_err(|_| Verification)
    }

    fn kind(&self) -> Option<String> {
        self.object().ok()?.field("type")?.word()
    }

    fn parent_axis(&self, id: &NodeId) -> Option<Side> {
        if self.children.iter().any(|node| node.id() == Some(id)) {
            return Some(if self.kind()?.as_str() == "column" { Side::Bottom } else { Side::Right });
        }
        self.children.iter().chain(&self.floats).find_map(|node| node.parent_axis(id))
    }

    fn take(&mut self, id: &NodeId) -> Option<Self> {
        for list in [&mut self.children, &mut self.floats] {
            if let Some(i) = list.iter().position(|n| n.id() == Some(id)) {
                return Some(list.remove(i));
            }
            if let Some(found) = list.iter_mut().find_map(|node| node.take(id)) {
                return Some(found);
            }
        }
        None
    }

    fn insert(&mut self, id: &NodeId, mut branch: Self, side: Side) -> Result<()> {
        let axis = match side {
            Side::Left | Side::Right => "row",
            _ => "column",
        };
        let after = matches!(side, Side::Right | Side::Bottom);
        branch.detach(axis)?;
        let mut target = self;
        while target.id() != Some(id) {
            if let Some(i) = target.children.iter().position(|node| node.id() == Some(id))
                && target.kind().as_deref() == Some(axis)
            {
                target.children.insert(i + usize::from(after), branch);
                return Ok(());
            }
            target = target
                .children
                .iter_mut()
                .chain(&mut target.floats)
                .find(|child| child.contains(id))
                .ok_or(Verification)?;
        }
        target.wrap(axis, branch, after)
    }

    fn contains(&self, id: &NodeId) -> bool {
        self.id() == Some(id) || self.children.iter().chain(&self.floats).any(|child| child.contains(id))
    }

    fn has_block(&self) -> bool {
        (self.key.is_some() && !self.group) || self.children.iter().chain(&self.floats).any(Self::has_block)
    }

    fn has_opaque(&self) -> bool {
        self.key.is_none() || self.children.iter().chain(&self.floats).any(Self::has_opaque)
    }

    fn detach(&mut self, axis: &str) -> Result<()> {
        if self.floating {
            self.raw = patch::without(&self.raw, FLOAT)?;
            self.normalize_narrow(|_| &["width", "height"])?;
            self.floating = false;
        }
        if axis == "row" {
            self.remove_content_sizes()?;
        }
        Ok(())
    }

    fn remove_content_sizes(&mut self) -> Result<()> {
        fn obsolete(value: Value) -> &'static [&'static str] {
            if value.field("size").and_then(|size| size.field("content")).is_some() { &["size"] } else { &[] }
        }
        self.raw = patch::without(&self.raw, obsolete(self.object()?))?;
        self.normalize_narrow(obsolete)
    }

    fn normalize_narrow(&mut self, obsolete: fn(Value) -> &'static [&'static str]) -> Result<()> {
        let Some(narrow) = self.object()?.field("narrow") else { return Ok(()) };
        let mut kept = Vec::new();
        for entry in narrow.list().ok_or(Verification)? {
            let removed = obsolete(entry);
            if keeps_overrides(entry, removed)? {
                kept.push(patch::without(entry.written(), removed)?);
            }
        }
        self.raw = match kept.as_slice() {
            [] => patch::without(&self.raw, &["narrow"]),
            _ => array(&self.raw, "narrow", kept),
        }?;
        Ok(())
    }

    fn wrap(&mut self, axis: &str, other: Self, after: bool) -> Result<()> {
        let float_keys = [FLOAT, &["narrow"]].concat();
        let keys = if self.floating { &float_keys } else { SLOT };
        let mut wrapper = Self::new(format!(r#"{{"type":"{axis}","children":[]}}"#), None);
        wrapper.group = true;
        wrapper.floating = self.floating;
        let object = self.object()?;
        for key in keys {
            if let Some(value) = object.field(key) {
                wrapper.raw = patch::set(&wrapper.raw, key, value.written())?;
            }
        }
        self.raw = patch::without(&self.raw, keys)?;
        wrapper.remove_content_sizes()?;
        self.floating = false;
        let old = std::mem::replace(self, wrapper);
        self.children = if after { vec![old, other] } else { vec![other, old] };
        Ok(())
    }

    fn render(mut self) -> Result<Option<String>> {
        if self.group {
            let Some(group) = self.render_group()? else { return Ok(None) };
            self.raw = group;
        }
        if self.key.is_some() && self.object()?.field("floats").is_some() {
            self.raw = array(&self.raw, "floats", render_list(self.floats)?)?;
        }
        Ok(Some(self.raw))
    }

    fn render_group(&mut self) -> Result<Option<String>> {
        let axis = self.kind().ok_or(Verification)?;
        let mut entries = render_list(std::mem::take(&mut self.children))?;
        if entries.is_empty() {
            if self.floats.is_empty() {
                return Ok(None);
            }
            entries.push(r#"{"type":"empty"}"#.into());
        }
        tidy(&mut self.raw, &mut entries, &axis)?;
        array(&self.raw, "children", entries).map(Some)
    }
}

fn keeps_overrides(entry: Value, removed: &[&str]) -> Result<bool> {
    let fields = entry.fields().ok_or(Verification)?;
    Ok(fields.iter().any(|(key, _)| key != "below" && !removed.contains(&key.as_str())))
}

fn render_list(branches: Vec<Branch>) -> Result<Vec<String>> {
    branches.into_iter().filter_map(|node| node.render().transpose()).collect()
}

fn array(text: &str, key: &str, entries: Vec<String>) -> Result<String> {
    let array = Value::all_of(text).map_err(|_| Verification)?.field(key).ok_or(Verification)?;
    let old = array.list().ok_or(Verification)?;
    if old.iter().map(|v| v.written()).eq(entries.iter().map(String::as_str)) {
        return Ok(text.into());
    }
    let raw = array.written();
    let mut body = String::from("[");
    let mut end = 1;
    for (i, entry) in entries.iter().enumerate() {
        if let Some(original) = old.get(i) {
            let range = original.range_in(raw);
            body.push_str(&raw[end..range.start]);
            end = range.end;
        } else if i > 0 {
            body.push_str(", ");
        }
        body.push_str(entry);
    }
    let tail = old.last().map_or(1, |value| value.range_in(raw).end);
    body.push_str(&raw[tail..]);
    patch::set(text, key, &body)
}

fn tidy(raw: &mut String, entries: &mut [String], axis: &str) -> Result<()> {
    let last = entries.len() - 1;
    let mut first = Value::all_of(raw).map_err(|_| Verification)?.field("first").and_then(Value::word);
    for (i, entry) in entries.iter_mut().enumerate() {
        if first == tidy_slot(entry, axis, i, last)? {
            first = None;
        }
    }
    if first.is_some() {
        *raw = patch::without(raw, &["first"])?;
    }
    Ok(())
}

/// Keep opaque entries intact. Their names still count for a stack's first child.
fn tidy_slot(entry: &mut String, axis: &str, i: usize, last: usize) -> Result<Option<String>> {
    let object = Value::all_of(entry).map_err(|_| Verification)?;
    let kind = object.field("type").and_then(Value::word).ok_or(Verification)?;
    let name = object.field("id").and_then(Value::word);
    if matches!(kind.as_str(), "row" | "column" | "stack") || super::BLOCKS.iter().any(|b| b.as_str() == kind) {
        let obsolete = obsolete_fields(object, axis, i, last);
        if !obsolete.is_empty() {
            *entry = patch::without(entry, &obsolete)?;
        }
    }
    Ok(name)
}

fn obsolete_fields(object: Value, axis: &str, i: usize, last: usize) -> Vec<&'static str> {
    let names = if axis == "row" { fields::ACROSS } else { fields::DOWN };
    let mut drop = vec![];
    if i == 0 && object.field("gap").is_some() {
        drop.push("gap");
    }
    if let Some(edge) = object.field("drag-edge").and_then(Value::word)
        && !((i > 0 && edge == names[0]) || (i < last && edge == names[1]))
    {
        drop.push("drag-edge");
    }
    drop
}
