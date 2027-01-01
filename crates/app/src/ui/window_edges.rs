//! Native resize handles above the layout.
use super::scene::{Scene, Target};
use crate::model::blocks::{Block, Place, Spot};
use crate::model::workspace::Workspace;
use crate::model::{keymap::Platform, layout::Rect, layouts::window::Bar};
use winit::window::ResizeDirection;

const EDGE: f32 = 6.;
const CORNER: f32 = 12.;

pub(super) fn add(scene: &mut Scene, platform: Platform, bar: Bar) {
    if platform == Platform::Mac || bar == Bar::Shown {
        return;
    }
    use ResizeDirection::*;
    let (w, h) = scene.size;
    for (direction, rect) in [
        (West, Rect::new(0., 0., EDGE, h)),
        (East, Rect::new(w - EDGE, 0., EDGE, h)),
        (North, Rect::new(0., 0., w, EDGE)),
        (South, Rect::new(0., h - EDGE, w, EDGE)),
        (NorthWest, Rect::new(0., 0., CORNER, CORNER)),
        (NorthEast, Rect::new(w - CORNER, 0., CORNER, CORNER)),
        (SouthWest, Rect::new(0., h - CORNER, CORNER, CORNER)),
        (SouthEast, Rect::new(w - CORNER, h - CORNER, CORNER, CORNER)),
    ] {
        scene.unnamed_area(rect, Target::ResizeWindow(direction));
    }
}

/// Put movement above a custom strip and beside macOS's window buttons
/// behind every block, so a column head above the strip still takes clicks.
pub(super) fn movement(s: &mut Scene, w: &Workspace) {
    if s.kind.bar == Bar::Hidden {
        return;
    }
    let strip =
        s.places.open(Block::Tabs).find_map(|(place, spot)| place.draws.pieces.is_some().then_some(spot.content));
    if let Some(band) = strip.filter(|band| band.y > 0.) {
        s.unnamed_area(Rect { y: 0., h: band.y, ..band }, Target::MoveWindow);
    }
    let Some(room) = crate::model::sidebar_top::buttons_room(w.win()) else { return };
    if s.places.drawn.iter().all(|place| place.draws.head.is_empty()) {
        s.unnamed_area(Rect { w: s.size.0, ..room }, Target::MoveWindow);
    }
}

/// Gaps belong to the margins of the adjoining slots. Register these
/// before the controls and drag edges of the same layer.
pub(super) fn moving_areas(scene: &mut Scene, nodes: &[&Place]) {
    if scene.kind.bar == Bar::Shown {
        return;
    }
    for place in nodes {
        let Some(Spot { slot, content, .. }) = place.open() else { continue };
        if place.block == Some(Block::Empty) {
            scene.unnamed_area(slot, Target::MoveWindow);
            continue;
        }
        for rect in [
            Rect { h: content.y - slot.y, ..slot },
            Rect { y: content.bottom(), h: slot.bottom() - content.bottom(), ..slot },
            Rect { w: content.x - slot.x, ..slot },
            Rect { x: content.right(), w: slot.right() - content.right(), ..slot },
        ] {
            if rect.w > 0. && rect.h > 0. {
                scene.unnamed_area(rect, Target::MoveWindow);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ResizeDirection::*;
    #[test]
    fn handles_beat_blocks_only_on_frameless_non_mac_windows() {
        for (platform, bar) in
            [(Platform::Mac, Bar::Hidden), (Platform::Other, Bar::Shown), (Platform::Other, Bar::Hidden)]
        {
            let mut scene = Scene { size: (100., 80.), ..Scene::default() };
            scene.unnamed_area(Rect::new(0., 0., 100., 80.), Target::Jump);
            add(&mut scene, platform, bar);
            for (x, y, edge) in [
                (11., 11., NorthWest),
                (88., 11., NorthEast),
                (88., 68., SouthEast),
                (11., 68., SouthWest),
                (12., 5., North),
                (94., 12., East),
                (50., 74., South),
                (5., 45., West),
            ] {
                let want = if platform == Platform::Other && bar == Bar::Hidden {
                    Target::ResizeWindow(edge)
                } else {
                    Target::Jump
                };
                assert_eq!(scene.hit(x, y).unwrap().target, want, "{x} {y}");
            }
            for (x, y) in [(6., 40.), (50., 6.), (93., 50.), (50., 73.), (12., 12.)] {
                assert_eq!(scene.hit(x, y).unwrap().target, Target::Jump);
            }
        }
    }
}
