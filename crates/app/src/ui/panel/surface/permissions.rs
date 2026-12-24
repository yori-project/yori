//! What a running extension may do, and one-shot transfer confirmations.
use super::*;
use crate::panel::package::Package;

pub(super) enum Line {
    /// Words, each on lines of its own, one right under the other.
    Text(Vec<Said>),
    Control(Hit, Said),
}
use Line::{Control, Text};

pub(super) fn text(words: impl Into<Said>) -> Line {
    Text(vec![words.into()])
}

/// A line as it is drawn, no wider than the panel.
enum Row {
    Words(Shown),
    Button(Hit, Said),
}

pub(super) fn draw(c: &mut Canvas, panel: &Panel, row: Rect, set: Type) {
    let Some(p) = panel.package() else { return };
    render(c, panel, row, set, details(panel, p))
}
pub(super) fn recover(c: &mut Canvas, panel: &Panel, mut row: Rect, set: Type, why: &Message) {
    let colour = c.ui().needs_you_text;
    row.y = paragraph(c, row, Type { colour, ..set }, why.clone()) - row.h + STEP;
    let Some(view) = &panel.recovery else { return };
    let mut lines = vec![text(says::kept_draft()), Control(Hit::Discard, says::discard_draft().into())];
    for item in &view.components {
        if let Component::Input { label, value, .. } = item {
            lines.push(text(Theirs::name(label)));
            lines.push(text(Theirs::typed(value)));
        }
    }
    render(c, panel, row, set, lines)
}
fn render(c: &mut Canvas, panel: &Panel, mut row: Rect, set: Type, content: Vec<Line>) {
    let mut lines = Vec::new();
    for line in content {
        match line {
            Control(hit, label) => lines.push(Row::Button(hit, label)),
            Text(words) => {
                for words in words {
                    let words = c.look.show(words);
                    lines.extend(rows_shown(c, set, &words, row.w - 4.).into_iter().map(Row::Words));
                }
            }
        }
    }
    let available = c.s.size.1 - row.y - 50.;
    let (start, count) = page(lines.len(), panel.details, available);
    row.h = 24.;
    let all = lines.len();
    for line in lines.into_iter().skip(start).take(count) {
        match line {
            Row::Words(words) => {
                c.fitted_shown(row, set, words);
            }
            Row::Button(hit, label) => button(c, row, hit, label, panel),
        }
        row.y += SPACING;
    }
    let nav = Rect { w: (row.w - 6.) / 2., ..row };
    if start > 0 {
        button(c, nav, Hit::Details(start / count - 1), words::previous(), panel)
    }
    if start + count < all {
        button(c, Rect { x: nav.right() + 6., ..nav }, Hit::Details(start / count + 1), words::next(), panel)
    }
}

const SPACING: f32 = 28.;
fn page(lines: usize, index: usize, available: f32) -> (usize, usize) {
    let rows = (available / SPACING).floor() as usize;
    if lines <= rows {
        return (0, rows);
    }
    let count = rows.saturating_sub(1).max(1);
    let index = index.min((lines - 1) / count);
    (index * count, count)
}

/// What identifies a release beyond its name and version.
pub(super) fn evidence(p: &Package, reviewing: bool) -> [Line; 3] {
    let source = match (p.portable(), reviewing) {
        (true, _) => says::source(Theirs::code(&p.revision[..12])),
        (false, true) => says::claimed_team(Theirs::name(&p.team)),
        (false, false) => says::team(Theirs::name(&p.team)),
    };
    let pin = |name: Message, hash: &str| {
        Text(vec![name.into(), Theirs::code(&hash[..32]).into(), Theirs::code(&hash[32..]).into()])
    };
    [text(source), pin(says::signed_release(), &p.fingerprint), pin(says::asset_hash(), &p.digest)]
}

fn details(panel: &Panel, p: &Package) -> Vec<Line> {
    let mut lines =
        vec![text(joined(Theirs::name(&p.name), Theirs::release(&p.version))), text(Theirs::address(&p.repository))];
    lines.extend(evidence(p, false));
    if panel.allowed(Scope::Storage) && panel.transfer.is_none() {
        lines.push(text(says::revoking_stops()));
    }
    for &scope in p.scopes.iter().filter(|scope| panel.allowed(**scope)) {
        lines.push(Control(Hit::Scope(scope), says::revoke(scope.label()).into()));
    }
    transfers(panel, &mut lines);
    lines
}

fn transfers(panel: &Panel, lines: &mut Vec<Line>) {
    if let Some(t) = &panel.transfer {
        lines.push(text(Theirs::id(&t.source)));
        let what = match &t.action {
            Action::Selection { text } => says::send_text(text.len() as u64),
            Action::Project { name } => says::send_project(Theirs::name(name)),
            _ => return,
        };
        lines.push(text(what));
        lines.push(Control(Hit::Send, says::confirm_send().into()));
        return;
    }
    for scope in [Scope::Project, Scope::Selection] {
        if panel.allowed(scope) {
            lines.push(Control(Hit::Offer(scope), says::share(scope.label()).into()));
        }
    }
    let hint = if panel.source_missing { says::no_source() } else { says::reopening_asks() };
    lines.push(text(hint));
}

#[cfg(test)]
mod tests;
