//! A snippet in Jump anywhere: beside its name the start of its command,
//! under the results more of the selected one's, since Enter runs it, and
//! what Enter does in the footer.

use crate::language::messages::{jump as opens, layouts, snippets as says};
use crate::language::{Message, Shown, Theirs};
use crate::model::jump::{Jump, Mode};
use crate::model::layout::Rect;
use crate::model::snippets::shown_command;
use crate::model::workspace::{Plan, Workspace};
use crate::ui::canvas::{Canvas, Type};
use crate::ui::snippets::OneLine;
use crate::ui::text::Face;

/// The lines of the selected one's command shown, at most.
const MOST: usize = 3;
/// A line's height, and the room around them.
const LINE: f32 = 18.0;
const PAD: f32 = 8.0;
/// How much of a row the start of its command may take.
const SHARE: f32 = 0.5;

/// How much of one its tag may take, and what is between the two.
const TAG_SHARE: f32 = 0.25;
const TAG_GAP: f32 = 12.0;

/// The start of `command` at the right end of a result's `row`, in `colour`,
/// and before it `tag`, where the snippet runs, if it says: where they start.
pub(super) fn detail(
    c: &mut Canvas,
    command: &str,
    tag: Option<&Shown>,
    row: Rect,
    colour: crate::model::theme::Rgba,
) -> f32 {
    let set = Type { face: Face::Mono, size: c.look.ui_size * 11.5 / 13.0, colour };
    let line = OneLine::fitted(c, set, command, row.w * SHARE);
    let x = row.right() - 12.0 - line.width();
    line.draw(c, set, Rect { x, ..row });
    let Some(tag) = tag else { return x };
    let set = Type { face: Face::Ui, size: c.look.ui_size * 12.0 / 13.0, colour };
    let tag = c.fonts.fit_shown(set.face, set.size, tag.clone(), row.w * TAG_SHARE);
    let x = x - TAG_GAP - c.measure(set, tag.text());
    c.text(Rect { x, ..row }, set, tag);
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
        let text = c.look.show(Theirs::typed(text));
        c.fitted_shown(line, set, text);
        line.y += LINE;
    }
    if more > 0 {
        let more = c.look.show(says::more_lines(more as u64));
        c.text(line, Type { face: Face::Ui, colour: ui.label, ..set }, more);
    }
}

/// What Enter does with what is selected: a snippet runs where `w` says it
/// would now; the rest opens.
pub(in crate::ui) fn enter_does(jump: &Jump, w: &Workspace) -> Message {
    if let Mode::Naming(copying) = jump.mode {
        use crate::model::layouts::Copying;
        return match copying {
            Copying::AsShown => layouts::copy_key(),
            Copying::AsWritten | Copying::ToEdit => layouts::duplicate_key(),
        };
    }
    let Some(handle) = jump.selected_handle() else { return opens::open_key() };
    let plan = w.snippets.find(handle).and_then(|snippet| w.snippet_plan(snippet).ok());
    let on = |machine| Theirs::name(w.machines.get(machine).map(|m| m.name.clone()).unwrap_or_default());
    match plan {
        // Refused, it says why once it is run.
        None | Some(Plan::Here { program: None, .. }) => says::run_key(),
        Some(Plan::Here { program: Some(program), .. }) => says::run_in(Theirs::name(program)),
        Some(Plan::NewShell { machine, .. }) => says::run_in_shell(on(&machine)),
        Some(Plan::NewAgent { machine, agent_name, .. }) => {
            says::start_agent_on(Theirs::name(agent_name), on(&machine))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Languages;
    use crate::model::jump::{Item, Target};
    use crate::model::snippets::{Snippet, SnippetTarget, Targeting};
    use crate::model::workspace::tests::connected_one;
    use yori_client::Program;

    #[test]
    fn naming_hints_match_the_operation() {
        use crate::model::layouts::Copying;
        let (w, _) = connected_one();
        for (mode, hint) in [(Copying::AsShown, "save"), (Copying::AsWritten, "duplicate")] {
            assert_eq!(enter_does(&Jump::naming(mode, &w.languages), &w).in_english(), hint);
        }
    }

    fn picking(target: Target, detail: &str) -> Jump {
        let detail = Some(Theirs::typed(detail).into());
        Jump::new(
            vec![Item { target, title: Theirs::name("Test").into(), detail, key: None, runs: None }],
            &[],
            &Languages::default(),
        )
    }

    #[test]
    fn the_footer_names_the_program_a_snippet_would_run_in_unless_it_is_a_shell() {
        let (mut w, pane) = connected_one();
        let kept = |targeting| Snippet { handle: "t".into(), name: "T".into(), command: "ls".into(), targeting };
        w.snippets.list = vec![kept(Targeting::default())];
        let snippet = picking(Target::Snippet { id: "t".into(), target_key: String::new() }, "ls");
        let mut in_program = |name: &str| {
            w.panes.get_mut(&pane).unwrap().program = Some(Program { name: name.into(), script: None });
            enter_does(&snippet, &w).in_english()
        };
        assert_eq!(in_program("sh"), "run");
        assert_eq!(in_program("vim"), "run in Vim", "by its name in the catalog");
        assert_eq!(enter_does(&picking(Target::Theme("dark".into()), ""), &w).in_english(), "open");
        // Refused, for a machine there is none of: it says why once it is run.
        w.snippets.list = vec![kept(Targeting::new(Some("attic".into()), SnippetTarget::Shell, false))];
        assert_eq!(enter_does(&snippet, &w).in_english(), "run");
    }

    #[test]
    fn the_preview_is_as_tall_as_what_it_shows_and_none_without_a_snippet() {
        assert_eq!(preview_height(&picking(Target::Theme("dark".into()), "")), 0.0);
        let height = |command: &str| {
            preview_height(&picking(Target::Snippet { id: "t".into(), target_key: String::new() }, command))
        };
        assert_eq!(height("a"), LINE + 2.0 * PAD);
        assert_eq!(height("a\nb\nc"), 3.0 * LINE + 2.0 * PAD);
        assert_eq!(height("a\nb\nc\nd\ne"), 4.0 * LINE + 2.0 * PAD, "three, and \"+2 lines\"");
    }
}
