//! Reading a layout's text into what it says, or the first mistake in it.

mod along;
mod look;
mod node_fields;

use super::fields;
use super::json::{NotJson, Value};
use super::{
    At, Layout, MAX_DEPTH, MAX_NODES, Mistake, Notice, NoticeOf, SwitcherAt, Written, WrittenDraws, WrittenFloat,
    WrittenHolds, Wrong,
};
use crate::language::messages::layouts as says;
use crate::language::{Message, Theirs};
use crate::model::blocks::{Block, Near, NodeId};
#[cfg(test)]
pub(super) use along::MOST_NARROW;
#[cfg(test)]
pub(super) use node_fields::KNOWN;
use node_fields::NodeFields;
use std::collections::{HashMap, HashSet};

/// The format this version reads.
const FORMAT: f64 = 1.0;
/// The most notices kept for a file; the rest are counted.
pub(super) const MOST_NOTICES: usize = 5;
/// Each block a file can name.
pub(super) const BLOCKS: [Block; 11] = [
    Block::Machines,
    Block::Files,
    Block::Agents,
    Block::Account,
    Block::Tabs,
    Block::Panes,
    Block::Terminal,
    Block::Chat,
    Block::Shells,
    Block::Extension,
    Block::Empty,
];
/// Those a window draws once: another is for a later version.
const ONCE: [Block; 4] = [Block::Tabs, Block::Chat, Block::Shells, Block::Extension];

type Read<T> = Result<T, Mistake>;

/// What `text`, a layout's file, says.
pub fn read(text: &str) -> Read<Layout> {
    read_placed(text).map(|(layout, _)| layout)
}

/// What `text` says, and where in it each node this version draws is: those a
/// node holds, then those over it, then itself.
pub(super) fn read_placed(text: &str) -> Read<(Layout, Vec<Value<'_>>)> {
    #[cfg(test)]
    crate::model::counted::count(|costs| &mut costs.parsed);
    if text.len() as u64 > super::MAX_FILE {
        return Err(Wrong::too_big().into());
    }
    let whole = Value::all_of(text).map_err(|NotJson { why, line, column }| Mistake {
        wrong: Wrong::not_json(why),
        at: Some(At { line, column, path: String::new() }),
    })?;
    let mut reader = Reader {
        text,
        look: None,
        nodes: 0,
        placed: vec![],
        ids: HashSet::new(),
        shown: HashSet::new(),
        notices: vec![],
        more: 0,
    };
    let mut file = reader.open(whole, "")?;
    reader.known_format(&mut file)?;
    file.passed_over_text("$schema")?;
    let root = file.take("root").ok_or_else(|| file.missing("root"))?;
    reader.rest_of(file)?;
    let site = Site { path: "root".into(), depth: 1, within: Within::Window };
    let nothing_known = reader.at(root, "root", Wrong::nothing_known());
    let root = reader.node(root, &site)?.filter(has_a_block).ok_or(nothing_known)?;
    let mut layout =
        Layout { text: text.into(), root, look: reader.look, notices: reader.notices, more_notices: reader.more };
    name_the_nameless(&mut layout.root, &mut reader.ids, &mut HashMap::new());
    Ok((layout, reader.placed))
}

fn has_a_block(node: &Written) -> bool {
    BLOCKS.iter().any(|block| node.has(*block))
}

/// Give each node without a name of its own its type's, numbered where that
/// is taken.
fn name_the_nameless(node: &mut Written, taken: &mut HashSet<String>, next: &mut HashMap<String, usize>) {
    if node.id.as_str().is_empty() {
        let kind = match &node.holds {
            WrittenHolds::Row(_) => "row",
            WrittenHolds::Column(_) => "column",
            WrittenHolds::Stack { .. } => "stack",
            WrittenHolds::Block(block) => block.as_str(),
        };
        let n = next.entry(kind.into()).or_insert(1);
        loop {
            let name = if *n == 1 { kind.to_owned() } else { format!("{kind}-{n}") };
            *n += 1;
            if taken.insert(name.clone()) {
                node.id = name.as_str().into();
                break;
            }
        }
    }
    node.holds.nodes_mut().iter_mut().for_each(|node| name_the_nameless(node, taken, next));
    node.floats.iter_mut().for_each(|float| name_the_nameless(&mut float.node, taken, next));
}

