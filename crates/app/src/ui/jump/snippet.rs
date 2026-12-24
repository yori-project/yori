//! A snippet in Jump anywhere: beside its name the start of its command,
//! under the results more of the selected one's, since Enter runs it, and
//! what Enter does in the footer.

use crate::model::jump::Jump;
use crate::model::layout::Rect;
use crate::model::snippets::shown_command;
use crate::ui::canvas::{Canvas, Type};
use crate::ui::snippets::{more_lines, one_line};
use crate::ui::text::Face;

/// The lines of the selected one's command shown, at most.
const MOST: usize = 3;
/// A line's height, and the room around them.
const LINE: f32 = 18.0;
const PAD: f32 = 8.0;
/// How much of a row the start of its command may take.
const SHARE: f32 = 0.5;

/// The start of `command` at the right end of a result's `row`, in
/// `colour`: where it starts.
pub(super) fn detail(c: &mut Canvas, command: &str, row: Rect, colour: crate::model::theme::Rgba) -> f32 {
    let set = Type { face: Face::Mono, size: c.look.ui_size * 11.5 / 13.0, colour };
    let shown = one_line(c, set, command, row.w * SHARE);
    let x = row.right() - 12.0 - c.measure(set, &shown);
    c.text(Rect { x, ..row }, set, shown);
    x
}

/// How tall [`preview`] is: nothing with no snippet selected.
pub(super) fn preview_height(jump: &Jump) -> f32 {
    let Some(command) = jump.selected_snippet() else { return 0.0 };
    let (lines, more) = shown_command(command, MOST);
    (lines.len() + usize::from(more > 0)) as f32 * LINE + 2.0 * PAD
}

/// The selected snippet's command in `at`, a line each, cut to fit.
pub(super) fn preview(c: &mut Canvas, jump: &Jump, at: Rect) {
    let Some(command) = jump.selected_snippet() else { return };
    let ui = c.ui();
    c.s.rect(at, ui.field, 10.0);
    let (lines, more) = shown_command(command, MOST);
    let mut line = Rect::new(at.x + 12.0, at.y + PAD, at.w - 24.0, LINE);
    let set = Type { face: Face::Mono, size: c.look.ui_size * 11.5 / 13.0, colour: ui.secondary };
    for text in lines {
        c.fitted(line, set, &text);
        line.y += LINE;
    }
    if more > 0 {
        c.text(line, Type { face: Face::Ui, colour: ui.label, ..set }, more_lines(more));
    }
}

/// What Enter does with what is selected: a snippet runs, in `runs_in`
/// where the terminal's program isn't a shell; the rest opens.
pub(super) fn enter_does(jump: &Jump, runs_in: Option<&str>) -> String {
    match (jump.selected_snippet(), runs_in) {
        (None, _) => "open".into(),
        (Some(_), None) => "run".into(),
        (Some(_), Some(program)) => format!("run in {program}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::jump::{Item, Target};

    fn picking(target: Target, detail: &str) -> Jump {
        Jump::new(vec![Item { target, title: "Test".into(), detail: detail.into(), key: None }], &[])
    }

    #[test]
    fn the_footer_names_the_program_a_snippet_would_run_in_unless_it_is_a_shell() {
        let snippet = picking(Target::Snippet("t".into()), "cargo test");
        assert_eq!(enter_does(&snippet, None), "run");
        assert_eq!(enter_does(&snippet, Some("Vim")), "run in Vim");
        let theme = picking(Target::Theme("dark".into()), "");
        assert_eq!(enter_does(&theme, Some("Vim")), "open");
    }

    #[test]
    fn the_preview_is_as_tall_as_what_it_shows_and_none_without_a_snippet() {
        assert_eq!(preview_height(&picking(Target::Theme("dark".into()), "")), 0.0);
        let height = |command: &str| preview_height(&picking(Target::Snippet("t".into()), command));
        assert_eq!(height("a"), LINE + 2.0 * PAD);
        assert_eq!(height("a\nb\nc"), 3.0 * LINE + 2.0 * PAD);
        assert_eq!(height("a\nb\nc\nd\ne"), 4.0 * LINE + 2.0 * PAD, "three, and \"+2 lines\"");
    }
}
