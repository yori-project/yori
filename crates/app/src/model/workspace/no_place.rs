//! What a person asked for that this window's layout has no block for: said
//! on the layout's card, before anything is started or changed.

#[cfg(test)]
mod tests;

use super::super::blocks::Block;
use super::super::layout::WindowId;
use super::super::layout_card::{Asked, CardAbout, LayoutCard};
use super::Workspace;
use crate::language::Said;

impl Workspace {
    /// Whether this window's layout has the block `asked` needs, folded or
    /// not; else its card says so, and so does the refusal.
    pub fn place_for(&mut self, asked: Asked) -> Result<(), Said> {
        self.place_in(self.layout.current(), asked)
    }

    /// As [`Workspace::place_for`], for a place in `window`: this window's
    /// card says it has none.
    pub(super) fn place_in(&mut self, window: WindowId, asked: Asked) -> Result<(), Said> {
        if self.has_block(window, asked.needs) {
            if window == self.layout.current() && self.win().tree.is_some() {
                self.reveal_stacked(asked.needs);
            }
            return Ok(());
        }
        let layout = self.view_of(window).map_or_else(String::new, |view| view.layout.showing().to_string());
        let text = self.layouts.text_of(&layout);
        let card = LayoutCard { layout, text, about: CardAbout::NoPlace(asked) };
        let why = card.title();
        self.win_mut().layout_card = Some(card);
        self.version += 1;
        Err(why)
    }

    /// Whether `window`'s layout has a block of the kind `block`. One in a
    /// hidden part of it is as if it weren't there.
    pub(super) fn has_block(&self, window: WindowId, block: Block) -> bool {
        self.view_of(window).is_some_and(|view| self.first_block_in(view, block).is_some())
    }

    /// Whether this window's card says `why` already, so the footer needn't.
    pub(super) fn is_on_the_card(&self, why: &Said) -> bool {
        self.win().layout_card.as_ref().is_some_and(|card| card.title() == *why)
    }
}
