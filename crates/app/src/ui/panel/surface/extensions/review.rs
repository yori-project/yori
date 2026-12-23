//! An extension's page while its release is reviewed, installed, opened or
//! removed: its name, what there is to decide, then what identifies it.
use super::{
    details::masthead,
    permissions::{
        Line::{self, Control, Text},
        evidence,
    },
    reader::Reader,
    *,
};
use crate::panel::package::{Approval, Handover, Notes, Package};

/// The page from `area`'s top; where it ends.
pub(super) fn draw(c: &mut Canvas, p: &Panel, area: Rect, view: Rect) -> f32 {
    let row = Rect { h: 34., ..area };
    let top = match entry(p) {
        Some(e) => masthead(c, p, row, &e, &[]),
        None => {
            let heading = back(c, p, row);
            title(c, heading, "Install from GitHub");
            below(row, 46.)
        }
    };
    let mut reader = Reader::new(top, view);
    if let Stage::Install(url) = &p.stage {
        reader.text(c, "Paste a public GitHub repository URL");
        editor(c, p, reader.row(36.), Field::Repository, ("Repository", url, false));
    }
    for line in lines(p) {
        match line {
            Text(text) => reader.text(c, &text),
            Control(hit, label) => {
                let at = reader.row(34.);
                control(c, p, Rect { w: at.w.min(BUTTON), ..at }, hit, &label);
            }
        }
    }
    if let Some(package) = p.package().filter(|_| matches!(p.stage, Stage::Review) && !p.removing) {
        reader.section(c, "Details");
        for text in evidence(package, true) {
            reader.text(c, &text);
        }
    }
    reader.bottom() + 24.
}

/// The widest a decision's button is.
const BUTTON: f32 = 340.;

/// The reviewed release, else the one whose page this was opened from.
fn entry(p: &Panel) -> Option<Entry> {
    let b = &p.browser;
    let Some(package) = p.package() else {
        let e = b.selected().filter(|_| !matches!(p.stage, Stage::Install(_)))?;
        return Some(Entry { package: e.package.clone(), listing: e.listing.clone() });
    };
    let listed = b.catalog.listed.iter().find(|e| e.package.fingerprint == package.fingerprint);
    Some(Entry { package: package.clone(), listing: listed.and_then(|e| e.listing.clone()) })
}

/// What the page says and asks under the name.
fn lines(p: &Panel) -> Vec<Line> {
    if p.removing {
        return removal(p);
    }
    let mut lines: Vec<Line> = p.warning().map(|why| Text(why.into())).into_iter().collect();
    match (&p.stage, p.package()) {
        (Stage::Install(_), _) => lines.push(Control(Hit::Inspect, "Review release".into())),
        (Stage::Checking(_), _) => lines.push(Text("Checking publisher and approval…".into())),
        (Stage::Review, Some(package)) => lines.extend(decisions(p, package)),
        (Stage::Stopped(why), _) => lines.extend(stopped(p, why)),
        _ => lines.push(Text("Working…".into())),
    }
    lines
}

fn removal(p: &Panel) -> Vec<Line> {
    let question = if p.bad_index() {
        "Forget cached metadata and keep private data?"
    } else {
        "Remove this extension and keep its saved data?"
    };
    vec![
        Text(question.into()),
        Control(Hit::ConfirmRemoval, "Confirm removal".into()),
        Control(Hit::Cancel, "Cancel".into()),
    ]
}

fn stopped(p: &Panel, why: &str) -> Vec<Line> {
    let mut lines = vec![Text(why.into())];
    if let Some(kept) = p.kept_release() {
        lines.push(Control(Hit::Reopen, format!("Installed {} was kept · reopen it", kept.version)));
    } else if p.bad_index() {
        lines.push(Control(Hit::Remove, "Forget cached manifest".into()));
    } else if p.package().is_some() {
        lines.push(Control(Hit::Remove, "Remove cached plugin".into()));
    }
    lines
}

fn decisions(panel: &Panel, p: &Package) -> Vec<Line> {
    let mut lines = vec![];
    if !p.approval.permitted() {
        if p.installed() {
            lines.push(Control(Hit::Remove, "Remove".into()));
        }
        return lines;
    }
    if p.approval != Approval::Approved {
        lines.push(Text(review_label(panel, p).into()));
    }
    update(p, &mut lines);
    lines.push(Text("Optional access · starts off each time".into()));
    lines.extend(p.scopes.iter().map(|&scope| permission(panel, p, scope)));
    opening(panel, p, &mut lines);
    lines
}

fn permission(panel: &Panel, p: &Package, scope: Scope) -> Line {
    let verb = if panel.allowed(scope) { "Revoke" } else { "Allow" };
    let new = p.previous.as_ref().is_some_and(|old| !old.scopes.contains(&scope));
    let note = if new { " · new request" } else { "" };
    Control(Hit::Scope(scope), format!("{verb} {}{note}", scope.label()))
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

fn review_label(panel: &Panel, p: &Package) -> &'static str {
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
