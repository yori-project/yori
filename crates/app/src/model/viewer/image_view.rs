//! Where a viewer's image or SVG preview is looked at: its zoom and its pan,
//! held so the picture never leaves the pane.

/// The zooms its controls step through.
const ZOOM_STEPS: [f32; 9] = [0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 8.0];
/// The room Fit leaves around the picture, both sides together.
const FIT_PADDING: f32 = 24.0;

/// A width and height in logical pixels.
type Room = (f32, f32);
/// An image's natural width and height.
type Natural = (u32, u32);

/// Zoom mode for an image or SVG preview.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ImageZoom {
    /// Fit inside the pane viewport, capped at 100% so small icons stay crisp.
    Fit,
    /// Explicit zoom factor (`0.25`..=`8.0`).
    Scale(f32),
}

/// Interactive zoom and pan viewport state for an image or SVG preview.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageView {
    /// Active zoom mode.
    pub zoom: ImageZoom,
    /// Pan offset in logical pixels from the centred position, as last asked
    /// for: [`ImageView::shown_pan`] is what is drawn.
    pan: (f32, f32),
}

impl Default for ImageView {
    fn default() -> ImageView {
        ImageView { zoom: ImageZoom::Fit, pan: (0.0, 0.0) }
    }
}

impl ImageView {
    /// How far it was last asked to be moved from the centre, in logical pixels.
    pub fn pan(&self) -> (f32, f32) {
        self.pan
    }

    /// Compute the rendered scale for natural image size `(iw, ih)` inside
    /// viewport `(vw, vh)`.
    pub fn effective_scale(&self, (vw, vh): Room, (iw, ih): Natural) -> f32 {
        match self.zoom {
            ImageZoom::Scale(s) => s,
            ImageZoom::Fit => {
                if iw == 0 || ih == 0 || vw <= 0.0 || vh <= 0.0 {
                    return 1.0;
                }
                let rw = (vw - FIT_PADDING).max(16.0) / iw as f32;
                let rh = (vh - FIT_PADDING).max(16.0) / ih as f32;
                rw.min(rh).min(1.0)
            }
        }
    }

    /// Zoom in to the next step past the scale it is drawn at.
    pub fn zoom_in(&mut self, view: Room, img: Natural) {
        let now = self.effective_scale(view, img);
        if let Some(next) = ZOOM_STEPS.into_iter().find(|step| *step > now * 1.001) {
            self.zoom_to(ImageZoom::Scale(next), view, img);
        }
    }

    /// Zoom out to the next step below the scale it is drawn at.
    pub fn zoom_out(&mut self, view: Room, img: Natural) {
        let now = self.effective_scale(view, img);
        if let Some(next) = ZOOM_STEPS.into_iter().rev().find(|step| *step < now * 0.999) {
            self.zoom_to(ImageZoom::Scale(next), view, img);
        }
    }

    /// Between Fit and 100%: 100% from Fit, Fit from any other zoom.
    pub fn toggle_fit(&mut self, view: Room, img: Natural) {
        let to = if self.zoom == ImageZoom::Fit { ImageZoom::Scale(1.0) } else { ImageZoom::Fit };
        self.zoom_to(to, view, img);
    }

    /// Pan by `by` logical pixels, no further than the picture's edges.
    pub fn pan_by(&mut self, by: (f32, f32), view: Room, img: Natural) {
        let (x, y) = self.shown_pan(view, img);
        self.pan = (x + by.0, y + by.1);
        self.pan = self.shown_pan(view, img);
    }

    /// The offset it is drawn at from the middle of the pane: along a side
    /// where the picture fits, none; else at most to the picture's edge.
    pub fn shown_pan(&self, view: Room, img: Natural) -> (f32, f32) {
        let scale = self.effective_scale(view, img);
        let held = |pan: f32, room: f32, side: u32| {
            let past = ((side as f32 * scale - room) / 2.0).max(0.0);
            pan.clamp(-past, past)
        };
        (held(self.pan.0, view.0, img.0), held(self.pan.1, view.1, img.1))
    }

    /// Zoom to `zoom`, keeping what is in the middle of the pane there.
    fn zoom_to(&mut self, zoom: ImageZoom, view: Room, img: Natural) {
        let (before, (x, y)) = (self.effective_scale(view, img), self.shown_pan(view, img));
        self.zoom = zoom;
        let grown = self.effective_scale(view, img) / before;
        self.pan = (x * grown, y * grown);
        self.pan = self.shown_pan(view, img);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Room = (400.0, 300.0);

    #[test]
    fn fit_shrinks_a_large_picture_and_never_grows_a_small_one() {
        let view = ImageView::default();
        assert_eq!(view.effective_scale(VIEW, (32, 32)), 1.0);
        assert_eq!(view.effective_scale(VIEW, (3760, 100)), 0.1);
    }

    #[test]
    fn zooming_steps_through_the_listed_zooms_and_stops_at_the_ends() {
        let mut view = ImageView::default();
        let img = (3760, 100);
        let mut seen = Vec::new();
        for _ in 0..10 {
            view.zoom_in(VIEW, img);
            seen.push(view.effective_scale(VIEW, img));
        }
        assert_eq!(seen, [0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 8.0, 8.0]);
        for _ in 0..10 {
            view.zoom_out(VIEW, img);
        }
        assert_eq!(view.zoom, ImageZoom::Scale(0.25));
    }

    #[test]
    fn the_zoom_pill_goes_between_fit_and_the_natural_size() {
        let (mut view, img) = (ImageView::default(), (3760, 100));
        view.toggle_fit(VIEW, img);
        assert_eq!(view.zoom, ImageZoom::Scale(1.0));
        view.toggle_fit(VIEW, img);
        assert_eq!(view.zoom, ImageZoom::Fit);
        view.zoom_in(VIEW, img);
        view.toggle_fit(VIEW, img);
        assert_eq!(view.zoom, ImageZoom::Fit, "from any zoom, back to Fit");
    }

    #[test]
    fn panning_stops_at_the_pictures_edges() {
        let mut view = ImageView { zoom: ImageZoom::Scale(1.0), ..ImageView::default() };
        let img = (1000, 200);
        view.pan_by((5000.0, 5000.0), VIEW, img);
        assert_eq!(view.shown_pan(VIEW, img), (300.0, 0.0), "to its left edge; it fits the other way");
        view.pan_by((-10.0, 0.0), VIEW, img);
        assert_eq!(view.shown_pan(VIEW, img), (290.0, 0.0), "what was asked for past the edge is forgotten");
        assert_eq!(view.shown_pan((1200.0, 300.0), img), (0.0, 0.0), "in a pane it fits in, it is centred");
    }

    #[test]
    fn zooming_out_brings_a_panned_picture_back_into_the_pane() {
        let mut view = ImageView { zoom: ImageZoom::Scale(2.0), ..ImageView::default() };
        let img = (400, 300);
        view.pan_by((200.0, 150.0), VIEW, img);
        view.zoom_out(VIEW, img);
        assert_eq!(view.shown_pan(VIEW, img), (100.0, 75.0));
        view.zoom_out(VIEW, img);
        assert_eq!(view.shown_pan(VIEW, img), (0.0, 0.0));
    }
}
