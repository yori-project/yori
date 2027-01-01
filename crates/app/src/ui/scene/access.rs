//! Inline access decisions keep their drawing order and hit order together.
//! Later floats may draw anywhere, so publish both only after the last layer.
use super::{Hit, Item, Rect, Scene, clip};

use crate::model::blocks::{Block, Spot};
use crate::ui::{chrome, panel, text::Fonts};

#[derive(Clone, Debug, Default)]
pub(in crate::ui) struct Access {
    items: Vec<Item>,
    hits: Vec<Hit>,
}

impl Scene {
    pub(in crate::ui) fn trusted(&mut self, bounds: Rect, draw: impl FnOnce(&mut Scene)) {
        let (items, hits) = (self.items.len(), self.hits.len());
        draw(self);
        // Two overlapping questions cannot leave a partly covered action live.
        self.access.hits.retain(|h| clip(h.rect, bounds).is_none());
        self.access.items.extend(self.items.drain(items..));
        self.access.hits.extend(self.hits.drain(hits..).filter_map(|mut h| {
            h.rect = clip(h.rect, bounds)?;
            Some(h)
        }));
    }

    pub(super) fn finish_access(&mut self) {
        self.items.append(&mut self.access.items);
        self.hits.append(&mut self.access.hits);
    }

    pub(super) fn extension_layer(&mut self, layer: &super::Layer, frame: &super::Frame, fonts: &mut Fonts) {
        let Some((node, extension)) = layer.open(Block::Extension) else { return };
        let look = frame.look.in_node(&node.id);
        let card = in_the_window(extension, chrome::look_numbers(look.theme).inset);
        let panel = &frame.w.win().panel;
        let mut draw = |s: &mut Scene| panel::draw(s, panel, card, &look, fonts);
        if panel.access {
            self.trusted(card, draw);
        } else {
            draw(self);
        }
    }
}
/// A card whose part of the window ends before it does, back in the window,
/// `inset` from its side.
fn in_the_window(spot: Spot, inset: f32) -> Rect {
    let end = spot.slot.right();
    if spot.content.x + spot.content.w <= end {
        return spot.content;
    }
    let w = spot.content.w.min(end - inset).max(0.0);
    Rect { x: end - inset - w, w, ..spot.content }
}
