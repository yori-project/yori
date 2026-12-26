mod actions;
mod editor;
mod input;
mod surface;
mod window;

pub(super) use window::ReviewWindows;

use super::canvas::{Canvas, Type};
use super::scene::{Look, Scene, Target};
use super::text::{Face, Fonts};
use crate::language::{Said, Shown};
use crate::model::handover::ownership::ReviewId;
use crate::model::handover::{Context, Draft, Hit, MAX_BRIEF};
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;

const PAD: f32 = 16.0;
const ROW: f32 = 28.0;

#[derive(Default, Clone, Copy)]
pub(super) struct EditorScroll {
    pub(super) top: usize,
    pub(super) left: f32,
    pub(super) follow: bool,
    pub(super) rows: usize,
}

pub(super) fn shown(canvas: &Canvas<'_, '_>, text: impl Into<String>) -> Shown {
    canvas.look.languages.show(&Said::AsSent(text.into()))
}

/// Draw the compact banner on the source window while a handover draft exists,
/// letting the owner raise the dedicated review window after checking the prompt.
pub(super) fn draw_banner(scene: &mut Scene, workspace: &Workspace, look: &Look, fonts: &mut Fonts) {
    if workspace.win().handover.is_none() {
        return;
    }
    let mut canvas = Canvas { s: scene, look, fonts };
    actions::banner(&mut canvas);
}

/// Draw the full handover brief editor inside its dedicated native review window.
pub(super) fn draw_window(
    canvas: &mut Canvas<'_, '_>,
    workspace: &Workspace,
    review: ReviewId,
    scroll: &mut EditorScroll,
) {
    let Some(draft) = workspace.handover_draft(review) else { return };
    let (width, height) = canvas.s.size;
    let area = Rect::new(0.0, 0.0, width, height);
    canvas.s.rect(area, canvas.ui().dialog, 0.0);
    let empty = shown(canvas, "");
    canvas.s.hit_area(area, Target::Handover(Hit::Card), empty);
    let inner = Rect::new(PAD, PAD, (width - 2.0 * PAD).max(1.0), ROW);
    header(canvas, workspace, draft, inner);
    context_buttons(canvas, Rect::new(inner.x, inner.y + ROW * 3.0, inner.w, ROW));
    actions::draw(canvas, workspace, draft, Rect::new(inner.x, inner.y + ROW * 4.0 + 4.0, inner.w, ROW));
    let editor = Rect::new(inner.x, inner.y + ROW * 5.0 + 8.0, inner.w, (height - ROW * 10.0 - 2.0 * PAD).max(ROW));
    editor::draw(canvas, draft, editor, scroll);
    footer(canvas, draft, Rect::new(inner.x, height - ROW * 4.0 - PAD, inner.w, ROW * 4.0));
}

fn header(canvas: &mut Canvas, workspace: &Workspace, draft: &Draft, row: Rect) {
    let colours = canvas.ui();
    let title = Type { face: Face::UiSemibold, size: canvas.look.ui_size + 2.0, colour: colours.text };
    let heading = shown(canvas, "Hand over to another agent");
    canvas.text(row, title, heading);
    let name = workspace.machines.get(draft.machine()).map_or("unavailable", |machine| machine.name.as_str());
    let description = shown(canvas, format!("{} · {}", name, draft.source.folder.display()));
    let text = Type { face: Face::Ui, size: canvas.look.ui_size, colour: colours.secondary };
    canvas.fitted_shown(Rect::new(row.x, row.y + ROW, row.w, ROW), text, description);
    let subtitle = shown(canvas, "Review your task and next steps. The original terminal stays open.");
    canvas.fitted_shown(Rect::new(row.x, row.y + ROW * 2.0, row.w, ROW), text, subtitle);
}

fn context_buttons(canvas: &mut Canvas, row: Rect) {
    let actions = [
        ("Include selection", Context::Selection),
        ("Include recent text", Context::Recent),
        ("Include Git context", Context::Git),
    ];
    let width = row.w / actions.len() as f32;
    for (index, (label, context)) in actions.into_iter().enumerate() {
        button(canvas, Rect::new(row.x + index as f32 * width, row.y, width - 6.0, ROW), label, Hit::Include(context));
    }
}

fn footer(canvas: &mut Canvas, draft: &Draft, area: Rect) {
    let colours = canvas.ui();
    let set = Type { face: Face::Ui, size: canvas.look.ui_size * 0.9, colour: colours.secondary };
    let status = shown(
        canvas,
        format!(
            "{} / {} bytes · context at most 16 KiB · recent text at most 100 lines",
            draft.editor.text().len(),
            MAX_BRIEF
        ),
    );
    canvas.fitted_shown(Rect::new(area.x, area.y, area.w, ROW), set, status);
    let notice = shown(
        canvas,
        draft.notice.as_deref().unwrap_or("Use arrows, Home/End and Page Up/Down to review the whole brief."),
    );
    canvas.fitted_shown(Rect::new(area.x, area.y + ROW, area.w, ROW), set, notice);
    let privacy = shown(canvas, "After paste, the agent and normal terminal output history may store the brief.");
    canvas.fitted_shown(Rect::new(area.x, area.y + ROW * 2.0, area.w, ROW), set, privacy);
    let button_width = (area.w / 2.0 - 4.0).max(1.0);
    button(canvas, Rect::new(area.x, area.y + ROW * 3.0, button_width, ROW), "Copy reviewed brief", Hit::Copy);
    button(
        canvas,
        Rect::new(area.right() - button_width, area.y + ROW * 3.0, button_width, ROW),
        "Close brief",
        Hit::Close,
    );
}

fn button(canvas: &mut Canvas, area: Rect, label: &str, hit: Hit) {
    let colours = canvas.ui();
    let target = Target::Handover(hit);
    let fill = if canvas.look.hover.as_ref() == Some(&target) { colours.selected } else { colours.field };
    canvas.s.boxed(area, fill, colours.button_border, 1.0, 6.0);
    let set = Type { face: Face::UiMedium, size: canvas.look.ui_size, colour: colours.text };
    let words = shown(canvas, label);
    canvas.fitted_shown(Rect::new(area.x + 8.0, area.y, (area.w - 16.0).max(0.0), area.h), set, words.clone());
    canvas.s.hit_area(area, target, words);
}
