//! How a node is along the row or column it is in, and in narrow windows.

use super::super::json::Value;
use super::super::{Along, Distance, Least, Padding, Wrong, fields};
use super::node_fields::NodeFields;
use super::{Among, Read, Reader, Within, one_of};
use crate::language::messages::layouts as says;
use crate::model::blocks::{Block, Length, Narrow, Side};

/// The most widths a node changes under.
pub(in super::super) const MOST_NARROW: usize = 16;

impl<'t> Reader<'t> {
    pub(super) fn padding(&self, node: &mut NodeFields<'t>, within: Within) -> Read<Padding> {
        let left_out = match within {
            Within::Window => {
                let inset = Some(Distance::Inset);
                Padding { left: inset, top: inset, right: inset, bottom: inset }
            }
            _ => Padding::default(),
        };
        Ok(node.read("padding", says::takes_padding, fields::padding)?.unwrap_or(left_out))
    }

    /// How `node` is along the row or column it is in.
    pub(super) fn along(&self, node: &mut NodeFields<'t>, within: Within) -> Read<Along> {
        let among = match within {
            Within::Row(among) | Within::Column(among) => among,
            // A stack goes by the least of what is in it.
            Within::Stack => {
                let least = node.read("min", says::takes_least, fields::least)?;
                return Ok(Along { least, ..Along::default() });
            }
            Within::Window | Within::Over => return Ok(Along::default()),
        };
        self.sibling(node, within, among)
    }

    fn sibling(&self, node: &mut NodeFields<'t>, within: Within, among: Among) -> Read<Along> {
        let (least, most) = bounds(node)?;
        Ok(Along {
            size: self.size(node, within)?,
            least,
            most,
            gap: gap(node, among)?,
            edge: self.edge(node, within, among)?,
            without_room: node.read("if-no-room", says::takes_no_room, fields::without_room)?,
            priority: node.read("priority", says::takes_priority, fields::priority)?,
            folded: node.read("folded", says::takes_switch, Value::switch)?,
        })
    }

    /// A `size`: its content's only where that has a length.
    fn size(&self, node: &mut NodeFields<'t>, within: Within) -> Read<Option<Length>> {
        let has_rows = matches!(within, Within::Column(_)) && node.kind().is_some_and(Block::has_content_height);
        let allowed = |size: &Length| has_rows || !matches!(size, Length::Content { .. });
        node.read("size", says::takes_size, |value| fields::size(value).filter(allowed))
    }

    /// The side of `node` that is dragged: one with a sibling beside it.
    fn edge(&self, node: &mut NodeFields<'t>, within: Within, among: Among) -> Read<Option<Side>> {
        let words = if matches!(within, Within::Row(_)) { fields::ACROSS } else { fields::DOWN };
        let Some(value) = node.take("drag-edge") else { return Ok(None) };
        let edge = value.word().filter(|word| words.contains(&word.as_str())).and_then(|word| fields::edge(&word));
        let edge = edge.ok_or_else(|| node.wrong("drag-edge", value, one_of(words)))?;
        let at_start = matches!(edge, Side::Left | Side::Top);
        if (at_start && among.is_first) || (!at_start && among.is_last) {
            return Err(self.at(value, node.path_of("drag-edge"), Wrong::nothing_beside(&node.name())));
        }
        Ok(Some(edge))
    }

    /// What `node` is instead in narrow windows.
    pub(super) fn narrow(&self, node: &mut NodeFields<'t>, within: Within) -> Read<Vec<Narrow>> {
        let Some(value) = node.take("narrow") else { return Ok(Vec::new()) };
        let entries = value.list().filter(|list| list.len() <= MOST_NARROW);
        let entries = entries.ok_or_else(|| node.wrong("narrow", value, says::takes_narrow))?;
        let entry = |(i, entry)| self.narrowed(entry, &node.path_of(&format!("narrow[{i}]")), node, within);
        entries.into_iter().enumerate().map(entry).collect()
    }

    /// `entry`, at `path`, one of what `node` is in narrow windows.
    fn narrowed(&self, entry: Value<'t>, path: &str, node: &NodeFields<'t>, within: Within) -> Read<Narrow> {
        let mut entry = self.open(entry, path)?.about(node);
        let below = entry.read("below", says::takes_width, fields::width)?.ok_or_else(|| entry.missing("below"))?;
        let mut narrow = Narrow { below, ..Narrow::default() };
        narrow.hidden = entry.read("hidden", says::takes_switch, Value::switch)?;
        self.narrowed_size(&mut narrow, &mut entry, within)?;
        entry.nothing_left(says::takes_narrow)?;
        Ok(narrow)
    }

    /// Take in how large `entry` makes its node, by what that is `within`.
    fn narrowed_size(&self, narrow: &mut Narrow, entry: &mut NodeFields<'t>, within: Within) -> Read<()> {
        match within {
            Within::Over => {
                narrow.width = entry.read("width", says::takes_extent, fields::extent)?;
                narrow.height = entry.read("height", says::takes_extent, fields::extent)?;
            }
            Within::Row(_) | Within::Column(_) => {
                narrow.size = self.size(entry, within)?;
                narrow.folded = entry.read("folded", says::takes_switch, Value::switch)?;
            }
            Within::Window | Within::Stack => {}
        }
        Ok(())
    }
}

/// The `gap` before `node`: what comes first has nothing to be apart from.
fn gap(node: &mut NodeFields, among: Among) -> Read<Option<Distance>> {
    if among.is_first { Ok(None) } else { node.read("gap", says::takes_gap, fields::distance) }
}

/// The `min` and the `max` of `node`.
fn bounds(node: &mut NodeFields) -> Read<(Option<Least>, Option<Least>)> {
    let least = node.read("min", says::takes_least, fields::least)?;
    let most = node.read("max", says::takes_least, fields::least)?;
    if least.zip(most).is_some_and(|(least, most)| is_over(least, most)) {
        return Err(node.mistake(Wrong::least_over_most(&node.name())));
    }
    Ok((least, most))
}

/// Whether `least` is more than `most`, where both are measured alike.
fn is_over(least: Least, most: Least) -> bool {
    match (least, most) {
        (Least::Whole(least), Least::Whole(most)) | (Least::Inside(least), Least::Inside(most)) => least > most,
        _ => false,
    }
}
