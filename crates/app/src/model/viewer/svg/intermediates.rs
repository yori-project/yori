//! Preflight layout drawings before resvg allocates any pixels. Count
//! each use of a paint, since a shared pattern is rasterised at each use.
use super::super::image::{MAX_IMAGE_ALLOC, MAX_IMAGE_DIM};
use resvg::tiny_skia::Transform;
use resvg::usvg::{Group, Node, Paint, Tree};

pub(super) fn check(tree: &Tree, transform: Transform) -> Option<()> {
    let size = tree.size();
    let (w, h) = (size.width().ceil() as u32, size.height().ceil() as u32);
    if w > MAX_IMAGE_DIM
        || h > MAX_IMAGE_DIM
        || u64::from(w) * u64::from(h) > MAX_IMAGE_ALLOC / 4
        || !transform.is_valid()
    {
        return None;
    }
    if !tree.filters().is_empty() || !tree.masks().is_empty() || !tree.clip_paths().is_empty() {
        return None;
    }
    Budget(MAX_IMAGE_ALLOC).nodes(tree.root(), transform)
}

struct Budget(u64);

impl Budget {
    fn nodes(&mut self, parent: &Group, transform: Transform) -> Option<()> {
        for child in parent.children() {
            match child {
                Node::Group(group) => self.group(group, transform.pre_concat(group.transform()))?,
                Node::Path(path) => {
                    if let Some(fill) = path.fill() {
                        self.paint(fill.paint(), transform)?;
                    }
                    if let Some(stroke) = path.stroke() {
                        self.paint(stroke.paint(), transform)?;
                    }
                }
                Node::Image(_) | Node::Text(_) => return None,
            }
        }
        Some(())
    }

    fn group(&mut self, group: &Group, transform: Transform) -> Option<()> {
        if !group.should_isolate() {
            return self.nodes(group, transform);
        }
        // resvg expands each edge by two pixels for antialiasing. Inside
        // the layer it shifts the origin, so allow only direct paths.
        let bounds = group.layer_bounding_box().transform(transform)?;
        self.charge(bounds.width().ceil() + 4., bounds.height().ceil() + 4.)?;
        if group.children().iter().any(|child| matches!(child, Node::Group(_))) {
            return None;
        }
        self.nodes(group, transform)
    }

    fn paint(&mut self, paint: &Paint, transform: Transform) -> Option<()> {
        let Paint::Pattern(tile) = paint else { return Some(()) };
        let (x, y) = transform.pre_concat(tile.transform()).get_scale();
        self.charge((tile.rect().width() * x).round(), (tile.rect().height() * y).round())?;
        self.nodes(tile.root(), Transform::from_scale(x, y))
    }

    fn charge(&mut self, w: f32, h: f32) -> Option<()> {
        let allowed = 1.0..=MAX_IMAGE_DIM as f32;
        if !allowed.contains(&w) || !allowed.contains(&h) {
            return None;
        }
        self.0 = self.0.checked_sub(4 * w as u64 * h as u64)?;
        Some(())
    }
}
