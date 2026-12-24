//! The diff card's header, left of its buttons: the file shown, its
//! counts, and why it isn't highlighted when a side of it isn't ("not
//! highlighted: over 1 MiB").

use super::sizes::Sizes;
use super::text;
use crate::language::{Said, Theirs};
use crate::model::changes::View;
use crate::model::layout::Rect;
use crate::ui::scene::{Look, Scene};
use crate::ui::text::{Face, Fonts};
use yori_client::git::diff::Change;

/// Draw the title of the file `view` shows in `area`: its path, cut to
/// leave room for its counts, then its highlighting's note in what is left.
pub(super) fn draw(s: &mut Scene, look: &Look, fonts: &mut Fonts, view: &View, area: Rect) {
    let Some((_, f)) = view.file() else { return };
    let (ui, z) = (&look.theme.ui, Sizes::of(look));
    let (added, removed) = f.counts();
    let counts = format!("+{added} −{removed}");
    let cw = fonts.measure(Face::Mono, z.mono_small, &counts);
    let path = fonts.fit(Face::Mono, z.small, &f.path, (area.w - 20.0 - cw - 10.0).max(0.0));
    let pw = fonts.measure(Face::Mono, z.small, &path);
    text(s, fonts, Face::Mono, z.small, area.x + 10.0, area.y, area.h, ui.text, look.show(Theirs::path(path)));
    // A binary file has no lines to count.
    if !f.binary {
        let plus = format!("+{added}");
        let px = area.x + 10.0 + pw + 10.0;
        text(
            s,
            fonts,
            Face::Mono,
            z.mono_small,
            px,
            area.y,
            area.h,
            ui.diff_count_added,
            look.show(Theirs::code(&plus)),
        );
        if f.change != Change::New {
            let ppw = fonts.measure(Face::Mono, z.mono_small, &format!("{plus} "));
            let minus = format!("−{removed}");
            text(
                s,
                fonts,
                Face::Mono,
                z.mono_small,
                px + ppw,
                area.y,
                area.h,
                ui.diff_count_removed,
                look.show(Theirs::code(minus)),
            );
        }
    }
    let Some(note) = view.file_syntax().and_then(|syntax| Said::line(syntax.notes())) else { return };
    let nx = area.x + 20.0 + pw + cw + 10.0;
    let note = fonts.fit_shown(Face::Ui, z.small, look.show(note), (area.right() - 10.0 - nx).max(0.0));
    text(s, fonts, Face::Ui, z.small, nx, area.y, area.h, ui.label, note);
}