/// Where a node is in its file.
struct Site {
    path: String,
    /// From 1.
    depth: usize,
    within: Within,
}

/// What a node is in.
#[derive(Clone, Copy, PartialEq)]
enum Within {
    /// Nothing: it is the root.
    Window,
    Row(Among),
    Column(Among),
    Stack,
    /// It floats over a node.
    Over,
}

impl Within {
    /// In a group of `kind`, a row, a column or a stack.
    fn a(kind: &str, among: Among) -> Within {
        match kind {
            "row" => Within::Row(among),
            "column" => Within::Column(among),
            _ => Within::Stack,
        }
    }
}

/// A node's place among its siblings.
#[derive(Clone, Copy, PartialEq)]
struct Among {
    is_first: bool,
    is_last: bool,
}

struct Reader<'t> {
    look: Option<crate::model::look::ByScheme<crate::model::look::Look>>,
    text: &'t str,
    nodes: usize,
    /// Each node drawn, as it was gone through.
    placed: Vec<Value<'t>>,
    /// The names nodes were given.
    ids: HashSet<String>,
    /// The blocks met that are drawn once.
    shown: HashSet<Block>,
    notices: Vec<Notice>,
    more: usize,
}

impl<'t> Reader<'t> {
    fn at(&self, value: Value, path: impl Into<String>, wrong: Wrong) -> Mistake {
        let (line, column) = value.place_in(self.text);
        Mistake { wrong, at: Some(At { line, column, path: path.into() }) }
    }

    fn notice(&mut self, at: Value, of: NoticeOf) {
        if self.notices.len() < MOST_NOTICES {
            self.notices.push(Notice { line: at.place_in(self.text).0, of });
        } else {
            self.more += 1;
        }
    }

