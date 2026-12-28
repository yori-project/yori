//! Post-parse SVG tree bounds (defense in depth over [`super::xml`]): checks
//! what `resvg`/`usvg` actually resolved for filters, masks, clip paths,
//! dashed strokes, and bounding boxes.

use super::{
    MAX_BLUR_STD_DEV, MAX_CLIP_DEPTH, MAX_FILTER_PRIMITIVES, MAX_FILTERED, MAX_MASKED, MAX_TOTAL_FILTER_PRIMITIVES,
    REACH,
};
use resvg::usvg;

#[derive(Default)]
struct TreeCounts {
    filtered: usize,
    masked: usize,
    primitives: usize,
}

struct GroupItem<'a> {
    group: &'a usvg::Group,
    clips: usize,
    in_mask: bool,
}

/// Check the parsed `usvg::Tree` against the SVG bounds.
pub(in crate::model::icon) fn check_tree(tree: &usvg::Tree) -> Result<(), String> {
    let size = tree.size();
    let within = |r: usvg::Rect| within_reach(r, size.width(), size.height());
    let mut counts = TreeCounts::default();
    check_defs(tree, &within, &mut counts)?;
    let mut stack = initial_groups(tree);
    while let Some(item) = stack.pop() {
        check_group_filters(item.group, item.in_mask, &within, &mut counts)?;
        check_group_mask(&item, &mut stack, &mut counts)?;
        check_group_clips(&item, &mut stack)?;
        check_group_children(&item, &within, &mut stack)?;
    }
    Ok(())
}

fn within_reach(r: usvg::Rect, w: f32, h: f32) -> bool {
    r.left() >= -REACH * w && r.top() >= -REACH * h && r.right() <= (REACH + 1.0) * w && r.bottom() <= (REACH + 1.0) * h
}

fn check_defs(tree: &usvg::Tree, within: &impl Fn(usvg::Rect) -> bool, counts: &mut TreeCounts) -> Result<(), String> {
    for filter in tree.filters() {
        check_filter(filter, within, &mut counts.primitives)?;
    }
    if tree.masks().iter().any(|m| m.mask().is_some()) {
        return Err("a mask of it is masked itself".into());
    }
    Ok(())
}

fn initial_groups(tree: &usvg::Tree) -> Vec<GroupItem<'_>> {
    let mut groups = vec![GroupItem { group: tree.root(), clips: 0, in_mask: false }];
    groups.extend(tree.clip_paths().iter().map(|c| GroupItem { group: c.root(), clips: 1, in_mask: false }));
    groups.extend(tree.masks().iter().map(|m| GroupItem { group: m.root(), clips: 0, in_mask: true }));
    groups
}

fn check_group_filters(
    group: &usvg::Group,
    in_mask: bool,
    within: &impl Fn(usvg::Rect) -> bool,
    counts: &mut TreeCounts,
) -> Result<(), String> {
    let filters = group.filters();
    if filters.is_empty() {
        return Ok(());
    }
    if in_mask {
        return Err("a filter of it is inside a mask".into());
    }
    counts.filtered += filters.len();
    if counts.filtered > MAX_FILTERED {
        return Err(format!("more than {MAX_FILTERED} of its elements are filtered"));
    }
    for f in filters {
        check_filter(f, within, &mut counts.primitives)?;
    }
    Ok(())
}

fn check_group_mask<'a>(
    item: &GroupItem<'a>,
    stack: &mut Vec<GroupItem<'a>>,
    counts: &mut TreeCounts,
) -> Result<(), String> {
    let Some(mask) = item.group.mask() else { return Ok(()) };
    if item.in_mask || mask.mask().is_some() {
        return Err("a mask of it is masked itself".into());
    }
    counts.masked += 1;
    if counts.masked > MAX_MASKED {
        return Err(format!("more than {MAX_MASKED} of its elements are masked"));
    }
    stack.push(GroupItem { group: mask.root(), clips: item.clips, in_mask: true });
    Ok(())
}

