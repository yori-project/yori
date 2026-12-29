//! Native CommonMark + GFM parser for the Markdown preview mode, producing a
//! layout-agnostic block/run AST with syntax-highlighted fenced code blocks
//! and zero network fetches.

mod builder;
mod link;

use crate::language::messages::files;
use crate::language::{Said, Theirs};
use crate::model::highlight::Span;
use builder::Builder;
pub use link::{LinkTarget, link_target};
use pulldown_cmark::{Options, Parser};
use std::path::Path;

/// The largest file previewed: a longer one opens as its source.
pub const MAX_MARKDOWN_BYTES: usize = 512 << 10;

/// A parsed Markdown document ready for native GPU layout and rendering.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkdownDoc {
    /// Top-level blocks in document order.
    pub blocks: Vec<MdBlock>,
}

/// How tall each top-level block of a document is, laid out at one width in
/// one size of text: what is out of view is then passed by, not laid out again.
#[derive(Debug, Clone, PartialEq)]
pub struct Laid {
    /// The width it was laid out in.
    pub width: f32,
    /// The size of its text and of its code.
    pub sizes: (f32, f32),
    /// The fonts it was laid out in ([`crate::ui`]'s count of their changes).
    pub fonts: (u64, u64),
    /// Cell dimensions and effective body and heading line advances.
    pub metrics: [f32; 4],
    /// Each block's height, with the room after it.
    pub heights: Vec<f32>,
}

impl Laid {
    /// Whether `other` is laid out as this was, so each height is still so.
    pub fn same_layout(&self, other: &Laid) -> bool {
        (self.width, self.sizes, self.fonts, self.metrics) == (other.width, other.sizes, other.fonts, other.metrics)
    }
}

/// Inline text styling flags for a Markdown run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MdStyle {
    /// Strong / bold text.
    pub bold: bool,
    /// Emphasised / italic text.
    pub italic: bool,
    /// Inline monospace code span.
    pub code: bool,
    /// Strikethrough text (`~~text~~`).
    pub strike: bool,
}

/// A styled inline span inside a heading, paragraph, or table cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdRun {
    /// Text content of this run.
    pub text: String,
    /// Visual style flags.
    pub style: MdStyle,
    /// Destination URL when this run is inside a link.
    pub link: Option<String>,
    /// True when this run represents a non-fetched image alt-text badge.
    pub image_badge: bool,
}

/// One item in a bulleted, numbered, or GFM task list.
#[derive(Debug, Clone, PartialEq)]
pub struct MdListItem {
    /// Task list checkbox state (`Some(true)` checked, `Some(false)` unchecked, `None` plain item).
    pub checked: Option<bool>,
    /// Blocks inside this list item.
    pub blocks: Vec<MdBlock>,
}

/// One block element of a Markdown document.
#[derive(Debug, Clone, PartialEq)]
pub enum MdBlock {
    /// ATX or Setext heading (`level` 1..=6).
    Heading {
        /// Heading level (1..=6).
        level: u8,
        /// Inline styled runs.
        runs: Vec<MdRun>,
    },
    /// Plain paragraph of inline styled runs.
    Paragraph(Vec<MdRun>),
    /// Fenced or indented code block with optional tree-sitter highlighting.
    CodeBlock {
        /// Info string language tag, if present.
        lang: Option<String>,
        /// Source lines without trailing newlines.
        lines: Vec<String>,
        /// Highlight spans per line (empty when language unknown).
        spans: Vec<Vec<Span>>,
    },
    /// Block quote containing nested blocks.
    BlockQuote(Vec<MdBlock>),
    /// Ordered (`Some(start)`) or unordered (`None`) list.
    List {
        /// Starting number for ordered lists, `None` for bullet lists.
        ordered: Option<u64>,
        /// Items in the list.
        items: Vec<MdListItem>,
    },
    /// Thematic break (`---`).
    Rule,
    /// GFM table with header row and body rows.
    Table {
        /// Header cells (each a sequence of inline runs).
        headers: Vec<Vec<MdRun>>,
        /// Body rows of cells.
        rows: Vec<Vec<Vec<MdRun>>>,
    },
}

/// Whether `path` is a Markdown document (`.md` or `.markdown`, case-insensitive).
pub fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

/// Parse CommonMark + GFM Markdown source into a [`MarkdownDoc`], or say why
/// it isn't previewed. Slow for a big file: never for the window's thread.
pub fn parse_markdown(source: &str) -> Result<MarkdownDoc, Said> {
    if source.len() > MAX_MARKDOWN_BYTES {
        return Err(files::too_big_to_preview(Theirs::number(MAX_MARKDOWN_BYTES >> 10)).into());
    }
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut builder = Builder::default();
    for event in Parser::new_ext(source, opts) {
        builder.push(event);
    }
    Ok(MarkdownDoc { blocks: builder.finish() })
}

impl MarkdownDoc {
    /// Its text as find looks through it: one entry for each heading,
    /// paragraph, table cell and line of code, in the order they are drawn
    /// ([`MdBlock::texts`]).
    pub fn texts(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.blocks.iter().for_each(|b| b.collect_texts(&mut out));
        out
    }
}

impl MdBlock {
    /// How many entries of [`MarkdownDoc::texts`] are this block's.
    pub fn texts(&self) -> usize {
        match self {
            MdBlock::Heading { .. } | MdBlock::Paragraph(_) => 1,
            MdBlock::CodeBlock { lines, .. } => lines.len(),
            MdBlock::BlockQuote(blocks) => blocks.iter().map(MdBlock::texts).sum(),
            MdBlock::List { items, .. } => items.iter().flat_map(|i| &i.blocks).map(MdBlock::texts).sum(),
            MdBlock::Rule => 0,
            MdBlock::Table { headers, rows } => headers.len() + rows.iter().map(Vec::len).sum::<usize>(),
        }
    }

    fn collect_texts(&self, out: &mut Vec<String>) {
        // As many bytes as the runs, so a match is found again in them.
        let text = |runs: &[MdRun]| runs.iter().map(|r| r.text.as_str()).collect::<String>().replace('\n', " ");
        match self {
            MdBlock::Heading { runs, .. } | MdBlock::Paragraph(runs) => out.push(text(runs)),
            MdBlock::CodeBlock { lines, .. } => out.extend(lines.iter().cloned()),
            MdBlock::BlockQuote(blocks) => blocks.iter().for_each(|b| b.collect_texts(out)),
            MdBlock::List { items, .. } => {
                items.iter().flat_map(|i| &i.blocks).for_each(|b| b.collect_texts(out));
            }
            MdBlock::Rule => {}
            MdBlock::Table { headers, rows } => {
                out.extend(headers.iter().chain(rows.iter().flatten()).map(|cell| text(cell)));
            }
        }
    }
}
