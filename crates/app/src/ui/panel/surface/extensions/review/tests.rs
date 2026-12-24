use super::*;
use crate::language::InEnglish as _;
use crate::panel::package::{self, Approval, Installed};
use std::sync::Arc;

/// The review page of a listed update, as a person would read it.
fn page_of(change: impl FnOnce(&mut Package)) -> Vec<String> {
    let mut package = (*package::fixtures().remove(0)).clone();
    package.approval = Approval::Approved;
    change(&mut package);
    let panel = Panel::reviewing(Arc::new(package));
    let lines = lines(&panel);
    lines
        .into_iter()
        .map(|line| match line {
            Text(words) => (&words).in_english().join("\n"),
            Control(_, label) => format!("[{}]", label.in_english()),
        })
        .collect()
}

fn shows(page: &[String], line: &str) -> bool {
    page.iter().any(|shown| shown == line)
}

#[test]
fn an_update_names_what_it_replaces_and_marks_new_requests() {
    let page = page_of(|p| {
        let scopes = p.scopes.iter().copied().filter(|s| *s != Scope::Selection).collect();
        p.previous = Some(Installed { fingerprint: "0".repeat(64), version: "v0.1.0".into(), scopes });
    });
    assert!(shows(&page, "Replaces installed v0.1.0"));
    assert!(shows(&page, "[Allow selected text · new request]"));
    assert!(shows(&page, "[Allow project name]"));
    assert!(shows(&page, "[Install approved release]"));
    let page = page_of(|p| p.previous = Some(Installed::of(p)));
    assert!(shows(&page, "[Open approved release]"));
    assert!(!page.iter().any(|line| line.contains("Replaces") || line.contains("new request")));
}

#[test]
fn a_move_holds_installation_back_until_the_notes_are_decided() {
    let handover = |native_notes, own_notes, choice| {
        page_of(|p| p.handover = Some(Handover { moving: true, native_notes, decrypts: false, own_notes, choice }))
    };
    for (native, own, choices) in [
        (false, false, vec!["[Confirm the move]"]),
        (false, true, vec!["[Confirm the move]"]),
        (true, false, vec!["[Move and bring my notes]", "[Move and start without notes]"]),
        (true, true, vec!["[Move and bring my notes]", "[Move and keep earlier portable notes]"]),
    ] {
        let page = handover(native, own, None);
        assert!(choices.iter().all(|choice| shows(&page, choice)), "{page:?}");
        assert!(!shows(&page, "[Install approved release]"));
        assert!(shows(&handover(native, own, Some(Notes::Leave)), "[Install approved release]"));
    }
    assert!(shows(&handover(true, false, Some(Notes::Bring)), "[Chosen · Move and bring my notes]"));
}

#[test]
fn copying_encrypted_notes_to_an_ordinary_file_is_said_before_it_is_chosen() {
    let page = |choice| {
        let handover = Handover { moving: true, native_notes: true, decrypts: true, own_notes: false, choice };
        page_of(|p| p.handover = Some(handover))
    };
    let asked = page(None);
    assert!(
        shows(&asked, &says::notes_decrypted().in_english()) && shows(&asked, "[Move and copy my notes unencrypted]")
    );
    assert!(shows(&asked, "[Move and start without notes]") && !shows(&asked, "[Install approved release]"));
    assert!(shows(&page(Some(Notes::Bring)), "[Install approved release]"));
}

#[test]
fn installing_says_where_data_goes_once_saving_is_allowed() {
    let page = page_of(|_| {});
    assert!(shows(&page, "[Allow saving on this device]") && shows(&page, "Memory only · closing discards changes"));
    let allowed = |p: &mut Package| assert!(p.grants.insert(Scope::Storage));
    assert!(shows(&page_of(allowed), &says::saves_plain().in_english()));
    let page = page_of(|p| {
        allowed(p);
        p.encrypted = true;
    });
    assert!(shows(&page, &says::saves_encrypted().in_english()) && !shows(&page, &says::saves_plain().in_english()));
}