fn check_group_clips<'a>(item: &GroupItem<'a>, stack: &mut Vec<GroupItem<'a>>) -> Result<(), String> {
    let (mut clip, mut deep) = (item.group.clip_path(), item.clips);
    while let Some(c) = clip {
        deep += 1;
        if deep > MAX_CLIP_DEPTH {
            return Err(format!("its clip paths go more than {MAX_CLIP_DEPTH} deep"));
        }
        stack.push(GroupItem { group: c.root(), clips: deep, in_mask: item.in_mask });
        clip = c.clip_path();
    }
    Ok(())
}

fn check_group_children<'a>(
    item: &GroupItem<'a>,
    within: &impl Fn(usvg::Rect) -> bool,
    stack: &mut Vec<GroupItem<'a>>,
) -> Result<(), String> {
    for node in item.group.children() {
        if !within(node.abs_stroke_bounding_box()) {
            return Err(format!("it draws far outside its own box (past {REACH} times its size)"));
        }
        match node {
            usvg::Node::Group(child) => {
                stack.push(GroupItem { group: child, clips: item.clips, in_mask: item.in_mask });
            }
            usvg::Node::Path(path) if path.stroke().is_some_and(|s| s.dasharray().is_some()) => {
                return Err("it has a dashed stroke".into());
            }
            usvg::Node::Path(_) => {}
            _ => return Err("it has something other than shapes".into()),
        }
    }
    Ok(())
}

fn check_filter(
    filter: &usvg::filter::Filter,
    within: &impl Fn(usvg::Rect) -> bool,
    total_primitives: &mut usize,
) -> Result<(), String> {
    if !within(filter.rect().to_rect()) {
        return Err(format!("a filter of it reaches past {REACH} times its size"));
    }
    check_filter_primitives(filter, total_primitives, MAX_BLUR_STD_DEV)
}

/// The bounds on what `filter` does, whatever SVG it is in: only primitives
/// whose cost is a pass or two over what they are given, no blur past
/// `max_blur`, and so many in it and in the whole SVG (`total_primitives` so far).
pub(in crate::model) fn check_filter_primitives(
    filter: &usvg::filter::Filter,
    total_primitives: &mut usize,
    max_blur: f32,
) -> Result<(), String> {
    if filter.primitives().len() > MAX_FILTER_PRIMITIVES {
        return Err(format!("a filter of it has more than {MAX_FILTER_PRIMITIVES} primitives"));
    }
    *total_primitives += filter.primitives().len();
    if *total_primitives > MAX_TOTAL_FILTER_PRIMITIVES {
        return Err(format!("it has more than {MAX_TOTAL_FILTER_PRIMITIVES} filter primitives"));
    }
    for p in filter.primitives() {
        check_primitive(p.kind(), max_blur)?;
    }
    Ok(())
}

fn check_primitive(kind: &usvg::filter::Kind, max_blur: f32) -> Result<(), String> {
    match kind {
        usvg::filter::Kind::Blend(_)
        | usvg::filter::Kind::ColorMatrix(_)
        | usvg::filter::Kind::Composite(_)
        | usvg::filter::Kind::Flood(_)
        | usvg::filter::Kind::Merge(_)
        | usvg::filter::Kind::Offset(_) => Ok(()),
        usvg::filter::Kind::GaussianBlur(b) => check_blur(b.std_dev_x().get(), b.std_dev_y().get(), max_blur),
        usvg::filter::Kind::DropShadow(s) => check_blur(s.std_dev_x().get(), s.std_dev_y().get(), max_blur),
        _ => Err("it has a filter primitive that isn't drawn".into()),
    }
}

fn check_blur(x: f32, y: f32, most: f32) -> Result<(), String> {
    if x.is_finite() && y.is_finite() && x <= most && y <= most {
        Ok(())
    } else {
        Err(format!("a blur of it is past {most}"))
    }
}
