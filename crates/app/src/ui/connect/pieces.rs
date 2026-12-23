//! The Connect card's pieces: its runs of text and wrapped paragraphs,
//! buttons, links, headings, copyable lines and fields, each in the
//! card's look. Its own module as what every step of the card draws with.

use super::{BUTTON, FIELD, Hit};
use crate::model::connect::FieldId;
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::ui::scene::{Item, Look, Scene, Target, baseline, over};
use crate::ui::text::{Face, Fonts};

#[allow(clippy::too_many_arguments)] // one run of text: where, in what, and what
pub(super) fn text(
    s: &mut Scene,
    fonts: &Fonts,
    face: Face,
    size: f32,
    x: f32,
    y: f32,
    h: f32,
    colour: Rgba,
    t: String,
) {
    s.items.push(Item::Text {
        x,
        baseline: baseline(fonts, face, size, y, h),
        face,
        size,
        spacing: 0.0,
        colour,
        text: t.into(),
    });
}

/// `t` broken into lines at most `width` wide, at spaces.
pub(super) fn wrap(fonts: &mut Fonts, face: Face, size: f32, t: &str, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in t.split(' ') {
        let tried = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if !line.is_empty() && fonts.measure(face, size, &tried) > width {
            lines.push(std::mem::replace(&mut line, word.to_string()));
        } else {
            line = tried;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines.into_iter().map(|l| fonts.fit(face, size, &l, width)).collect()
}

/// `t` in the mono face broken into lines at most `width` wide, at any
/// character: an address or a key has no spaces to break at.
pub(super) fn mono_lines(fonts: &mut Fonts, size: f32, t: &str, width: f32) -> Vec<String> {
    let per = (width / fonts.measure(Face::Mono, size, "0")).floor().max(1.0) as usize;
    t.chars().collect::<Vec<_>>().chunks(per).map(|chunk| chunk.iter().collect()).collect()
}

/// How a line is drawn: its face, size and colour.
#[derive(Debug, Clone, Copy)]
pub(super) struct Style {
    pub face: Face,
    pub size: f32,
    pub colour: Rgba,
}

/// `t` wrapped and each line centred in `at`'s width, from its top, a
/// line each 1.5 sizes: where it ends.
pub(super) fn centred(s: &mut Scene, fonts: &mut Fonts, at: Rect, style: Style, t: &str) -> f32 {
    let line_h = (style.size * 1.5).round();
    let mut y = at.y;
    for line in wrap(fonts, style.face, style.size, t, at.w) {
        let x = at.x + ((at.w - fonts.measure(style.face, style.size, &line)) / 2.0).round();
        text(s, fonts, style.face, style.size, x, y, line_h, style.colour, line);
        y += line_h;
    }
    y
}

/// Wrapped text from `y`, a line each 1.5 sizes: where it ends.
#[allow(clippy::too_many_arguments)] // a paragraph: where, in what, and what
pub(super) fn para(s: &mut Scene, fonts: &mut Fonts, size: f32, x: f32, y: f32, w: f32, colour: Rgba, t: &str) -> f32 {
    let line_h = (size * 1.5).round();
    let mut y = y;
    for line in wrap(fonts, Face::Ui, size, t, w) {
        text(s, fonts, Face::Ui, size, x, y, line_h, colour, line);
        y += line_h;
    }
    y
}

/// The card's sizes and colours, from the theme and the UI's size.
pub(super) struct Ink<'a> {
    pub(super) look: &'a Look<'a>,
    /// Body text.
    pub(super) base: f32,
    /// Small text: links, notes, a row's address.
    pub(super) small: f32,
    /// Headings: spaced capitals.
    label: f32,
}

impl<'a> Ink<'a> {
    pub(super) fn new(look: &'a Look<'a>) -> Ink<'a> {
        let base = look.ui_size;
        Ink { look, base, small: base * 12.0 / 13.0, label: base * 11.0 / 13.0 }
    }

    pub(super) fn hovered(&self, hit: &Hit) -> bool {
        matches!(&self.look.hover, Some(Target::Connect(h)) if h == hit)
    }

    pub(super) fn line_h(&self) -> f32 {
        (self.small * 1.5).round()
    }
}

