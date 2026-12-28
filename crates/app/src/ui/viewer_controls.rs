//! Viewer pane-bar controls (Preview / Source toggle, image zoom controls)
//! and click / keyboard actions for rich file viewers.

use super::App;
use super::canvas::{Canvas, Type};
use super::scene::Target;
use super::text::Face;
use crate::language::messages::files;
use crate::language::{Said, Shown, Theirs};
use crate::model::layout::{PaneId, Rect};
use crate::model::viewer::{Preview, Viewer, ViewerMode, size_words};

/// Clickable control on a rich viewer pane bar or inside a Markdown preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlHit {
    /// Switch an SVG or Markdown viewer to Preview mode.
    Preview(PaneId),
    /// Switch an SVG or Markdown viewer to Source mode.
    Source(PaneId),
    /// Zoom an image/SVG viewer out.
    ZoomOut(PaneId),
    /// Switch an image/SVG viewer between Fit and 100%.
    ZoomReset(PaneId),
    /// Zoom an image/SVG viewer in.
    ZoomIn(PaneId),
    /// Clickable link inside a Markdown preview.
    MarkdownLink {
        /// The viewer's pane.
        pane: PaneId,
        /// The link as the document has it.
        href: String,
    },
}

/// One step of a picture's zoom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Zoom {
    In,
    Out,
    /// Between Fit and 100%.
    ToggleFit,
}

/// The room left on a viewer's pane bar.
#[derive(Clone, Copy)]
pub(super) struct BarRoom {
    /// The bar.
    pub(super) bar: Rect,
    /// Where the room ends.
    pub(super) right: f32,
    /// The size of the bar's text.
    pub(super) size: f32,
}

impl BarRoom {
    /// Where controls `width` wide together start, right against the end of
    /// the room, unless that leaves too little for the file's name.
    fn start_of(&self, width: f32) -> Option<f32> {
        let x = self.right - width;
        (x >= self.bar.x + LEAST_NAME_WIDTH).then_some(x)
    }

    /// The top of what is `height` tall and centred in the bar.
    fn top_of(&self, height: f32) -> f32 {
        self.bar.y + (self.bar.h - height) / 2.0
    }
}

/// The room the pane bar's controls leave for the file's name.
const LEAST_NAME_WIDTH: f32 = 140.0;
/// How tall the pane bar's controls are.
const CONTROL_HEIGHT: f32 = 18.0;

/// Draw rich viewer pane-bar controls right-to-left from the end of `room`,
/// returning the remaining right edge for notes and title.
pub(super) fn draw_bar_controls(c: &mut Canvas, pane: PaneId, v: &Viewer, mut room: BarRoom) -> f32 {
    if v.has_preview_toggle() {
        room.right = draw_mode_pill(c, pane, v.mode, room);
    }
    if v.shows_image_canvas() {
        room.right = draw_zoom_controls(c, pane, v, room);
    }
    room.right
}

/// Notes shown right-to-left on the viewer's pane bar, each with whether it
/// is drawn in the accent.
pub(super) fn bar_notes(v: &Viewer) -> Vec<(Said, bool)> {
    let rich = rich_bar_notes(v);
    if !rich.is_empty() {
        return rich;
    }
    let quiet = |said: Said| (said, false);
    let mut notes: Vec<(Said, bool)> = match &v.shown {
        crate::model::viewer::Shown::Doc(d) => d.notes().into_iter().map(quiet).collect(),
        _ => Vec::new(),
    };
    // Why its source is shown and not its preview.
    if !v.in_preview()
        && let Some(why) = v.preview().and_then(Preview::error)
    {
        notes.push(quiet(why.clone()));
    }
    if let Some(d) = v.doc().and_then(|d| d.language) {
        notes.push(quiet(Theirs::name(d).into()));
    }
    if let Some(ed) = &v.editor
        && ed.cursor_count() > 1
    {
        notes.push(quiet(files::cursors(ed.cursor_count() as u64).into()));
    }
    if let Some((status, needs_you)) = bar_status(v) {
        notes.push((status.into(), needs_you));
    }
    notes
}

fn bar_status(v: &Viewer) -> Option<(crate::language::Message, bool)> {
    if v.is_image() || v.in_preview() {
        return None;
    }
    if !v.is_editable() {
        Some((files::read_only(), false))
    } else if v.conflict.is_some() {
        Some((files::changed_on_disk(), true))
    } else if v.saving {
        Some((files::saving(), false))
    } else if v.is_dirty() {
        Some((files::unsaved(), true))
    } else {
        None
    }
}

