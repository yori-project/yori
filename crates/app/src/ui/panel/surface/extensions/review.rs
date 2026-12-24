//! An extension's page while its release is reviewed, installed, opened or
//! removed: its name, what there is to decide, then what identifies it.
use super::{
    details::masthead,
    permissions::{
        Line::{self, Control, Text},
        evidence, text,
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
            title(c, heading, says::install_from_github());
            below(row, 46.)
        }
    };
    let mut reader = Reader::new(top, view);
    if let Stage::Install(url) = &p.stage {
        reader.text(c, says::paste_url());
        editor(c, p, reader.row(36.), Field::Repository, (says::repository().into(), url, false));
    }
    for line in lines(p) {
        match line {
            Text(words) => said(c, &mut reader, words),
            Control(hit, label) => {
                let at = reader.row(34.);
                control(c, p, Rect { w: at.w.min(BUTTON), ..at }, hit, label);
            }
        }
    }
    if let Some(package) = p.package().filter(|_| matches!(p.stage, Stage::Review) && !p.removing) {
        reader.section(c, says::details());
        for line in evidence(package, true) {
            if let Text(words) = line {
                said(c, &mut reader, words);
            }
        }
    }
    reader.bottom() + 24.
}

fn said(c: &mut Canvas, reader: &mut Reader, words: Vec<Said>) {
    let mut words = words.into_iter();
    if let Some(first) = words.next() {
        reader.text(c, first);
    }
    for more in words {
        reader.next_line(c, more);
    }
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
    let mut lines: Vec<Line> = p.warning().map(|why| text(why.clone())).into_iter().collect();
    match (&p.stage, p.package()) {
        (Stage::Install(_), _) => lines.push(Control(Hit::Inspect, says::review_release().into())),
        (Stage::Checking(_), _) => lines.push(text(says::checking())),
        (Stage::Review, Some(package)) => lines.extend(decisions(p, package)),
        (Stage::Stopped(why), _) => lines.extend(stopped(p, why)),
        _ => lines.push(text(words::working())),
    }
    lines
}

fn removal(p: &Panel) -> Vec<Line> {
    let question = if p.bad_index() { says::forget_question() } else { says::remove_question() };
    vec![
        text(question),
        Control(Hit::ConfirmRemoval, says::confirm_removal().into()),
        Control(Hit::Cancel, words::cancel().into()),
    ]
}

fn stopped(p: &Panel, why: &Message) -> Vec<Line> {
    let mut lines = vec![text(why.clone())];
    if let Some(kept) = p.kept_release() {
        lines.push(Control(Hit::Reopen, says::reopen_kept(Theirs::release(&kept.version)).into()));
    } else if p.bad_index() {
        lines.push(Control(Hit::Remove, says::forget().into()));
    } else if p.package().is_some() {
        lines.push(Control(Hit::Remove, words::remove().into()));
    }
    lines
}

fn decisions(panel: &Panel, p: &Package) -> Vec<Line> {
    let mut lines = vec![];
    if !p.approval.permitted() {
        if p.installed() {
            lines.push(Control(Hit::Remove, words::remove().into()));
        }
        return lines;
    }
    if p.approval != Approval::Approved {
        lines.push(text(review_label(panel, p)));
    }
    update(p, &mut lines);
    lines.push(text(says::access_starts_off()));
    lines.extend(p.scopes.iter().map(|&scope| permission(panel, p, scope)));
    opening(panel, p, &mut lines);
    lines
}

fn permission(panel: &Panel, p: &Package, scope: Scope) -> Line {
    let change = if panel.allowed(scope) { says::revoke(scope.label()) } else { says::allow(scope.label()) };
    let new = p.previous.as_ref().is_some_and(|old| !old.scopes.contains(&scope));
    let label = if new { joined(change, says::new_request()) } else { change };
    Control(Hit::Scope(scope), label.into())
}

/// How to open the reviewed release, once nothing is left to decide.
fn opening(panel: &Panel, p: &Package, lines: &mut Vec<Line>) {
    let label = match (p.installed(), p.approval.approved()) {
        (true, true) => says::open_approved(),
        (true, false) => says::open_anyway(),
        (false, true) => says::install_approved(),
        (false, false) => says::install_anyway(),
    };
    lines.push(text(kept_where(panel, p)));
    if p.decided() {
        lines.push(Control(Hit::Install, label.into()));
    } else {
        lines.push(text(says::choose_above()));
    }
}

/// What this release would replace, and the notes that go with it.
fn update(p: &Package, lines: &mut Vec<Line>) {
    if let Some(old) = p.previous.as_ref().filter(|_| !p.installed()) {
        lines.push(text(says::replaces(Theirs::release(&old.version))));
    }
    let Some(handover) = &p.handover else { return };
    if handover.moving {
        lines.push(text(says::moving()));
    }
    if handover.native_notes {
        lines.push(text(if handover.decrypts { says::notes_decrypted() } else { says::notes_copied() }));
        let brought = handover.choice == Some(Notes::Bring);
        lines.push(text(if brought { says::notes_brought() } else { says::notes_left() }));
    }
    for (choice, label) in notes_choices(handover) {
        let label = if handover.choice == Some(choice) { joined(says::chosen(), label) } else { label };
        lines.push(Control(Hit::Notes(choice), label.into()));
    }
}

/// The line above **Install**, so that it is read before anything is saved.
fn kept_where(panel: &Panel, p: &Package) -> Message {
    match (panel.allowed(Scope::Storage), p.encrypted) {
        (false, _) => storage_hint(panel),
        (true, false) => says::saves_plain(),
        (true, true) => says::saves_encrypted(),
    }
}

fn notes_choices(handover: &Handover) -> Vec<(Notes, Message)> {
    let leave = match (handover.native_notes, handover.own_notes) {
        (false, _) => return vec![(Notes::Leave, says::move_only())],
        (true, true) => says::move_keep(),
        (true, false) if handover.moving => says::move_empty(),
        (true, false) => says::start_empty(),
    };
    let bring = match (handover.moving, handover.decrypts) {
        (true, false) => says::move_bring(),
        (true, true) => says::move_copy(),
        (false, false) => says::bring(),
        (false, true) => says::copy(),
    };
    vec![(Notes::Bring, bring), (Notes::Leave, leave)]
}

fn review_label(panel: &Panel, p: &Package) -> Message {
    let listed = panel
        .browser
        .catalog
        .listed
        .iter()
        .any(|e| e.package.fingerprint == p.fingerprint && e.package.generation == p.generation);
    match p.approval {
        Approval::Unlisted if listed => says::listed_unapproved(),
        Approval::Offline(false) if listed => joined(says::listed_unapproved(), says::saved_copy()),
        other => other.label(),
    }
}

#[cfg(test)]
mod tests;