/// A button `label` at `(x, y)`: the accent's (`primary`) or outlined, as
/// wide as its label needs. Its width.
#[allow(clippy::too_many_arguments)] // a control: where, what, and how it looks
pub(super) fn button(
    s: &mut Scene,
    ink: &Ink,
    fonts: &mut Fonts,
    x: f32,
    y: f32,
    label: &str,
    name: &str,
    hit: Hit,
    primary: bool,
) -> f32 {
    let ui = &ink.look.theme.ui;
    let face = Face::UiSemibold;
    let w = button_w(fonts, ink, label);
    let rect = Rect::new(x, y, w, BUTTON);
    let hovered = ink.hovered(&hit);
    if primary {
        s.rect(rect, if hovered { over(ui.text.with_alpha(0.12), ui.accent) } else { ui.accent }, BUTTON / 2.0);
    } else {
        s.rect(rect, if hovered { ui.selected } else { over(ui.text.with_alpha(0.1), ui.dialog) }, BUTTON / 2.0);
    }
    let colour = if primary { ui.text_on_accent } else { ui.text };
    text(s, fonts, face, ink.base, x + 14.0, y, BUTTON, colour, label.to_string());
    s.hit_area(rect, Target::Connect(hit), name.to_string());
    w
}

/// A button `label` at `(x, y)` that can't be pressed yet: dimmed, and
/// nothing to click. Its width.
pub(super) fn disabled_button(s: &mut Scene, ink: &Ink, fonts: &mut Fonts, at: (f32, f32), label: &str) -> f32 {
    let ui = &ink.look.theme.ui;
    let (x, y) = at;
    let w = button_w(fonts, ink, label);
    s.rect(Rect::new(x, y, w, BUTTON), over(ui.text.with_alpha(0.06), ui.dialog), BUTTON / 2.0);
    text(s, fonts, Face::UiSemibold, ink.base, x + 14.0, y, BUTTON, ui.label, label.to_string());
    w
}

/// The width a button `label` takes.
pub(super) fn button_w(fonts: &mut Fonts, ink: &Ink, label: &str) -> f32 {
    fonts.measure(Face::UiSemibold, ink.base, label) + 28.0
}

/// A small link in the rows' colour, `h` high at `(x, y)`: its width.
#[allow(clippy::too_many_arguments)] // a control: where, what, and how it looks
pub(super) fn link(s: &mut Scene, ink: &Ink, fonts: &mut Fonts, x: f32, y: f32, h: f32, label: &str, hit: Hit) -> f32 {
    let ui = &ink.look.theme.ui;
    let colour = if ink.hovered(&hit) { ui.text } else { ui.secondary };
    let w = fonts.measure(Face::Ui, ink.small, label);
    text(s, fonts, Face::Ui, ink.small, x, y, h, colour, label.to_string());
    s.hit_area(Rect::new(x, y, w, h), Target::Connect(hit), label.to_string());
    w
}

/// A small heading in spaced capitals, as the sidebar's section labels,
/// with a quiet `aside` after it ("looking…").
/// Where it ends.
pub(super) fn heading(
    s: &mut Scene,
    ink: &Ink,
    fonts: &mut Fonts,
    x: f32,
    y: f32,
    label: &str,
    aside: Option<&str>,
) -> f32 {
    let ui = &ink.look.theme.ui;
    let h = 20.0;
    let caps = label.to_uppercase();
    s.items.push(Item::Text {
        x,
        baseline: baseline(fonts, Face::UiSemibold, ink.label, y, h),
        face: Face::UiSemibold,
        size: ink.label,
        spacing: 0.8,
        colour: ui.label,
        text: caps.clone().into(),
    });
    if let Some(aside) = aside {
        let w = fonts.measure(Face::UiSemibold, ink.label, &caps) + 0.8 * caps.chars().count() as f32;
        text(s, fonts, Face::Ui, ink.small, x + w + 10.0, y, h, ui.label.with_alpha(0.8), aside.to_string());
    }
    y + h + 4.0
}

