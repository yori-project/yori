//! Program marks from SVG and PNG files (D24; client.md, "Program icons and the
//! agent catalog"): a catalog entry's `icon` names a file in `assets/icons/`,
//! bundled into the app, which is checked against the bounds below when the
//! catalog is read and rasterised at the size the window draws it, in
//! device pixels, so it is sharp at every scale.
//!
//! - **SVG marks** ([`svg`]): at most [`MAX_BYTES`], rasterised by resvg
//!   (default features off: no text, no fonts, no images) with bounded
//!   elements, attributes, clip paths, masks and safe filter primitives.
//! - **PNG marks** ([`png`]): at most [`MAX_PNG_BYTES`] and
//!   [`MAX_PNG_DIM`] × [`MAX_PNG_DIM`] pixels, decoded with bounded memory
//!   and area-averaged into the target box keeping its shape.
//!
//! A file that breaks the bounds, or can't be read, isn't used: its entry
//! keeps our own mark, and the catalog says why ([`super::catalog::Catalog::of`]).

mod png;
mod svg;

#[cfg(test)]
mod tests;

use std::fmt;
use std::sync::Arc;

pub use png::{MAX_PNG_BYTES, MAX_PNG_DIM};
pub(in crate::model) use svg::check_filter_primitives;
pub use svg::{
    ATTRIBUTES, ELEMENTS, MAX_BLUR_STD_DEV, MAX_BYTES, MAX_CLIP_DEPTH, MAX_CLIPPED, MAX_DEPTH, MAX_FILTER_PRIMITIVES,
    MAX_FILTERED, MAX_MASKED, MAX_RUN, MAX_TOTAL_FILTER_PRIMITIVES, REACH,
};

/// The mark files in `assets/icons/`, by file name, bundled into the app:
/// each listed in `SOURCES.md` (the catalog test checks both ways).
pub const BUNDLED: &[(&str, &[u8])] = &[
    // Our own: the app's icon, which no shipped
    // entry uses; the smoke checks' stand-in agent draws it.
    ("yori.svg", include_bytes!("../../assets/icons/yori.svg")),
    // Official marks (D24 as changed 2026-11-10 and 2026-11-21), each named by
    // its catalog entry's `icon`, its source in `SOURCES.md`.
    ("claude-code.svg", include_bytes!("../../assets/icons/claude-code.svg")),
    ("codex.png", include_bytes!("../../assets/icons/codex.png")),
    ("gemini-cli.png", include_bytes!("../../assets/icons/gemini-cli.png")),
    ("antigravity.png", include_bytes!("../../assets/icons/antigravity.png")),
    ("opencode.svg", include_bytes!("../../assets/icons/opencode.svg")),
    ("aider.svg", include_bytes!("../../assets/icons/aider.svg")),
    ("copilot-cli.svg", include_bytes!("../../assets/icons/copilot-cli.svg")),
    ("amp.svg", include_bytes!("../../assets/icons/amp.svg")),
    ("cursor-cli.svg", include_bytes!("../../assets/icons/cursor-cli.svg")),
    ("goose.svg", include_bytes!("../../assets/icons/goose.svg")),
    ("qwen-code.svg", include_bytes!("../../assets/icons/qwen-code.svg")),
    ("crush.svg", include_bytes!("../../assets/icons/crush.svg")),
    ("droid.svg", include_bytes!("../../assets/icons/droid.svg")),
    ("vscode.png", include_bytes!("../../assets/icons/vscode.png")),
    // Starter tool marks (D24).
    ("node.svg", include_bytes!("../../assets/icons/node.svg")),
    ("typescript.svg", include_bytes!("../../assets/icons/typescript.svg")),
    ("bun.svg", include_bytes!("../../assets/icons/bun.svg")),
    ("deno.svg", include_bytes!("../../assets/icons/deno.svg")),
    ("npm.svg", include_bytes!("../../assets/icons/npm.svg")),
    ("pnpm.png", include_bytes!("../../assets/icons/pnpm.png")),
    ("yarn.svg", include_bytes!("../../assets/icons/yarn.svg")),
    ("python.png", include_bytes!("../../assets/icons/python.png")),
    ("rust.svg", include_bytes!("../../assets/icons/rust.svg")),
    ("go.png", include_bytes!("../../assets/icons/go.png")),
    ("ruby.svg", include_bytes!("../../assets/icons/ruby.svg")),
    ("docker.png", include_bytes!("../../assets/icons/docker.png")),
    ("kubernetes.svg", include_bytes!("../../assets/icons/kubernetes.svg")),
    ("terraform.svg", include_bytes!("../../assets/icons/terraform.svg")),
    ("git.svg", include_bytes!("../../assets/icons/git.svg")),
    ("neovim.svg", include_bytes!("../../assets/icons/neovim.svg")),
    ("vim.svg", include_bytes!("../../assets/icons/vim.svg")),
    ("postgres.png", include_bytes!("../../assets/icons/postgres.png")),
];

