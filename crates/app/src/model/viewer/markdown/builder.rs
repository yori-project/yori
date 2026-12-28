//! Puts a Markdown document's blocks together from the parser's events, how
//! deep they nest bounded.

use super::{MdBlock, MdListItem, MdRun, MdStyle};
use crate::model::highlight;
use pulldown_cmark::{CodeBlockKind, Event, Tag, TagEnd};
use std::path::Path;

enum Container {
    Root(Vec<MdBlock>),
    BlockQuote(Vec<MdBlock>),
    List {
        ordered: Option<u64>,
        items: Vec<MdListItem>,
    },
    Item {
        checked: Option<bool>,
        blocks: Vec<MdBlock>,
    },
    Heading {
        level: u8,
        runs: Vec<MdRun>,
    },
    Paragraph(Vec<MdRun>),
    CodeBlock {
        lang: Option<String>,
        text: String,
    },
    /// A block of HTML, shown as its source.
    Html(String),
    Table {
        headers: Vec<Vec<MdRun>>,
        rows: Vec<Vec<Vec<MdRun>>>,
        in_head: bool,
        cur_row: Vec<Vec<MdRun>>,
    },
    TableCell(Vec<MdRun>),
}

/// How deep quotes and lists may nest: what is deeper is put at that depth,
/// so neither laying the document out nor letting it go runs out of stack.
pub(super) const MAX_NESTING: usize = 64;

/// How many of each emphasis the text now read is inside: they nest, so the
/// end of an inner one isn't the end of an outer one.
#[derive(Default)]
struct Emphasis {
    bold: usize,
    italic: usize,
    strike: usize,
}

/// Puts a document's blocks together from the parser's events.
pub(super) struct Builder {
    stack: Vec<Container>,
    /// Whether each quote, list and item now open has a container in `stack`:
    /// one past [`MAX_NESTING`] has none, and what it holds goes in the last
    /// that has.
    nested: Vec<bool>,
    emphasis: Emphasis,
    links: Vec<String>,
    /// The images now open, one in another's words, by their addresses.
    images: Vec<String>,
    image_alt: String,
}

impl Default for Builder {
    fn default() -> Builder {
        Builder {
            stack: vec![Container::Root(Vec::new())],
            nested: Vec::new(),
            emphasis: Emphasis::default(),
            links: Vec::new(),
            images: Vec::new(),
            image_alt: String::new(),
        }
    }
}

impl Builder {
    pub(super) fn finish(mut self) -> Vec<MdBlock> {
        while self.stack.len() > 1 {
            self.close_top();
        }
        match self.stack.pop() {
            Some(Container::Root(blocks)) => blocks,
            _ => Vec::new(),
        }
    }

