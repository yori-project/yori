//! What an SVG may cost to preview: how many elements it draws once every
//! `<use>` is followed, how deep they nest, and what its masks, clip paths,
//! layers and filters add. Larger than an icon's bounds (`model/icon/svg.rs`),
//! with the same filter primitives.

use crate::model::icon::check_filter_primitives;
use resvg::usvg::{Group, Node, Tree, filter::Filter, roxmltree};
use std::collections::HashMap;

/// The most elements it may draw.
pub(super) const MAX_NODES: usize = 10_000;
/// The most parts its file may have: its elements, and the text between them.
const MAX_XML_NODES: u32 = 4 * MAX_NODES as u32;
/// How deep its elements may nest.
const MAX_DEPTH: usize = 64;
/// The most filters its elements may have.
const MAX_FILTERED: usize = 16;
/// The largest blur, in its own units: a drawing's background may be blurred
/// far more than an icon's edge.
const MAX_BLUR_STD_DEV: f32 = 512.0;
/// The most of its elements that may be masked or clipped.
const MAX_MASKED_OR_CLIPPED: usize = 1_000;
/// How many of its layers (what is see-through, masked, clipped or filtered
/// as one) may be inside each other: each is a picture of its own.
const MAX_NESTED_LAYERS: usize = 8;

/// `source` as XML with at most [`MAX_NODES`] elements to draw.
pub(super) fn read_xml(source: &str) -> Result<roxmltree::Document<'_>, String> {
    let options = roxmltree::ParsingOptions { allow_dtd: true, nodes_limit: MAX_XML_NODES, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(source, options).map_err(|e| e.to_string())?;
    check_elements(&doc)?;
    Ok(doc)
}

/// Every element, one that a `<use>` names again for each use.
fn check_elements(doc: &roxmltree::Document<'_>) -> Result<(), String> {
    let named: HashMap<&str, roxmltree::Node<'_, '_>> =
        doc.descendants().filter_map(|n| n.attribute("id").map(|id| (id, n))).collect();
    let mut left = vec![(doc.root_element(), 1)];
    let mut elements = 0;
    while let Some((node, depth)) = left.pop() {
        elements += 1;
        if elements > MAX_NODES {
            return Err(too_many_elements());
        }
        if depth > MAX_DEPTH {
            return Err(too_deep());
        }
        left.extend(node.children().filter(|n| n.is_element()).map(|n| (n, depth + 1)));
        if node.tag_name().name() == "use" {
            let used = node.attributes().find(|a| a.name() == "href").and_then(|a| a.value().trim().strip_prefix('#'));
            left.extend(used.and_then(|id| named.get(id)).map(|n| (*n, depth + 1)));
        }
    }
    Ok(())
}

/// What there is to draw, now that references and styles are followed.
pub(super) fn check_tree(tree: &Tree) -> Result<(), String> {
    Drawn::default().group(tree.root(), Inside::default())
}

/// What has been counted so far, each part as often as it is drawn.
#[derive(Default)]
struct Drawn {
    nodes: usize,
    filtered: usize,
    primitives: usize,
    masked_or_clipped: usize,
}

/// What a group is inside.
#[derive(Clone, Copy, Default)]
struct Inside {
    depth: usize,
    layers: usize,
}

impl Drawn {
    fn group(&mut self, group: &Group, within: Inside) -> Result<(), String> {
        let within = Inside { depth: within.depth + 1, layers: within.layers + usize::from(group.should_isolate()) };
        if within.depth > MAX_DEPTH {
            return Err(too_deep());
        }
        if within.layers > MAX_NESTED_LAYERS {
            return Err(format!("more than {MAX_NESTED_LAYERS} layers are inside each other"));
        }
        self.filters(group.filters())?;
        self.masks_and_clips(group, within)?;
        for node in group.children() {
            self.nodes += 1;
            if self.nodes > MAX_NODES {
                return Err(too_many_elements());
            }
            match node {
                Node::Group(child) => self.group(child, within)?,
                painted => self.inside_painted(painted, within)?,
            }
        }
        Ok(())
    }

    /// A pattern `node` is painted with, an SVG inside it, or its letters.
    fn inside_painted(&mut self, node: &Node, within: Inside) -> Result<(), String> {
        let mut checked = Ok(());
        node.subroots(|root| {
            if checked.is_ok() {
                checked = self.group(root, within);
            }
        });
        checked
    }

    fn masks_and_clips(&mut self, group: &Group, within: Inside) -> Result<(), String> {
        let mut clip = group.clip_path();
        while let Some(path) = clip {
            self.mask_or_clip(path.root(), within)?;
            clip = path.clip_path();
        }
        let mut mask = group.mask();
        while let Some(over) = mask {
            self.mask_or_clip(over.root(), within)?;
            mask = over.mask();
        }
        Ok(())
    }

    fn mask_or_clip(&mut self, root: &Group, within: Inside) -> Result<(), String> {
        self.masked_or_clipped += 1;
        if self.masked_or_clipped > MAX_MASKED_OR_CLIPPED {
            return Err(format!("more than {MAX_MASKED_OR_CLIPPED} masks and clip paths"));
        }
        self.group(root, within)
    }