/// A command or a config line to copy: mono in a field's box, with a
/// small copy icon. Where it ends.
pub(super) fn copyable(s: &mut Scene, ink: &Ink, fonts: &mut Fonts, x: f32, y: f32, line: &str) -> f32 {
    let ui = &ink.look.theme.ui;
    let hit = Hit::Copy(line.to_string());
    let tw = fonts.measure(Face::Mono, ink.small, line);
    let rect = Rect::new(x, y, tw + 10.0 + 8.0 + 14.0 + 10.0, 26.0);
    let hovered = ink.hovered(&hit);
    s.boxed(rect, if hovered { ui.selected } else { ui.field }, ui.divider, 1.0, 8.0);
    text(s, fonts, Face::Mono, ink.small, x + 10.0, y, rect.h, ui.secondary, line.to_string());
    // Two squares, one over the other.
    let (ix, iy) = (x + 10.0 + tw + 8.0, y + 6.5);
    let colour = if hovered { ui.text } else { ui.label };
    let st = crate::ui::files::STROKE;
    s.boxed(Rect::new(ix, iy, 9.0, 9.0), Rgba::default(), colour, st, 2.0);
    s.boxed(Rect::new(ix + 4.0, iy + 4.0, 9.0, 9.0), if hovered { ui.selected } else { ui.field }, colour, st, 2.0);
    s.hit_area(rect, Target::Connect(hit), format!("Copy {line}"));
    rect.bottom()
}

/// A field's box: what's typed (or a placeholder) and the caret. Where it ends.
#[allow(clippy::too_many_arguments)] // a control: where, what, and how it looks
pub(super) fn field_box(
    s: &mut Scene,
    ink: &Ink,
    fonts: &mut Fonts,
    w: &Workspace,
    id: FieldId,
    rect: Rect,
    placeholder: &str,
    mono: bool,
) -> f32 {
    let ui = &ink.look.theme.ui;
    let c = &w.connect;
    let editing = c.editing == Some(id);
    s.boxed(rect, ui.field, if editing { ui.accent } else { ui.dialog_border }, 1.0, 12.0);
    let face = if mono { Face::Mono } else { Face::Ui };
    // A password is drawn as dots, never as itself.
    let dots;
    let typed = if id == FieldId::Password {
        dots = "•".repeat(c.field(id).chars().count());
        dots.as_str()
    } else {
        c.field(id)
    };
    let room = rect.w - 24.0 - 4.0;
    if typed.is_empty() {
        let p = fonts.fit(Face::Ui, ink.base, placeholder, room);
        text(s, fonts, Face::Ui, ink.base, rect.x + 12.0, rect.y, rect.h, ui.label, p);
    } else {
        // The end of what's typed shows, where the caret is.
        let chars: Vec<char> = typed.chars().collect();
        let mut from = 0;
        let mut shown = typed.to_string();
        while from + 1 < chars.len() && fonts.measure(face, ink.base, &shown) > room {
            from += 1;
            shown = format!("…{}", chars[from..].iter().collect::<String>());
        }
        text(s, fonts, face, ink.base, rect.x + 12.0, rect.y, rect.h, ui.text, shown);
    }
    if editing && ink.look.focused {
        let shown_w = if typed.is_empty() { 0.0 } else { fonts.measure(face, ink.base, typed).min(room) };
        s.rect(Rect::new((rect.x + 12.0 + shown_w + 1.0).round(), rect.y + 9.0, 1.5, rect.h - 18.0), ui.accent, 0.0);
    }
    s.hit_area(rect, Target::Connect(Hit::Field(id)), id.label().to_string());
    rect.bottom()
}

/// A field with its label above. Where it ends.
#[allow(clippy::too_many_arguments)] // a control: where, what, and how it looks
pub(super) fn field(
    s: &mut Scene,
    ink: &Ink,
    fonts: &mut Fonts,
    w: &Workspace,
    id: FieldId,
    x: f32,
    y: f32,
    width: f32,
    placeholder: &str,
    mono: bool,
) -> f32 {
    let ui = &ink.look.theme.ui;
    text(s, fonts, Face::Ui, ink.small, x, y, 18.0, ui.muted, id.label().to_string());
    field_box(s, ink, fonts, w, id, Rect::new(x, y + 18.0 + 4.0, width, FIELD), placeholder, mono)
}