    pub(super) fn push(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(t) => self.text(&t),
            Event::Code(t) => self.inline_code(&t),
            Event::SoftBreak => self.text(" "),
            Event::HardBreak => self.text("\n"),
            Event::Rule => self.push_block(MdBlock::Rule),
            Event::TaskListMarker(checked) => self.set_task_marker(checked),
            Event::Html(t) | Event::InlineHtml(t) => self.text(&t),
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::BlockQuote(_) => self.nest(Container::BlockQuote(Vec::new())),
            Tag::List(start) => self.nest(Container::List { ordered: start, items: Vec::new() }),
            Tag::Item => self.nest(Container::Item { checked: None, blocks: Vec::new() }),
            Tag::TableHead => self.in_table_head(true),
            Tag::Strong | Tag::Emphasis | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. } => {
                self.start_inline(tag);
            }
            other => self.start_leaf(other),
        }
    }

    fn start_inline(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Strong => self.emphasis.bold += 1,
            Tag::Emphasis => self.emphasis.italic += 1,
            Tag::Strikethrough => self.emphasis.strike += 1,
            Tag::Link { dest_url, .. } => self.links.push(dest_url.to_string()),
            Tag::Image { dest_url, .. } => self.images.push(dest_url.to_string()),
            _ => {}
        }
    }

    /// Open a block that no other block goes in.
    fn start_leaf(&mut self, tag: Tag<'_>) {
        self.stack.push(match tag {
            Tag::Paragraph => Container::Paragraph(Vec::new()),
            Tag::Heading { level, .. } => Container::Heading { level: level as u8, runs: Vec::new() },
            Tag::CodeBlock(kind) => Container::CodeBlock { lang: tag_of(&kind), text: String::new() },
            Tag::HtmlBlock => Container::Html(String::new()),
            Tag::Table(_) => {
                Container::Table { headers: Vec::new(), rows: Vec::new(), in_head: false, cur_row: Vec::new() }
            }
            Tag::TableCell => Container::TableCell(Vec::new()),
            _ => return,
        });
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Strong | TagEnd::Emphasis | TagEnd::Strikethrough | TagEnd::Link | TagEnd::Image => {
                self.end_inline(tag);
            }
            TagEnd::TableHead => self.in_table_head(false),
            TagEnd::TableRow => {
                if let Some(Container::Table { rows, cur_row, .. }) = self.stack.last_mut() {
                    rows.push(std::mem::take(cur_row));
                }
            }
            TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item if self.nested.pop() == Some(false) => {}
            TagEnd::BlockQuote(_)
            | TagEnd::List(_)
            | TagEnd::Item
            | TagEnd::Paragraph
            | TagEnd::Heading(_)
            | TagEnd::CodeBlock
            | TagEnd::HtmlBlock
            | TagEnd::Table
            | TagEnd::TableCell => self.close_top(),
            _ => {}
        }
    }

    fn end_inline(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Strong => self.emphasis.bold -= 1,
            TagEnd::Emphasis => self.emphasis.italic -= 1,
            TagEnd::Strikethrough => self.emphasis.strike -= 1,
            TagEnd::Link => drop(self.links.pop()),
            TagEnd::Image => self.finish_image(),
            _ => {}
        }
    }

    /// Open `container`, unless what is open is as deep as it goes. An item
    /// whose list wasn't opened isn't either.
    fn nest(&mut self, container: Container) {
        let of_a_list =
            !matches!(container, Container::Item { .. }) || matches!(self.stack.last(), Some(Container::List { .. }));
        let opens = self.stack.len() < MAX_NESTING && of_a_list;
        self.nested.push(opens);
        if opens {
            self.stack.push(container);
        }
    }

    fn in_table_head(&mut self, inside: bool) {
        if let Some(Container::Table { in_head, .. }) = self.stack.last_mut() {
            *in_head = inside;
        }
    }

    fn close_top(&mut self) {
        let Some(top) = self.stack.pop() else { return };
        match top {
            Container::Root(blocks) => self.stack.push(Container::Root(blocks)),
            Container::Item { checked, blocks } => self.push_item(MdListItem { checked, blocks }),
            Container::TableCell(runs) => self.push_cell(runs),
            other => {
                if let Some(block) = block_of(other) {
                    self.push_block(block);
                }
            }
        }
    }

    fn push_item(&mut self, item: MdListItem) {
        if let Some(Container::List { items, .. }) = self.stack.last_mut() {
            items.push(item);
        }
    }

    fn push_cell(&mut self, runs: Vec<MdRun>) {
        if let Some(Container::Table { in_head, headers, cur_row, .. }) = self.stack.last_mut() {
            if *in_head {
                headers.push(runs);
            } else {
                cur_row.push(runs);
            }
        }
    }

    fn push_block(&mut self, block: MdBlock) {
        if let Some(Container::Root(b) | Container::BlockQuote(b) | Container::Item { blocks: b, .. }) =
            self.stack.last_mut()
        {
            b.push(block);
        }
    }

    fn text(&mut self, s: &str) {
        if let Some(Container::CodeBlock { text, .. } | Container::Html(text)) = self.stack.last_mut() {
            text.push_str(s);
            return;
        }
        self.inline(s, self.style());
    }

    fn inline_code(&mut self, s: &str) {
        self.inline(s, MdStyle { code: true, ..self.style() });
    }

    /// Words in the line now read: an image's are its description.
    fn inline(&mut self, s: &str, style: MdStyle) {
        if self.images.is_empty() {
            self.push_run(MdRun { text: s.to_string(), style, link: self.links.last().cloned(), image_badge: false });
        } else {
            self.image_alt.push_str(s);
        }
    }

    fn style(&self) -> MdStyle {
        let Emphasis { bold, italic, strike } = self.emphasis;
        MdStyle { bold: bold > 0, italic: italic > 0, code: false, strike: strike > 0 }
    }

    /// The end of an image: one inside another's words has added its own to
    /// them, and only the outermost is shown.
    fn finish_image(&mut self) {
        let Some(url) = self.images.pop() else { return };
        if !self.images.is_empty() {
            return;
        }
        let alt = std::mem::take(&mut self.image_alt);
        let label = if alt.trim().is_empty() { format!("[image: {url}]") } else { format!("[image: {alt}]") };
        self.push_run(MdRun {
            text: label,
            style: MdStyle { italic: true, ..MdStyle::default() },
            link: self.links.last().cloned(),
            image_badge: true,
        });
    }

    fn push_run(&mut self, run: MdRun) {
        if run.text.is_empty() {
            return;
        }
        match self.stack.last_mut() {
            Some(Container::Paragraph(r) | Container::Heading { runs: r, .. } | Container::TableCell(r)) => {
                r.push(run);
            }
            Some(Container::Item { blocks, .. }) => {
                if let Some(MdBlock::Paragraph(r)) = blocks.last_mut() {
                    r.push(run);
                } else {
                    blocks.push(MdBlock::Paragraph(vec![run]));
                }
            }
            _ => {}
        }
    }

    fn set_task_marker(&mut self, checked: bool) {
        for c in self.stack.iter_mut().rev() {
            if let Container::Item { checked: slot, .. } = c {
                *slot = Some(checked);
                break;
            }
        }
    }
}