/// Extra metadata notes for image and SVG viewers shown on the pane bar.
fn rich_bar_notes(v: &Viewer) -> Vec<(Said, bool)> {
    let quiet = |said: Said| (said, false);
    if let Some(img) = v.image_doc() {
        let mut out = vec![
            quiet(Theirs::name(img.format.label()).into()),
            quiet(Theirs::number(format!("{} × {}", img.width, img.height)).into()),
        ];
        if img.frames > 1 {
            out.push(quiet(files::image_frames(img.frames as u64).into()));
        }
        out.push(quiet(size_words(img.size).into()));
        return out;
    }
    if v.in_preview()
        && let Some(Ok(svg)) = v.svg_result()
        && let Some(doc) = v.doc()
    {
        return vec![
            quiet(Theirs::name("SVG").into()),
            quiet(Theirs::number(format!("{} × {}", svg.width, svg.height)).into()),
            quiet(size_words(doc.size).into()),
        ];
    }
    Vec::new()
}

fn draw_mode_pill(c: &mut Canvas, pane: PaneId, mode: ViewerMode, room: BarRoom) -> f32 {
    let preview_label = c.look.show(files::preview());
    let source_label = c.look.show(files::source());
    let preview_w = c.fonts.measure(Face::Ui, room.size, preview_label.text()).ceil() + 12.0;
    let source_w = c.fonts.measure(Face::Ui, room.size, source_label.text()).ceil() + 12.0;
    let pill_w = preview_w + source_w + 2.0;
    let Some(x) = room.start_of(pill_w) else { return room.right };
    let pill = Rect::new(x, room.top_of(CONTROL_HEIGHT), pill_w, CONTROL_HEIGHT);
    c.s.boxed(pill, c.look.theme.ui.pane, c.look.theme.ui.border, 1.0, 5.0);
    let preview = Rect::new(pill.x + 1.0, pill.y + 1.0, preview_w, 16.0);
    let source = Rect::new(preview.right(), pill.y + 1.0, source_w, 16.0);
    let size = room.size;
    draw_seg(
        c,
        SegBtn {
            rect: preview,
            label: preview_label,
            active: mode == ViewerMode::Preview,
            target: Target::ViewerControl(ControlHit::Preview(pane)),
            size,
        },
    );
    draw_seg(
        c,
        SegBtn {
            rect: source,
            label: source_label,
            active: mode == ViewerMode::Source,
            target: Target::ViewerControl(ControlHit::Source(pane)),
            size,
        },
    );
    pill.x - 10.0
}

struct SegBtn {
    rect: Rect,
    label: Shown,
    active: bool,
    target: Target,
    size: f32,
}

fn draw_seg(c: &mut Canvas, btn: SegBtn) {
    let SegBtn { rect, label, active, target, size } = btn;
    let ui = c.ui();
    let hovered = c.look.hover.as_ref() == Some(&target);
    if active {
        c.s.rect(rect, ui.selected, 4.0);
    } else if hovered {
        c.s.rect(rect, ui.selected.with_alpha(0.5), 4.0);
    }
    let colour = if active || hovered { ui.pane_bar_title } else { ui.pane_bar_text };
    text_in_middle(c, rect, Type { face: Face::Ui, size, colour }, label.clone());
    c.s.hit_area(rect, target, label);
}

fn text_in_middle(c: &mut Canvas, rect: Rect, set: Type, text: Shown) {
    let width = c.measure(set, text.text());
    c.text(Rect { x: rect.x + (rect.w - width) / 2.0, ..rect }, set, text);
}

fn draw_zoom_controls(c: &mut Canvas, pane: PaneId, v: &Viewer, room: BarRoom) -> f32 {
    let fit_label = match v.zoom_label() {
        Some(percent) => c.look.show(Theirs::number(percent)),
        None => c.look.show(files::fit()),
    };
    let fit_w = c.fonts.measure(Face::Ui, room.size, fit_label.text()).ceil().max(26.0) + 10.0;
    let Some(x) = room.start_of(18.0 + fit_w + 18.0 + 4.0) else { return room.right };
    let y = room.top_of(CONTROL_HEIGHT);
    let out = Rect::new(x, y, 18.0, CONTROL_HEIGHT);
    let fit = Rect::new(out.right() + 2.0, y, fit_w, CONTROL_HEIGHT);
    let zoom_in = Rect::new(fit.right() + 2.0, y, 18.0, CONTROL_HEIGHT);
    let (look, size) = (c.look, room.size);
    let buttons = [
        (out, look.show(Theirs::typed("−")), ControlHit::ZoomOut(pane), files::zoom_out()),
        (fit, fit_label, ControlHit::ZoomReset(pane), files::zoom_reset()),
        (zoom_in, look.show(Theirs::typed("+")), ControlHit::ZoomIn(pane), files::zoom_in()),
    ];
    for (rect, text, hit, tip) in buttons {
        draw_zoom_btn(c, ZoomBtn { rect, text, target: Target::ViewerControl(hit), tip: look.show(tip), size });
    }
    x - 10.0
}