/// The bundled file named `name`, if there is one.
pub fn bundled(name: &str) -> Option<&'static [u8]> {
    BUNDLED.iter().find(|(n, _)| *n == name).map(|(_, bytes)| *bytes)
}

/// Whether `name` has an extension a mark file may have (`.svg` or `.png`).
pub fn is_supported_file(name: &str) -> bool {
    let base = name.split('@').next().unwrap_or(name);
    base.ends_with(".svg") || base.ends_with(".png")
}

/// A mark read from an SVG or PNG file within the bounds, ready to rasterise.
/// Two are the same mark when they are the same file.
#[derive(Clone)]
pub struct Icon(Arc<Parsed>);

struct Parsed {
    name: String,
    source: Source,
}

enum Source {
    Svg(Box<svg::ParsedSvg>),
    Png(png::ParsedPng),
}

impl PartialEq for Icon {
    fn eq(&self, other: &Icon) -> bool {
        self.0.name == other.0.name
    }
}

impl Eq for Icon {}

impl fmt::Debug for Icon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Icon({})", self.0.name)
    }
}

impl Icon {
    /// The file `name`'s `bytes` as a mark, or why it isn't one.
    pub fn parse(name: &str, bytes: &[u8]) -> Result<Icon, String> {
        let base = name.split('@').next().unwrap_or(name).to_ascii_lowercase();
        let source = if base.ends_with(".png") {
            Source::Png(png::parse(bytes)?)
        } else if base.ends_with(".svg") {
            Source::Svg(Box::new(svg::parse(bytes)?))
        } else {
            return Err("not an SVG or PNG file".into());
        };
        Ok(Icon(Arc::new(Parsed { name: name.into(), source })))
    }

    /// Its file's name.
    pub fn name(&self) -> &str {
        &self.0.name
    }

    /// How wide and tall the file draws it, in its own pixels.
    pub fn size(&self) -> (f32, f32) {
        match &self.0.source {
            Source::Svg(s) => s.size(),
            Source::Png(p) => p.size(),
        }
    }

    /// The pixels it keeps, in bytes: none for an SVG, which is drawn from
    /// its shapes.
    pub fn decoded_bytes(&self) -> usize {
        match &self.0.source {
            Source::Svg(_) => 0,
            Source::Png(p) => p.decoded_bytes(),
        }
    }

    /// The mark `width` × `height` device pixels, as straight (not
    /// premultiplied) RGBA: scaled to fit, keeping its shape, and centred.
    /// Dulled as the pane bar draws marks when `dulled`
    /// ([`super::catalog::dull`]). `None` for an empty size.
    pub fn rasterise(&self, width: u32, height: u32, dulled: bool) -> Option<Vec<u8>> {
        match &self.0.source {
            Source::Svg(s) => s.rasterise(width, height, dulled),
            Source::Png(p) => p.rasterise(width, height, dulled),
        }
    }
}
