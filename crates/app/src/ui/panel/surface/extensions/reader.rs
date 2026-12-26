//! An extension's words set down the page at their full height, for
//! Settings to scroll. Only what is in view is drawn.
use super::{
    markdown::{Block, parse},
    *,
};

/// The widest a line of reading grows.
const MEASURE: f32 = 680.;

pub(super) struct Reader {
    view: Rect,
    /// Where the next line goes.
    at: Rect,
}

impl Reader {
    pub fn new(at: Rect, view: Rect) -> Reader {
        Reader { view, at }
    }

    pub fn bottom(&self) -> f32 {
        self.at.y
    }

    /// One of the page's own headings, under a line across it, which no
    /// heading of the publisher's has.
    pub fn section(&mut self, c: &mut Canvas, name: Message) {
        self.at.y += 24.;
        c.s.rect(Rect { h: 1., ..self.at }, c.ui().divider, 0.);
        self.at.y += 16.;
        let style = Type { face: Face::UiSemibold, size: c.look.ui_size + 5., colour: c.ui().text };
        let name = c.look.show(name);
        self.lines(c, style, 0., &name);
        self.at.y += 2.;
    }

    /// Yori's own words.
    pub fn text(&mut self, c: &mut Canvas, text: impl Into<Said>) {
        self.at.y += 8.;
        self.next_line(c, text);
    }

    /// More of Yori's own words, right under the last.
    pub fn next_line(&mut self, c: &mut Canvas, text: impl Into<Said>) {
        let text = c.look.show(text);
        self.lines(c, plain(c), 0., &text);
    }

    /// Room `height` tall for a control.
    pub fn row(&mut self, height: f32) -> Rect {
        self.at.y += 8.;
        let row = Rect { h: height, ..self.at };
        self.at.y += height;
        row
    }

    /// The publisher's Markdown.
    pub fn publisher(&mut self, c: &mut Canvas, text: &str) {
        for block in parse(text) {
            self.block(c, block);
        }
    }

    pub fn item(&mut self, c: &mut Canvas, marker: &str, text: impl Into<Said>) {
        self.at.y += 4.;
        let body = plain(c);
        let (marker, text) = (c.look.show(Theirs::typed(marker)), c.look.show(text));
        let indent = c.measure(body, marker.text()).max(8.) + 10.;
        self.line(c, body, marker);
        self.lines(c, body, indent, &text);
    }

    fn block(&mut self, c: &mut Canvas, block: Block) {
        match block {
            Block::Heading { level, text } => {
                self.at.y += 14.;
                let size = c.look.ui_size + if level == 1 { 3. } else { 1. };
                self.lines(
                    c,
                    Type { face: Face::UiSemibold, size, colour: c.ui().text },
                    0.,
                    &c.look.show(Theirs::typed(text)),
                );
            }
            Block::Item { marker, text } => self.item(c, &marker, Theirs::typed(text)),
            Block::Paragraph(text) => {
                self.at.y += 8.;
                self.lines(c, plain(c), 0., &c.look.show(Theirs::typed(text)));
            }
            Block::Code(lines) => {
                self.at.y += 8.;
                let style = Type { face: Face::Mono, ..plain(c) };
                for line in lines {
                    if line.is_empty() {
                        self.at.y += line_height(style);
                        continue;
                    }
                    self.lines(c, style, 12., &c.look.show(Theirs::typed(line)));
                }
            }
        }
    }

    /// `text` over as many lines as it needs, `indent` in from the left.
    fn lines(&mut self, c: &mut Canvas, style: Type, indent: f32, text: &Shown) {
        let width = self.at.w.min(MEASURE) - indent;
        let left = self.at.x;
        self.at.x += indent;
        for line in c.wrap(style, text, width) {
            self.line(c, style, line);
            self.at.y += line_height(style);
        }
        self.at.x = left;
    }

    fn line(&self, c: &mut Canvas, style: Type, text: Shown) {
        let row = Rect { h: line_height(style), ..self.at };
        if row.bottom() > self.view.y && row.y < self.view.bottom() {
            c.text(row, style, text);
        }
    }
}

fn line_height(style: Type) -> f32 {
    (style.size * 1.7).round()
}
