//! Drawing fields depend on the kind of block or group.

use super::{Block, NodeFields, NoticeOf, Read, Reader, Value, WrittenDraws, WrittenHolds, fields, one_of, says};

impl Reader<'_> {
    /// Only one terminal block can show the agent picked in this window.
    pub(super) fn draws(&mut self, node: &mut NodeFields, holds: &WrittenHolds) -> Read<Option<WrittenDraws>> {
        let mut draws = WrittenDraws::default();
        match holds {
            WrittenHolds::Row(_) | WrittenHolds::Column(_) => {
                draws.card = node.read("card", says::takes_switch, Value::switch)?;
                if matches!(holds, WrittenHolds::Column(_)) {
                    draws.head = node.read("head", says::takes_head, fields::head)?.unwrap_or_default();
                }
            }
            WrittenHolds::Block(block) => {
                read_block(node, *block, &mut draws)?;
                if *block == Block::Terminal && !draws.shows_chosen && !self.shown.insert(*block) {
                    self.notice(node.whole, NoticeOf::Later(block.as_str()));
                    return Ok(None);
                }
            }
            WrittenHolds::Stack { .. } => {}
        }
        Ok(Some(draws))
    }
}

fn read_block(node: &mut NodeFields, block: Block, draws: &mut WrittenDraws) -> Read<()> {
    match block {
        Block::Machines => {
            draws.without_folders = node.read("folders", says::takes_switch, Value::switch)? == Some(false);
        }
        Block::Agents => {
            draws.every_agent = node.read("lists", one_of(fields::LISTS), fields::every_agent)?;
        }
        Block::Terminal => {
            draws.shows_chosen = node.read("shows", one_of(fields::SHOWS), fields::shows_chosen)?.unwrap_or(false);
        }
        _ => {}
    }
    Ok(())
}
