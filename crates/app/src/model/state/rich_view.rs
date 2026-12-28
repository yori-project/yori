//! What a viewer shows other than text, as `state` says it: a picture, and a
//! Markdown preview.

use super::super::viewer::Viewer;
use super::super::viewer::image_view::ImageZoom;
use super::super::viewer::markdown::MdBlock;
use super::super::viewer::preview::Preview;
use super::super::workspace::Workspace;
use crate::language::Said;
use serde_json::{Value, json};

/// The most blocks, and texts, of a preview that are listed.
const LISTED: usize = 200;

/// The picture a viewer shows (an image's or an SVG preview's) or why it
/// can't, or null for a file that is neither: its size, how it is zoomed
/// (`fit`, or the scale) and moved, and its texture, new each time it is
/// drawn again.
pub(super) fn image_json(w: &Workspace, v: &Viewer) -> Value {
    let svg_error = v.svg_result().and_then(|svg| svg.as_ref().err());
    if let Some(why) = v.image_error().or(svg_error) {
        return json!({"error": says(w, why)});
    }
    let Some(shown) = v.active_surface() else { return Value::Null };
    let image = v.image_doc();
    json!({
        "error": null,
        "format": image.map(|i| i.format.label()),
        "frames": image.map(|i| i.frames),
        "width": shown.width,
        "height": shown.height,
        "raster": [shown.raster_w, shown.raster_h],
        "texture": shown.surface_id.to_string(),
        "zoom": match v.image_view.zoom { ImageZoom::Fit => json!("fit"), ImageZoom::Scale(s) => json!(s) },
        "pan": [v.image_view.pan().0, v.image_view.pan().1],
    })
}

/// The Markdown preview a viewer shows, or why it can't, or null for a file
/// that has none drawn: its blocks' kinds and its texts, the first
/// [`LISTED`] of each, and how far it is scrolled.
pub(super) fn markdown_json(w: &Workspace, v: &Viewer) -> Value {
    match v.preview() {
        Some(Preview::Markdown(Some(Ok(md)))) => json!({
            "error": null,
            "blocks": md.blocks.iter().take(LISTED).map(kind).collect::<Vec<_>>(),
            "texts": md.texts().into_iter().take(LISTED).collect::<Vec<_>>(),
            "scroll": v.md_scroll,
            "most": v.md_max_scroll,
        }),
        Some(Preview::Markdown(Some(Err(why)))) => json!({"error": says(w, why)}),
        _ => Value::Null,
    }
}

fn says(w: &Workspace, said: &Said) -> String {
    w.languages.show(said).text().to_string()
}

fn kind(block: &MdBlock) -> &'static str {
    match block {
        MdBlock::Heading { .. } => "heading",
        MdBlock::Paragraph(_) => "paragraph",
        MdBlock::CodeBlock { .. } => "code",
        MdBlock::BlockQuote(_) => "quote",
        MdBlock::List { .. } => "list",
        MdBlock::Rule => "rule",
        MdBlock::Table { .. } => "table",
    }
}
