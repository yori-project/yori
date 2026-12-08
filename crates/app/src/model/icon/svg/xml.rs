//! XML-level SVG bounds:
//! allowlists for elements and attributes, DTD checks, path-run caps, and
//! bounded counts for clips, masks and filters.

use super::allowlist::{ATTRIBUTES, ELEMENTS, RESVG_NAMES};
use super::{
    MAX_CLIPPED, MAX_DEPTH, MAX_FILTER_PRIMITIVES, MAX_FILTERED, MAX_MASKED, MAX_RUN, MAX_TOTAL_FILTER_PRIMITIVES,
};
use resvg::usvg;

const SVG_NS: &str = "http://www.w3.org/2000/svg";
const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";
const XLINK_NS: &str = "http://www.w3.org/1999/xlink";

/// No DTD but a bare `<!DOCTYPE …>` line (no internal subset, no entity).
pub(super) fn check_doctype(text: &str) -> Result<(), String> {
    if text.contains("<!ENTITY") {
        return Err("it declares an entity".into());
    }
    let mut rest = text;
    while let Some(at) = rest.find("<!DOCTYPE") {
        rest = skip_doctype(&rest[at + 9..])?;
    }
    Ok(())
}

fn skip_doctype(rest: &str) -> Result<&str, String> {
    let mut quote = None;
    for (i, c) in rest.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '[') => return Err("its DTD has an internal subset".into()),
            (None, '>') => return Ok(&rest[i + 1..]),
            (None, _) => {}
        }
    }
    Err("not an SVG file: its DOCTYPE isn't closed".into())
}

#[derive(Clone, Copy, Default)]
struct NodeState {
    depth: usize,
    in_metadata: bool,
    in_clip: bool,
    in_mask: bool,
    in_filter: bool,
}

#[derive(Default)]
struct XmlCounts {
    clipped: usize,
    masked: usize,
    filtered: usize,
    total_primitives: usize,
}

/// The SVG bounds on the parsed XML document.
pub(super) fn check_xml(doc: &usvg::roxmltree::Document<'_>) -> Result<(), String> {
    let root = doc.root_element();
    if root.tag_name().name() != "svg" || root.tag_name().namespace() != Some(SVG_NS) {
        return Err("its root isn't an SVG element".into());
    }
    let mut states = vec![NodeState::default(); doc.descendants().count() + 1];
    let mut counts = XmlCounts::default();
    for node in doc.root().descendants() {
        if node.is_pi() {
            return Err("it has a processing instruction".into());
        }
        if !node.is_element() {
            continue;
        }
        let parent =
            node.parent().map(|p| states.get(p.id().get_usize()).copied().unwrap_or_default()).unwrap_or_default();
        let next = check_element(node, root, parent, &mut counts)?;
        if let Some(slot) = states.get_mut(node.id().get_usize()) {
            *slot = next;
        }
    }
    Ok(())
}

fn check_element(
    node: usvg::roxmltree::Node<'_, '_>,
    root: usvg::roxmltree::Node<'_, '_>,
    parent: NodeState,
    counts: &mut XmlCounts,
) -> Result<NodeState, String> {
    if parent.depth + 1 > MAX_DEPTH {
        return Err(format!("its elements nest more than {MAX_DEPTH} deep"));
    }
    check_tag(node, root, parent.in_metadata)?;
    let name = node.tag_name().name();
    if name == "filter" {
        count_filter_primitives(node, counts)?;
    }
    let next = next_state(parent, name);
    if !next.in_metadata {
        check_attributes(node, next, counts)?;
    }
    Ok(next)
}

fn next_state(parent: NodeState, name: &str) -> NodeState {
    NodeState {
        depth: parent.depth + 1,
        in_metadata: parent.in_metadata || name == "metadata",
        in_clip: parent.in_clip || name == "clipPath",
        in_mask: parent.in_mask || name == "mask",
        in_filter: parent.in_filter || name == "filter",
    }
}

fn check_tag(
    node: usvg::roxmltree::Node<'_, '_>,
    root: usvg::roxmltree::Node<'_, '_>,
    in_meta: bool,
) -> Result<(), String> {
    let tag = node.tag_name();
    if tag.name() == "style" {
        return Err("it has a <style> element, which a mark may not".into());
    }
    if in_meta {
        if matches!(tag.namespace(), None | Some(SVG_NS)) || RESVG_NAMES.contains(&tag.name()) {
            return Err(format!("its <metadata> has a <{}> element", tag.name()));
        }
        return Ok(());
    }
    let valid_ns = tag.namespace() == Some(SVG_NS);
    let nested_svg = tag.name() == "svg" && node != root;
    if !valid_ns || !ELEMENTS.contains(&tag.name()) || nested_svg {
        return Err(format!("it has a <{}> element, which a mark may not", tag.name()));
    }
    Ok(())
}

fn count_filter_primitives(node: usvg::roxmltree::Node<'_, '_>, counts: &mut XmlCounts) -> Result<(), String> {
    let primitives = node.children().filter(|c| c.is_element() && c.tag_name().name().starts_with("fe")).count();
    if primitives > MAX_FILTER_PRIMITIVES {
        return Err(format!("a filter of it has more than {MAX_FILTER_PRIMITIVES} primitives"));
    }
    counts.total_primitives += primitives;
    if counts.total_primitives > MAX_TOTAL_FILTER_PRIMITIVES {
        return Err(format!("it has more than {MAX_TOTAL_FILTER_PRIMITIVES} filter primitives"));
    }
    Ok(())
}

