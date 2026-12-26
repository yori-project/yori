use super::{ROW, button, shown};
use crate::model::handover::{Draft, Hit, protocol::Phase};
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use crate::ui::canvas::{Canvas, Type};
use crate::ui::text::Face;

pub(super) fn draw(canvas: &mut Canvas, workspace: &Workspace, draft: &Draft, row: Rect) {
    match draft.phase {
        Phase::Editing => {
            let name = draft
                .agent
                .as_ref()
                .and_then(|id| workspace.catalog.get(id))
                .map_or("Choose an agent".into(), |entry| format!("Agent: {} (change)", entry.name));
            pair(canvas, row, [(&name, Hit::Agent), ("Start chosen agent", Hit::Start)]);
        }
        Phase::Destination(_) => pair(
            canvas,
            row,
            [("Show destination prompt", Hit::ShowDestination), ("Prompt ready: paste without Enter", Hit::Paste)],
        ),
        Phase::Sent(_) => button(canvas, row, "Show destination", Hit::ShowDestination),
        Phase::Unavailable => button(canvas, row, "Recheck source and review again", Hit::Inspect),
        _ => {
            let set = Type { face: Face::Ui, size: canvas.look.ui_size, colour: canvas.ui().secondary };
            let label = shown(
                canvas,
                match draft.phase {
                    Phase::Inspecting => "Checking the exact private owner source…",
                    Phase::Starting(_) => "Starting the chosen agent; no brief is sent…",
                    Phase::Sending(_) => "Sending once to the checked launch; no Enter…",
                    _ => "Outcome uncertain: inspect the normal listing; do not repeat start or paste.",
                },
            );
            canvas.fitted_shown(row, set, label);
        }
    }
}

pub(super) fn banner(canvas: &mut Canvas) {
    let width = (canvas.s.size.0.min(600.0) - 32.0).max(1.0);
    let row = Rect::new((canvas.s.size.0 - width) / 2.0, canvas.s.size.1 - ROW - 16.0, width, ROW);
    button(canvas, row, "Handover: review brief after checking the intended agent prompt", Hit::Review);
}

fn pair(canvas: &mut Canvas, row: Rect, buttons: [(&str, Hit); 2]) {
    let width = (row.w - 8.0) / 2.0;
    button(canvas, Rect::new(row.x, row.y, width, row.h), buttons[0].0, buttons[0].1);
    button(canvas, Rect::new(row.x + width + 8.0, row.y, width, row.h), buttons[1].0, buttons[1].1);
}