struct ZoomBtn {
    rect: Rect,
    text: Shown,
    target: Target,
    tip: Shown,
    size: f32,
}

fn draw_zoom_btn(c: &mut Canvas, btn: ZoomBtn) {
    let ZoomBtn { rect, text, target, tip, size } = btn;
    let ui = c.ui();
    let hovered = c.look.hover.as_ref() == Some(&target);
    if hovered {
        c.s.rect(rect, ui.selected, 4.0);
    }
    let colour = if hovered { ui.pane_bar_title } else { ui.pane_bar_text };
    text_in_middle(c, rect, Type { face: Face::Ui, size, colour }, text);
    c.s.hit_area(rect, target, tip);
}

impl App {
    /// Handle a left click on a rich viewer control or Markdown preview link.
    pub(super) fn press_viewer_control(&mut self, hit: ControlHit) {
        match hit {
            ControlHit::Preview(pane) => self.set_viewer_mode(pane, ViewerMode::Preview),
            ControlHit::Source(pane) => self.set_viewer_mode(pane, ViewerMode::Source),
            ControlHit::ZoomOut(pane) => self.zoom_viewer(pane, Zoom::Out),
            ControlHit::ZoomReset(pane) => self.zoom_viewer(pane, Zoom::ToggleFit),
            ControlHit::ZoomIn(pane) => self.zoom_viewer(pane, Zoom::In),
            ControlHit::MarkdownLink { pane, href } => self.open_markdown_link(pane, &href),
        }
        self.redraw();
    }

    fn set_viewer_mode(&mut self, pane: PaneId, mode: ViewerMode) {
        if let Some(v) = self.workspace.viewers.get_mut(&pane) {
            v.set_mode(mode);
        }
        self.close_find_without_text();
    }

    /// Follow a link of the Markdown preview in `pane`.
    fn open_markdown_link(&mut self, pane: PaneId, href: &str) {
        match self.workspace.follow_markdown_link(pane, href) {
            Ok(Some(outside)) => self.links.open(&outside),
            Ok(None) => {}
            Err(why) => self.workspace.say(why),
        }
    }

    /// Zoom an image or SVG viewer about the middle of its pane.
    pub(super) fn zoom_viewer(&mut self, pane: PaneId, zoom: Zoom) {
        let dpi = self.ui().scale as f32;
        let Some((view, natural)) = self.image_viewport(pane) else { return };
        let Some(v) = self.workspace.viewers.get_mut(&pane) else { return };
        match zoom {
            Zoom::In => v.image_view.zoom_in(view, natural),
            Zoom::Out => v.image_view.zoom_out(view, natural),
            Zoom::ToggleFit => v.image_view.toggle_fit(view, natural),
        }
        v.look_at_svg(view, dpi);
    }

    /// Move the picture in `pane` by `by` logical pixels, if it shows one.
    pub(super) fn pan_viewer(&mut self, pane: PaneId, by: (f32, f32)) {
        let Some((view, natural)) = self.image_viewport(pane) else { return };
        if let Some(v) = self.workspace.viewers.get_mut(&pane) {
            v.image_view.pan_by(by, view, natural);
        }
    }

    /// The room the picture in `pane` is drawn in, and the picture's own size.
    fn image_viewport(&self, pane: PaneId) -> Option<((f32, f32), (u32, u32))> {
        let picture = self.workspace.viewers.get(&pane)?.active_surface()?;
        let g = self.workspace.win().geometry?;
        let (_, rect) = self.workspace.pane_rects().into_iter().find(|(p, _)| *p == pane)?;
        let inner = g.terminal_rect(rect);
        Some(((inner.w, inner.h), (picture.width, picture.height)))
    }
}
