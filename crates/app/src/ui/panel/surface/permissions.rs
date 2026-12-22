//! Host-owned review and one-shot transfer confirmations.
use super::*;
use crate::panel::package::{Handover, Notes, Package};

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

fn provenance(p: &Package, reviewing: bool) -> String {
    if p.portable() {
        return format!("Portable panel · Source {}", &p.revision[..12]);
    }
    let claim = if reviewing { "Claimed Apple team" } else { "Apple team" };
    format!("{claim}   {}", p.team)
}

fn details(panel: &Panel, p: &Package) -> Vec<Line> {
    let reviewing = matches!(panel.stage, Stage::Review);
    let mut lines = vec![
        Text(format!("{}   ·   {}", p.name, p.version)),
        Text(p.repository.clone()),
        Text(provenance(p, reviewing)),
        Text(format!("Signed release\n{}\n{}", &p.fingerprint[..32], &p.fingerprint[32..])),
        Text(format!("Asset SHA-256\n{}\n{}", &p.digest[..32], &p.digest[32..])),
    ];
    if reviewing && !p.approval.permitted() {
        if p.installed() {
            lines.insert(1, Control(Hit::Remove, "Remove".into()));
        }

        lines.insert(2, Control(Hit::Retry, "Back to installation".into()));
        return lines;
    }
    if reviewing {
        update(p, &mut lines);
        lines.push(Text("Optional access · starts off each time".into()));
    }
    if !reviewing && panel.allowed(Scope::Storage) && panel.transfer.is_none() {
        lines.push(Text("Revoking storage stops future saves.".into()));
    }
    lines.extend(access(panel, p, reviewing));
    if reviewing {
        opening(panel, p, &mut lines);
    } else {
        transfers(panel, &mut lines);
    }
    lines
}

/// A review offers every permission, an open panel only what was allowed.
fn access(panel: &Panel, p: &Package, reviewing: bool) -> impl Iterator<Item = Line> {
    p.scopes.iter().map(|&scope| (scope, panel.allowed(scope))).filter(move |(_, on)| reviewing || *on).map(
        move |(scope, on)| {
            let verb = if on { "Revoke" } else { "Allow" };
            let new = p.previous.as_ref().is_some_and(|old| !old.scopes.contains(&scope));
            let note = if reviewing && new { " · new request" } else { "" };
            Control(Hit::Scope(scope), format!("{verb} {}{note}", scope.label()))
        },
    )
}

/// How to open the reviewed release, once nothing is left to decide.
fn opening(panel: &Panel, p: &Package, lines: &mut Vec<Line>) {
    let label = match (p.installed(), p.approval.approved()) {
        (true, true) => "Open approved release",
        (true, false) => "Open anyway",
        (false, true) => "Install approved release",
        (false, false) => "Install anyway",
    };
    lines.push(Text(kept_where(panel, p).into()));
    if p.decided() {
        lines.push(Control(Hit::Install, label.into()));
    } else {
        lines.push(Text("Choose above to continue.".into()));
    }
    lines.push(Control(Hit::Retry, "Back to installation".into()));
}

/// What this release would replace, and the notes that go with it.
fn update(p: &Package, lines: &mut Vec<Line>) {
    if let Some(old) = p.previous.as_ref().filter(|_| !p.installed()) {
        lines.push(Text(format!("Replaces installed {}", old.version)));
    }
    let Some(handover) = &p.handover else { return };
    if handover.moving {
        lines.push(Text("This moves you from the native panel to a portable one by the same publisher.".into()));
    }
    if handover.native_notes {
        lines.push(Text(if handover.decrypts { DECRYPTS } else { COPIES }.into()));
        lines.push(Text(if handover.choice == Some(Notes::Bring) { BRINGING } else { NOT_BRINGING }.into()));
    }
    for (choice, label) in notes_choices(handover) {
        let label = if handover.choice == Some(choice) { format!("Chosen · {label}") } else { label.into() };
        lines.push(Control(Hit::Notes(choice), label));
    }
}

const COPIES: &str = "Your native notes are only copied. The originals stay.";
const DECRYPTS: &str = "Your native notes are encrypted and stay so. Bringing them makes a second copy in an ordinary file, which programs you run can read.";
const BRINGING: &str = "They are copied once you allow saving on this device.";
const NOT_BRINGING: &str = "They stay in the native panel's storage.";

/// The line above **Install**, so that it is read before anything is saved.
fn kept_where(panel: &Panel, p: &Package) -> &'static str {
    match (panel.allowed(Scope::Storage), p.encrypted) {
        (false, _) => storage_hint(panel),
        (true, false) => ORDINARY_FILE,
        (true, true) => STAYS_ENCRYPTED,
    }
}
const ORDINARY_FILE: &str = "Saves to a file that programs you run can read";
const STAYS_ENCRYPTED: &str = "Saves encrypted, like your earlier data here";

fn notes_choices(handover: &Handover) -> Vec<(Notes, &'static str)> {
    let leave = match (handover.native_notes, handover.own_notes) {
        (false, _) => return vec![(Notes::Leave, "Confirm the move")],
        (true, true) => "Move and keep earlier portable notes",
        (true, false) if handover.moving => "Move and start without notes",
        (true, false) => "Start without earlier notes",
    };
    let bring = match (handover.moving, handover.decrypts) {
        (true, false) => "Move and bring my notes",
        (true, true) => "Move and copy my notes unencrypted",
        (false, false) => "Bring earlier notes",
        (false, true) => "Copy earlier notes unencrypted",
    };
    vec![(Notes::Bring, bring), (Notes::Leave, leave)]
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

fn review_label(panel: &Panel, p: &Package) -> &'static str {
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

#[cfg(test)]
mod tests;