fn check_attributes(
    node: usvg::roxmltree::Node<'_, '_>,
    state: NodeState,
    counts: &mut XmlCounts,
) -> Result<(), String> {
    for a in node.attributes() {
        check_attr_allowed(a)?;
        check_attr_value(a, state, counts)?;
    }
    Ok(())
}

fn check_attr_allowed(a: usvg::roxmltree::Attribute<'_, '_>) -> Result<(), String> {
    let name = a.name();
    let allowed = match a.namespace() {
        None => ATTRIBUTES.contains(&name),
        Some(XLINK_NS) => name == "href",
        Some(XML_NS) => name == "space",
        Some(_) => false,
    };
    if !allowed {
        return Err(format!("it has a {name}= attribute, which a mark may not"));
    }
    Ok(())
}

fn check_attr_value(
    a: usvg::roxmltree::Attribute<'_, '_>,
    state: NodeState,
    counts: &mut XmlCounts,
) -> Result<(), String> {
    let (name, value) = (a.name(), a.value());
    if a.namespace().is_none() {
        check_ref_attr(name, value, state, counts)?;
    }
    check_external_ref(name, value)?;
    if name == "d" && longest_run(value) > MAX_RUN {
        return Err(format!("its path has more than {MAX_RUN} moves, arcs or closings in a row"));
    }
    Ok(())
}

fn check_ref_attr(name: &str, value: &str, state: NodeState, counts: &mut XmlCounts) -> Result<(), String> {
    match name {
        "clip-path" => check_clip_ref(state, counts),
        "mask" => check_mask_ref(value, state, counts),
        "filter" => check_filter_ref(value, state, counts),
        _ => Ok(()),
    }
}

fn check_external_ref(name: &str, value: &str) -> Result<(), String> {
    if (name == "href" && !value.trim_start().starts_with('#')) || refers_outside(value) {
        return Err(format!("it refers outside itself ({name}=\"{value}\")"));
    }
    Ok(())
}

fn check_clip_ref(state: NodeState, counts: &mut XmlCounts) -> Result<(), String> {
    if state.in_clip {
        return Err("a clip path of it is clipped itself".into());
    }
    counts.clipped += 1;
    if counts.clipped > MAX_CLIPPED {
        return Err(format!("more than {MAX_CLIPPED} of its elements are clipped"));
    }
    Ok(())
}

fn check_mask_ref(value: &str, state: NodeState, counts: &mut XmlCounts) -> Result<(), String> {
    if !is_internal_url(value) {
        return Err(format!("mask= must name an id in the file (mask=\"{value}\")"));
    }
    if state.in_mask || state.in_filter {
        return Err("a mask of it is masked or inside a filter".into());
    }
    counts.masked += 1;
    if counts.masked > MAX_MASKED {
        return Err(format!("more than {MAX_MASKED} of its elements are masked"));
    }
    Ok(())
}

fn check_filter_ref(value: &str, state: NodeState, counts: &mut XmlCounts) -> Result<(), String> {
    if !is_internal_url(value) {
        return Err(format!("filter= must name an id in the file, not an effect (filter=\"{value}\")"));
    }
    if state.in_mask || state.in_filter {
        return Err("a filter of it is nested in a mask or filter".into());
    }
    counts.filtered += 1;
    if counts.filtered > MAX_FILTERED {
        return Err(format!("more than {MAX_FILTERED} of its elements are filtered"));
    }
    Ok(())
}

/// Whether `value` is a single `url(#id)` reference with nothing outside it.
fn is_internal_url(value: &str) -> bool {
    let trimmed = value.trim();
    let Some(rest) = trimmed.strip_prefix("url(").or_else(|| trimmed.strip_prefix("URL(")) else {
        return false;
    };
    let Some(inner) = rest.strip_suffix(')') else { return false };
    let inner = inner.trim();
    let id = inner
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| inner.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(inner);
    let Some(id) = id.strip_prefix('#') else { return false };
    !id.is_empty() && !id.contains(|c: char| c.is_whitespace() || c == ')')
}

/// The most moves, arcs and closings path data `d` has in a row.
fn longest_run(d: &str) -> usize {
    let (mut run, mut longest) = (0, 0);
    for segment in svgtypes::PathParser::from(d) {
        match segment {
            Ok(
                svgtypes::PathSegment::MoveTo { .. }
                | svgtypes::PathSegment::EllipticalArc { .. }
                | svgtypes::PathSegment::ClosePath { .. },
            ) => run += 1,
            Ok(_) => run = 0,
            Err(_) => break,
        }
        longest = longest.max(run);
    }
    longest
}

/// Whether a value has a `url(…)` naming anything but an id in the file.
fn refers_outside(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.match_indices("url(").any(|(at, _)| {
        let rest = lower[at + 4..].trim_start().trim_start_matches(['"', '\'']);
        !rest.starts_with('#')
    })
}
