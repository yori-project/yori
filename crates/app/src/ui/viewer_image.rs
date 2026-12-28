//! GPU canvas rendering for raster images and SVG previews inside a viewer
//! pane, plus surface texture lifecycle management (`Gpu::surfaces`).

use super::App;
use super::drag::Drag;
use super::scene::{Item, Look, Scene};
use crate::model::layout::{PaneId, Rect};
use crate::model::theme::Rgba;
use crate::model::viewer::Viewer;
use std::collections::HashSet;

const CHECKER_TILE: f32 = 10.0;
const MAX_CHECKER_TILES: usize = 64;

/// Draw an active raster image or SVG preview inside `inner`. Returns `true`
/// if an image surface was drawn.
pub(super) fn draw(s: &mut Scene, look: &Look, v: &Viewer, inner: Rect) -> bool {
    let Some(surf) = v.active_surface() else { return false };
    let scale = v.image_view.effective_scale((inner.w, inner.h), (surf.width, surf.height));
    let draw_w = (surf.width as f32 * scale).max(1.0);
    let draw_h = (surf.height as f32 * scale).max(1.0);
    let pan = v.image_view.shown_pan((inner.w, inner.h), (surf.width, surf.height));
    let x = inner.x + (inner.w - draw_w) / 2.0 + pan.0;
    let y = inner.y + (inner.h - draw_h) / 2.0 + pan.1;
    let img_rect = Rect::new(x.round(), y.round(), draw_w.round(), draw_h.round());

    s.items.push(Item::Clip(Some(inner)));
    if surf.has_alpha {
        draw_checkerboard(s, look, img_rect, inner);
    }
    s.items.push(Item::Surface { id: surf.surface_id, rect: img_rect, radius: 0.0 });
    s.boxed(img_rect, Rgba::default(), look.theme.ui.border.with_alpha(0.6), 1.0, 0.0);
    s.items.push(Item::Clip(None));
    true
}

fn draw_checkerboard(s: &mut Scene, look: &Look, rect: Rect, clip: Rect) {
    let Some(vis) = super::scene::clip(rect, clip) else { return };
    let cols = ((vis.w / CHECKER_TILE).ceil() as usize).clamp(1, MAX_CHECKER_TILES);
    let rows = ((vis.h / CHECKER_TILE).ceil() as usize).clamp(1, MAX_CHECKER_TILES);
    let tile_w = (vis.w / cols as f32).max(CHECKER_TILE);
    let tile_h = (vis.h / rows as f32).max(CHECKER_TILE);
    let light = look.theme.ui.selected.with_alpha(0.55);
    let dark = look.theme.ui.pane;
    s.rect(vis, dark, 0.0);
    for r in 0..rows {
        let ty = vis.y + r as f32 * tile_h;
        let th = tile_h.min(vis.bottom() - ty);
        if th <= 0.0 {
            break;
        }
        for c in 0..cols {
            if (r + c) % 2 != 0 {
                continue;
            }
            let tx = vis.x + c as f32 * tile_w;
            let tw = tile_w.min(vis.right() - tx);
            if tw <= 0.0 {
                break;
            }
            s.rect(Rect::new(tx, ty, tw, th), light, 0.0);
        }
    }
}

impl App {
    /// The picture in `pane`, dragged from `last` to the pointer.
    pub(super) fn image_dragged(&mut self, pane: PaneId, last: (f32, f32)) {
        let to = self.ui().pointer;
        self.pan_viewer(pane, (to.0 - last.0, to.1 - last.1));
        self.ui_mut().drag = Some(Drag::ImagePan { pane, last: to });
        self.redraw();
    }

    /// Keep on the GPU the pictures in view in any window, and no other: a
    /// hidden tab's goes, to be uploaded again when it is shown.
    pub(super) fn sync_viewer_surfaces(&mut self) {
        let Some(gpu) = self.gpu.as_mut() else { return };
        let mut live = HashSet::new();
        for pane in &self.workspace.shown_panes() {
            let Some(surf) = self.workspace.viewers.get(pane).and_then(|v| v.active_surface()) else { continue };
            live.insert(surf.surface_id);
            if self.viewer_surfaces.insert(surf.surface_id) {
                gpu.upload_surface(surf.surface_id, surf.raster_w, surf.raster_h, surf.bgra);
            }
        }
        let stale: Vec<u64> = self.viewer_surfaces.iter().copied().filter(|id| !live.contains(id)).collect();
        for id in stale {
            self.viewer_surfaces.remove(&id);
            gpu.remove_surface(id);
        }
    }
}
