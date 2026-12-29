//! What each layer of a window draws, found once for a frame: its nodes, and
//! those of the blocks a window draws one of.

use crate::model::blocks::{Block, Place, Places, Spot};

/// The blocks a window draws once, wherever its layout first shows them.
const ONCE: [Block; 4] = [Block::Tabs, Block::Chat, Block::Shells, Block::Extension];

/// A float with what is in it, or all that is in none.
#[derive(Default)]
pub(in crate::ui) struct Layer<'p> {
    /// Its nodes, each before what is in it.
    pub(in crate::ui) nodes: Vec<&'p Place>,
    once: Vec<(Block, &'p Place, Spot)>,
}

impl Layer<'_> {
    /// Where the window's one `block` is, if that is in this layer.
    pub(super) fn open(&self, block: Block) -> Option<(&Place, Spot)> {
        self.once.iter().find(|(of, ..)| *of == block).map(|(_, place, spot)| (*place, *spot))
    }
}

/// The layers of `places`, each drawn over those before.
pub(super) fn layers(places: &Places) -> Vec<Layer<'_>> {
    let last = places.drawn.iter().map(|place| place.layer).max().unwrap_or(0);
    let mut layers: Vec<Layer> = (0..=last).map(|_| Layer::default()).collect();
    for place in &places.drawn {
        layers[usize::from(place.layer)].nodes.push(place);
    }
    for block in ONCE {
        if let Some((place, spot)) = places.open(block).next() {
            layers[usize::from(place.layer)].once.push((block, place, spot));
        }
    }
    layers
}