    fn open(&self, value: Value<'t>, path: &str) -> Read<NodeFields<'t>> {
        NodeFields::of(value, self.text, path)
    }

    /// `file` is of the format this version reads.
    fn known_format(&self, file: &mut NodeFields<'t>) -> Read<()> {
        let format = file.take("format").ok_or_else(|| file.missing("format"))?;
        match format.number() {
            Some(FORMAT) => Ok(()),
            Some(number) if number > FORMAT => Err(self.at(format, "format", Wrong::newer())),
            _ => Err(file.wrong("format", format, says::takes_format)),
        }
    }

    /// Name what is left of `fields`: an error where a layout knows it and it
    /// means nothing there, and else something for a later version.
    fn rest_of(&mut self, mut fields: NodeFields<'t>) -> Read<()> {
        fields.passed_over_text("note")?;
        for (name, value) in fields.left()? {
            self.notice(value, NoticeOf::Field(name));
        }
        Ok(())
    }

    /// The node `value`: none if this version doesn't draw it.
    fn node(&mut self, value: Value<'t>, site: &Site) -> Read<Option<Written>> {
        let mut node = self.node_fields(value, site)?;
        let Some(holds) = self.holds(&mut node, site)? else { return Ok(None) };
        let along = self.along(&mut node, site.within)?;
        let draws = draws(&mut node, &holds)?;
        // The agent picked shows in one place.
        let shows_picked = matches!(holds, WrittenHolds::Block(Block::Terminal)) && !draws.shows_chosen;
        if shows_picked && !self.shown.insert(Block::Terminal) {
            self.notice(value, NoticeOf::Later(Block::Terminal.as_str()));
            return Ok(None);
        }
        let written = Written {
            id: node.own_id().into(),
            padding: self.padding(&mut node, site.within)?,
            hidden: node.read("hidden", says::takes_switch, Value::switch)?,
            narrow: self.narrow(&mut node, site.within)?,
            draws,
            floats: self.floats(&mut node, site)?,
            holds,
            along,
        };
        self.rest_of(node)?;
        self.placed.push(value);
        Ok(Some(written))
    }

    /// The fields of one more node, `value`: within what a layout may have.
    fn node_fields(&mut self, value: Value<'t>, site: &Site) -> Read<NodeFields<'t>> {
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            return Err(self.at(value, &site.path, Wrong::too_many_nodes()));
        }
        if site.depth > MAX_DEPTH {
            return Err(self.at(value, &site.path, Wrong::too_deep()));
        }
        let mut node = self.open(value, &site.path)?;
        if site.within == Within::Window {
            self.look = node.take("look").map(|v| self.root_look(v)).transpose()?;
        }
        if site.within == Within::Over {
            // Its place over the other was read.
            let _ = ["at", "x", "y", "width", "height"].map(|field| node.take(field));
        }
        Ok(node)
    }

    /// What `node` holds, by its type: none if this version doesn't draw it.
    fn holds(&mut self, node: &mut NodeFields<'t>, site: &Site) -> Read<Option<WrittenHolds>> {
        let kind = node.take("type").ok_or_else(|| node.missing("type"))?;
        let Some(word) = kind.word() else { return Err(node.wrong("type", kind, says::takes_text)) };
        node.called(word.clone());
        if let Some(id) = self.id(node)? {
            node.called(id);
        }
        match word.as_str() {
            "row" | "column" | "stack" => self.group(&word, node, site).map(Some),
            word => Ok(self.block(word, kind).map(WrittenHolds::Block)),
        }
    }

    /// The name `node` has in the file, if it has one: no other has it.
    fn id(&mut self, node: &mut NodeFields<'t>) -> Read<Option<String>> {
        let Some(value) = node.take("id") else { return Ok(None) };
        let id = fields::id(value).ok_or_else(|| node.wrong("id", value, says::takes_id))?;
        if !self.ids.insert(id.clone()) {
            return Err(self.at(value, node.path_of("id"), Wrong::id_taken(&id)));
        }
        node.has_own_id();
        Ok(Some(id))
    }

    /// The block called `word`, unless only a later version draws it.
    fn block(&mut self, word: &str, at: Value) -> Option<Block> {
        let block = BLOCKS.into_iter().find(|block| block.as_str() == word);
        match block {
            Some(block) if ONCE.contains(&block) && !self.shown.insert(block) => {
                self.notice(at, NoticeOf::Later(block.as_str()));
                None
            }
            None => {
                self.notice(at, NoticeOf::Type(word.into()));
                None
            }
            known => known,
        }
    }

    /// The row, column or stack `node`, by its `kind`.
    fn group(&mut self, kind: &str, node: &mut NodeFields<'t>, site: &Site) -> Read<WrittenHolds> {
        let value = node.take("children").ok_or_else(|| node.missing("children"))?;
        let children = value.list().filter(|list| !list.is_empty());
        let children = children.ok_or_else(|| node.wrong("children", value, says::takes_nodes))?;
        let (mut nodes, mut names) = (Vec::new(), Vec::new());
        for (i, child) in children.iter().enumerate() {
            let among = Among { is_first: i == 0, is_last: i + 1 == children.len() };
            let within = Within::a(kind, among);
            let path = format!("{}.children[{i}]", site.path);
            nodes.extend(self.node(*child, &Site { path, depth: site.depth + 1, within })?);
            names.extend(named_in(*child));
        }
        Ok(match kind {
            "row" => WrittenHolds::Row(nodes),
            "column" => WrittenHolds::Column(nodes),
            _ => {
                let first = self.first_of(node, &names)?;
                let switcher = node.read("switcher", one_of(fields::SWITCHERS), fields::switcher)?;
                WrittenHolds::Stack { nodes, first, switcher: switcher.unwrap_or(SwitcherAt::Top) }
            }
        })
    }

    /// Which of the nodes `names` a stack shows at first.
    fn first_of(&self, stack: &mut NodeFields<'t>, names: &[String]) -> Read<Option<NodeId>> {
        let Some(value) = stack.take("first") else { return Ok(None) };
        let first = fields::id(value).ok_or_else(|| stack.wrong("first", value, says::takes_id))?;
        if !names.contains(&first) {
            return Err(self.at(value, stack.path_of("first"), Wrong::no_such_child(&first)));
        }
        Ok(Some(first.as_str().into()))
    }

    /// What floats over `node`.
    fn floats(&mut self, node: &mut NodeFields<'t>, site: &Site) -> Read<Vec<WrittenFloat>> {
        let Some(value) = node.take("floats") else { return Ok(Vec::new()) };
        let entries = value.list().ok_or_else(|| node.wrong("floats", value, says::takes_nodes))?;
        let site = |i| Site { path: format!("{}.floats[{i}]", site.path), depth: site.depth + 1, within: Within::Over };
        let float = |(i, entry)| self.float(entry, &site(i)).transpose();
        entries.into_iter().enumerate().filter_map(float).collect()
    }

    /// The node `value`, which floats over another: none if this version
    /// doesn't draw it.
    fn float(&mut self, value: Value<'t>, site: &Site) -> Read<Option<WrittenFloat>> {
        let mut place = self.open(value, &site.path)?;
        let at = place.read("at", one_of(fields::PLACES), fields::place)?.unwrap_or((Near::Middle, Near::Middle));
        let from = from(&mut place)?;
        let width = place.read("width", says::takes_extent, fields::extent)?;
        let height = place.read("height", says::takes_extent, fields::extent)?;
        // It needs a size only where this version draws it.
        let Some(node) = self.node(value, site)? else { return Ok(None) };
        let width = width.ok_or_else(|| place.missing("width"))?;
        let height = height.ok_or_else(|| place.missing("height"))?;
        Ok(Some(WrittenFloat { node, at, from, width, height }))
    }
}

/// What a field that takes one of `words` can be.
fn one_of(words: &[&str]) -> impl Fn() -> Message {
    let words: Vec<String> = words.iter().map(|word| format!("\"{word}\"")).collect();
    let words = words.join(", ");
    move || says::takes_one_of(Theirs::code(words.clone()))
}

/// How far `place` is from the edges it is at.
fn from(place: &mut NodeFields) -> Read<(f32, f32)> {
    let mut read = |field| place.read(field, says::takes_pixels, fields::pixels);
    Ok((read("x")?.unwrap_or(0.0), read("y")?.unwrap_or(0.0)))
}

/// The name a file gives `node`, if it gives one.
fn named_in(node: Value) -> Option<String> {
    let (_, id) = node.fields()?.into_iter().find(|(name, _)| name == "id")?;
    fields::id(id)
}

/// What `node`, which `holds` that, says of what it draws.
fn draws(node: &mut NodeFields, holds: &WrittenHolds) -> Read<WrittenDraws> {
    let mut draws = WrittenDraws::default();
    match holds {
        WrittenHolds::Row(_) | WrittenHolds::Column(_) => {
            draws.card = node.read("card", says::takes_switch, Value::switch)?;
            if matches!(holds, WrittenHolds::Column(_)) {
                draws.head = node.read("head", says::takes_head, fields::head)?.unwrap_or_default();
            }
        }
        WrittenHolds::Block(Block::Machines) => {
            draws.without_folders = node.read("folders", says::takes_switch, Value::switch)? == Some(false);
        }
        WrittenHolds::Block(Block::Agents) => {
            draws.every_agent = node.read("lists", one_of(fields::LISTS), fields::every_agent)?;
        }
        WrittenHolds::Block(Block::Terminal) => {
            draws.shows_chosen = node.read("shows", one_of(fields::SHOWS), fields::shows_chosen)?.unwrap_or(false);
        }
        WrittenHolds::Block(_) | WrittenHolds::Stack { .. } => {}
    }
    Ok(draws)
}
