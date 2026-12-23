//! What a running extension may do, and one-shot transfer confirmations.
use super::*;
use crate::panel::package::Package;

pub(super) enum Line {
    Text(String),
    Control(Hit, String),
}
use Line::{Control, Text};

pub(super) fn draw(c: &mut Canvas, panel: &Panel, row: Rect, set: Type) {
    let Some(p) = panel.package() else { return };
    render(c, panel, row, set, details(panel, p))
}
pub(super) fn recover(c: &mut Canvas, panel: &Panel, mut row: Rect, set: Type, why: &str) {
    c.fitted(row, Type { colour: c.ui().needs_you_text, ..set }, why);
    row.y += STEP;
    let Some(view) = &panel.recovery else { return };
    let mut lines =
        vec![Text("Retained draft · may be unsaved".into()), Control(Hit::Discard, "Discard draft…".into())];
    for item in &view.components {
        if let Component::Input { label, value, .. } = item {
            lines.push(Text(label.clone()));
            lines.push(Text(value.clone()));
        }
    }
    render(c, panel, row, set, lines)
}
fn render(c: &mut Canvas, panel: &Panel, mut row: Rect, set: Type, content: Vec<Line>) {
    let mut lines = Vec::new();
    for line in content {
        if let Text(value) = line {
            for r in visual_rows(&value, |s| c.measure(set, s) <= row.w - 4.) {
                lines.push(Text(value[r].into()));
            }
        } else {
            lines.push(line)
        }
    }
    let available = c.s.size.1 - row.y - 50.;
    let (start, count) = page(&lines, panel.details, available);
    row.h = 24.;
    for line in lines.iter().skip(start).take(count) {
        match line {
            Text(value) => {
                c.fitted(row, set, value);
            }
            Control(hit, label) => button(c, row, *hit, label, panel),
        }
        row.y += SPACING;
    }
    let nav = Rect { w: (row.w - 6.) / 2., ..row };
    if start > 0 {
        button(c, nav, Hit::Details(start / count - 1), "Previous", panel)
    }
    if start + count < lines.len() {
        button(c, Rect { x: nav.right() + 6., ..nav }, Hit::Details(start / count + 1), "Next", panel)
    }
}

const SPACING: f32 = 28.;
fn page(lines: &[Line], index: usize, available: f32) -> (usize, usize) {
    let rows = (available / SPACING).floor() as usize;
    if lines.len() <= rows {
        return (0, rows);
    }
    let count = rows.saturating_sub(1).max(1);
    let index = index.min((lines.len() - 1) / count);
    (index * count, count)
}

/// What identifies a release beyond its name and version.
pub(super) fn evidence(p: &Package, reviewing: bool) -> [String; 3] {
    let source = match (p.portable(), reviewing) {
        (true, _) => format!("Portable panel · Source {}", &p.revision[..12]),
        (false, true) => format!("Claimed Apple team   {}", p.team),
        (false, false) => format!("Apple team   {}", p.team),
    };
    let pin = |name, hash: &str| format!("{name}\n{}\n{}", &hash[..32], &hash[32..]);
    [source, pin("Signed release", &p.fingerprint), pin("Asset SHA-256", &p.digest)]
}

fn details(panel: &Panel, p: &Package) -> Vec<Line> {
    let mut lines = vec![Text(format!("{}   ·   {}", p.name, p.version)), Text(p.repository.clone())];
    lines.extend(evidence(p, false).map(Text));
    if panel.allowed(Scope::Storage) && panel.transfer.is_none() {
        lines.push(Text("Revoking storage stops future saves.".into()));
    }
    for &scope in p.scopes.iter().filter(|scope| panel.allowed(**scope)) {
        lines.push(Control(Hit::Scope(scope), format!("Revoke {}", scope.label())));
    }
    transfers(panel, &mut lines);
    lines
}

fn transfers(panel: &Panel, lines: &mut Vec<Line>) {
    if let Some(t) = &panel.transfer {
        lines.push(Text(t.source.clone()));
        let what = match &t.action {
            Action::Selection { text } => format!("Send {} selected bytes?", text.len()),
            Action::Project { name } => format!("Send project {name}?"),
            _ => return,
        };
        lines.push(Text(what));
        lines.push(Control(Hit::Send, "Confirm send".into()));
        return;
    }
    for scope in [Scope::Project, Scope::Selection] {
        if panel.allowed(scope) {
            lines.push(Control(Hit::Offer(scope), format!("Share {}", scope.label())));
        }
    }
    let hint = if panel.source_missing {
        "Choose a live terminal and visible source"
    } else {
        "Reopening asks again. Past shares cannot be recalled."
    };
    lines.push(Text(hint.into()));
}

#[cfg(test)]
mod tests;
