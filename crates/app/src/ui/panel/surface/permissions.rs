//! Host-owned review and one-shot transfer confirmations.
use super::*;

enum Line {
    Text(String),
    Control(Hit, String),
}
use Line::{Control, Text};

pub(super) fn draw(c: &mut Canvas, panel: &Panel, mut row: Rect, set: Type) {
    let Some(p) = panel.package() else { return };
    let colour = if p.approval.approved() { c.ui().accent } else { c.ui().needs_you_text };
    let label = review_label(panel, p);
    c.fitted(row, Type { colour, ..set }, label);
    if fixture() && !p.approval.permitted() {
        c.s.hit_area(row, Target::Panel(panel.generation, Hit::Background), p.approval.label());
    }
    row.y += STEP;
    render(c, panel, row, set, details(panel, p))
}
pub(super) fn recover(c: &mut Canvas, panel: &Panel, mut row: Rect, set: Type, why: &str) {
    c.fitted(row, Type { colour: c.ui().needs_you_text, ..set }, why);
    row.y += STEP;
    let Some(view) = &panel.recovery else { return };
    let mut lines = vec![Text("Retained draft · may be unsaved".into()), Control(Hit::Retry, "Discard draft…".into())];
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

fn provenance(p: &crate::panel::package::Package, reviewing: bool) -> String {
    #[cfg(feature = "harness")]
    if p.portable() {
        return format!("Portable panel · Source {}", &p.revision[..12]);
    }
    let claim = if reviewing { "Claimed Apple team" } else { "Apple team" };
    format!("{claim}   {}", p.team)
}

fn details(panel: &Panel, p: &crate::panel::package::Package) -> Vec<Line> {
    let reviewing = matches!(panel.stage, Stage::Review);
    let mut lines = vec![
        Text(format!("{}   ·   {}", p.name, p.version)),
        Text(p.repository.clone()),
        Text(provenance(p, reviewing)),
        Text(format!("Signed release\n{}\n{}", &p.fingerprint[..32], &p.fingerprint[32..])),
        Text(format!("Asset SHA-256\n{}\n{}", &p.digest[..32], &p.digest[32..])),
    ];
    if reviewing && !p.approval.permitted() {
        if p.previous.as_ref() == Some(&p.fingerprint) {
            lines.insert(1, Control(Hit::Remove, "Remove".into()));
        }

        lines.insert(2, Control(Hit::Retry, "Back to installation".into()));
        return lines;
    }
    if reviewing {
        lines.push(Text("Optional access · starts off each time".into()));
    }
    if !reviewing && panel.allowed(Scope::Storage) && panel.transfer.is_none() {
        lines.push(Text("Revoking storage stops future saves.".into()));
    }
    for &scope in &p.scopes {
        let on = panel.allowed(scope);
        if reviewing || on {
            let verb = if on { "Revoke" } else { "Allow" };
            lines.push(Control(Hit::Scope(scope), format!("{verb} {}", scope.label())));
        }
    }
    if reviewing {
        let label = if p.approval.approved() { "Install approved release" } else { "Install anyway" };
        lines.push(Text(storage_hint(panel).into()));
        lines.push(Control(Hit::Install, label.into()));
        lines.push(Control(Hit::Retry, "Back to installation".into()));
    } else {
        transfers(panel, &mut lines);
    }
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

#[test]
fn short_window_keeps_every_decision_reachable() {
    let lines: Vec<_> = (0..25).map(|_| Text("Text".into())).collect();
    let room = 400. - 136. - 50.;
    let mut seen = 0;
    for n in 0..25 {
        let (first, count) = page(&lines, n, room);
        assert!(((count + 1) as f32) * SPACING <= room);
        assert_eq!(first, seen);
        seen += count;
        if seen >= lines.len() {
            break;
        }
    }
    assert!(seen >= lines.len());
}

fn review_label(panel: &Panel, p: &crate::panel::package::Package) -> &'static str {
    use crate::panel::package::Approval;
    let listed = panel
        .browser
        .catalog
        .listed
        .iter()
        .any(|e| e.package.fingerprint == p.fingerprint && e.package.generation == p.generation);
    match p.approval {
        Approval::Unlisted if listed => "Listed · unapproved release",
        Approval::Offline(false) if listed => "Listed · unapproved · offline cache",
        other => other.label(),
    }
}