/// The block a closed `container` is, if it is one: a comment isn't, and what
/// is only part of one isn't.
fn block_of(container: Container) -> Option<MdBlock> {
    Some(match container {
        Container::Paragraph(runs) => MdBlock::Paragraph(runs),
        Container::Heading { level, runs } => MdBlock::Heading { level, runs },
        Container::BlockQuote(blocks) => MdBlock::BlockQuote(blocks),
        Container::List { ordered, items } => MdBlock::List { ordered, items },
        Container::CodeBlock { lang, text } => build_code_block(lang, &text),
        Container::Html(text) => {
            return (!is_comment(&text)).then(|| build_code_block(Some("html".into()), &text));
        }
        Container::Table { headers, rows, .. } => MdBlock::Table { headers, rows },
        Container::Root(_) | Container::Item { .. } | Container::TableCell(_) => return None,
    })
}

fn build_code_block(lang: Option<String>, text: &str) -> MdBlock {
    let mut lines: Vec<String> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect();
    if lines.len() > 1 && lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    let spans =
        lang.as_deref().and_then(language_from_tag).and_then(|l| highlight::highlight(l, &lines)).unwrap_or_default();
    MdBlock::CodeBlock { lang, lines, spans }
}

/// The names a code block gives each language, and a file name in it.
const LANGUAGE_TAGS: [(&[&str], &str); 19] = [
    (&["rs", "rust"], "a.rs"),
    (&["ts", "typescript"], "a.ts"),
    (&["tsx"], "a.tsx"),
    (&["js", "javascript", "jsx"], "a.js"),
    (&["py", "python"], "a.py"),
    (&["go"], "a.go"),
    (&["c"], "a.c"),
    (&["cpp", "c++", "cc"], "a.cpp"),
    (&["sh", "bash", "zsh", "shell"], "a.sh"),
    (&["json"], "a.json"),
    (&["toml"], "a.toml"),
    (&["yaml", "yml"], "a.yaml"),
    (&["html", "xml", "svg"], "a.html"),
    (&["css"], "a.css"),
    (&["sql"], "a.sql"),
    (&["rb", "ruby"], "a.rb"),
    (&["java"], "a.java"),
    (&["lua"], "a.lua"),
    (&["md", "markdown"], "a.md"),
];

fn language_from_tag(tag: &str) -> Option<highlight::Language> {
    let tag = tag.to_ascii_lowercase();
    let (_, file) = LANGUAGE_TAGS.iter().find(|(tags, _)| tags.contains(&tag.as_str()))?;
    highlight::language_of(Path::new(file))
}

/// The language a code block says it is in.
fn tag_of(kind: &CodeBlockKind<'_>) -> Option<String> {
    match kind {
        CodeBlockKind::Fenced(info) => info.split_whitespace().next().map(str::to_string),
        CodeBlockKind::Indented => None,
    }
}

/// Whether a block of HTML is one comment, which no page shows.
fn is_comment(html: &str) -> bool {
    let inside = html.trim().strip_prefix("<!--").and_then(|rest| rest.strip_suffix("-->"));
    inside.is_some_and(|words| !words.contains("-->"))
}