    fn filters(&mut self, filters: &[std::sync::Arc<Filter>]) -> Result<(), String> {
        self.filtered += filters.len();
        if self.filtered > MAX_FILTERED {
            return Err(format!("more than {MAX_FILTERED} filters"));
        }
        filters.iter().try_for_each(|f| check_filter_primitives(f, &mut self.primitives, MAX_BLUR_STD_DEV))
    }
}

fn too_many_elements() -> String {
    format!("more than {MAX_NODES} elements")
}

fn too_deep() -> String {
    format!("its elements nest more than {MAX_DEPTH} deep")
}

#[cfg(test)]
mod tests {
    use super::super::{RasterSide, SvgFonts, render_svg};

    /// Why an SVG holding `inside` isn't previewed, or nothing.
    fn refused(inside: &str) -> Option<String> {
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64">{inside}</svg>"#);
        render_svg(&svg, RasterSide::Longest(32), &SvgFonts::default()).err().map(|why| why.in_english())
    }

    /// Refused for a reason that says `why`.
    fn is_refused(inside: &str, why: &str) {
        let said = refused(inside).unwrap_or_else(|| panic!("drawn, though {why}"));
        assert!(said.contains(why), "{said:?} doesn't say {why:?}");
    }

    const SHAPE: &str = r#"<rect width="9" height="9"/>"#;

    #[test]
    fn an_ordinary_drawing_with_a_mask_a_clip_a_pattern_and_a_shadow_is_drawn() {
        let drawing = r##"<defs>
            <clipPath id="c"><circle r="30" cx="32" cy="32"/></clipPath>
            <mask id="m"><rect width="64" height="64" fill="white"/></mask>
            <pattern id="p" width="8" height="8" patternUnits="userSpaceOnUse"><rect width="4" height="4"/></pattern>
            <filter id="f"><feDropShadow dx="1" dy="1" stdDeviation="120"/></filter></defs>
            <g clip-path="url(#c)" mask="url(#m)"><rect width="64" height="64" fill="url(#p)" filter="url(#f)"/></g>"##;
        assert_eq!(refused(drawing), None);
    }

    #[test]
    fn elements_are_counted_wherever_they_are() {
        let many = SHAPE.repeat(10_001);
        is_refused(&many, "elements");
        for (open, close) in [("<mask id='a'>", "</mask>"), ("<clipPath id='a'>", "</clipPath>"), ("<defs>", "</defs>")]
        {
            is_refused(&format!("{open}{many}{close}{SHAPE}"), "elements");
        }
        is_refused(&format!("<filter id='a'>{}</filter>{SHAPE}", "<feMerge/>".repeat(10_001)), "elements");
    }

    #[test]
    fn what_is_used_again_and_again_counts_each_time() {
        // Eight levels of ten: a hundred million rectangles in a kilobyte.
        let mut defs = format!("<g id='l0'>{SHAPE}</g>");
        for level in 1..=8 {
            let uses = format!("<use href='#l{}'/>", level - 1).repeat(10);
            defs.push_str(&format!("<g id='l{level}'>{uses}</g>"));
        }
        is_refused(&format!("<defs>{defs}</defs><use href='#l8'/>"), "elements");
        is_refused("<g id='a'><use href='#a'/></g>", "deep");
    }

    #[test]
    fn a_pattern_painted_with_patterns_counts_each_time() {
        let mut defs = format!("<pattern id='p0' width='1' height='1'>{SHAPE}</pattern>");
        for level in 1..=6 {
            let painted = format!("<rect width='9' height='9' fill='url(#p{})'/>", level - 1).repeat(10);
            defs.push_str(&format!("<pattern id='p{level}' width='1' height='1'>{painted}</pattern>"));
        }
        is_refused(&format!("<defs>{defs}</defs><rect width='9' height='9' fill='url(#p6)'/>"), "elements");
    }

    #[test]
    fn deep_nesting_is_refused_before_it_is_followed() {
        for depth in [65, 30_000] {
            is_refused(&format!("{}{SHAPE}{}", "<g>".repeat(depth), "</g>".repeat(depth)), "deep");
        }
        let layers = format!("{}{SHAPE}{SHAPE}{}", "<g opacity='.5'>".repeat(9), "</g>".repeat(9));
        is_refused(&layers, "layers");
    }

    #[test]
    fn costly_filters_are_refused() {
        let filtered = |primitives: &str, times: usize| {
            let shape = "<rect width='9' height='9' filter='url(#f)'/>".repeat(times);
            format!("<filter id='f'>{primitives}</filter>{shape}")
        };
        is_refused(&filtered("<feTurbulence baseFrequency='.01' numOctaves='9'/>", 1), "filter primitive");
        is_refused(&filtered("<feMorphology radius='50'/>", 1), "filter primitive");
        is_refused(&filtered("<feOffset dx='1'/>", 17), "filters");
        is_refused(&filtered(&"<feOffset dx='1'/>".repeat(17), 1), "primitives");
        assert_eq!(refused(&filtered("<feGaussianBlur stdDeviation='4'/>", 3)), None);
    }

    #[test]
    fn too_many_masks_are_refused() {
        let masked = "<rect width='9' height='9' mask='url(#m)'/>".repeat(1_001);
        is_refused(&format!("<mask id='m'><rect width='64' height='64' fill='white'/></mask>{masked}"), "masks");
    }
}
