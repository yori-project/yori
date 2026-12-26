use super::*;
use crate::language::{Message, messages::extensions as says};

impl Panel {
    /// The form that takes a repository's URL, as Settings shows it.
    pub fn at_url_form() -> Self {
        Self {
            visible: true,
            browser: browser::Browser { open: true, ..Default::default() },
            stage: Stage::Install(String::new()),
            focus: Some(Field::Repository),
            ..Default::default()
        }
    }

    /// An extension with one empty field, running beside the panes.
    pub fn run_sample(&mut self) {
        let view = br#"{"api":4,"turn":0,"components":[{"kind":"input","id":1,"label":"Text","value":"","multiline":false}],"state":""}"#;
        let session = Session { instance: Arc::new(()), sender: None, worker: None, latest: Default::default() };
        self.package = Some(package::fixtures().remove(0));
        self.stage = Stage::Ready(session, View::parse(view, 0).unwrap());
        self.show();
    }
}

#[test]
fn a_noncanonical_url_is_refused_before_downloading() {
    let repo = &package::fixtures()[0].repository;
    for url in
        [repo.replace("https:", "http:"), format!("{repo}/releases/download/latest/asset"), format!("{repo}?token=bad")]
    {
        let mut panel = Panel::at_url_form();
        panel.stage = Stage::Install(url);
        panel.act(Hit::Inspect, |_| panic!("unexpected worker"));
        assert!(panel.problem.is_some() && matches!(panel.stage, Stage::Install(_)));
    }
}

#[test]
fn closed_instance_replies_and_stale_controls_cannot_target_another_view() {
    let (sender, receiver) = std::sync::mpsc::sync_channel(2);
    let instance = Arc::new(());
    let session =
        Session { instance: instance.clone(), sender: Some(sender), worker: None, latest: Default::default() };
    let mut panel =
        Panel { visible: true, stage: Stage::Pending(session), focus: Some(Field::Repository), ..Default::default() };
    panel.receive(Delivery { instance: Arc::new(()), result: Err(says::stopped()) });
    assert!(matches!(panel.stage, Stage::Pending(_)));
    let bytes = br#"{"api":4,"turn":5,"components":[{"kind":"input","id":12,"label":"Value","value":"edit","multiline":false},{"kind":"actions","items":[{"id":1,"label":"Keep"}]}],"state":""}"#;
    panel.receive(Delivery { instance, result: View::parse(bytes, 5).map(Response::View) });
    panel.act(Hit::Remove, |_| false);
    panel.act(Hit::Remove, |_| false);
    panel.edit("hidden edit");
    panel.act(panel.primary(), |_| false);
    assert!(panel.removing && receiver.try_recv().is_err());
    panel.act(Hit::Cancel, |_| false);
    panel.act(Hit::Button(4, 1), |_| false);
    panel.act(Hit::Button(5, 2), |_| false);
    panel.edit(&"文".repeat(90));
    panel.act(panel.primary(), |_| false);
    assert!(receiver.try_recv().is_err());
    assert!(panel.warning().is_some());
    panel.act(Hit::Edit(Field::Input(12)), |_| false);
    assert!(panel.warning().is_none(), "refocusing the unchanged valid field acknowledges an oversized edit");
    panel.problem = Some(says::not_saved());
    panel.act(Hit::Edit(Field::Input(12)), |_| false);
    assert!(panel.warning().is_some(), "refocus cannot dismiss storage errors");
    panel.problem = None;
    panel.edit("!");
    panel.act(panel.primary(), |_| false);
    panel.act(Hit::Button(5, 1), |_| false);
    assert!(matches!(receiver.try_recv(), Ok(Work::SaveDraft)));
    let Work::Submit(request) = receiver.try_recv().unwrap() else { panic!() };
    assert_eq!(
        (request.turn, request.action, request.fields[0].value.as_str()),
        (6, Action::Submit { id: 1 }, "edit!")
    );
    assert!(receiver.try_recv().is_err());
}

#[test]
fn closing_immediately_drains_the_final_draft() {
    let (sender, requests) = std::sync::mpsc::sync_channel(2);
    let (persisted, result) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        assert!(matches!(requests.recv(), Ok(Work::SaveDraft)));
        assert!(requests.recv().is_err());
        persisted.send(()).unwrap();
    });
    let session =
        Session { instance: Arc::new(()), sender: Some(sender), latest: Default::default(), worker: Some(worker) };
    session.sender.as_ref().unwrap().try_send(Work::SaveDraft).unwrap();
    let mut stage = Stage::Pending(session);
    let mut workers = Workers::default();
    workers.track(&mut stage);
    drop(stage);
    workers.finish();
    assert!(result.try_recv().is_ok());
}

/// An extension being opened from its page in Settings.
fn opening(instance: &Arc<()>) -> Panel {
    let session = Session { instance: instance.clone(), sender: None, worker: None, latest: Default::default() };
    let mut panel = Panel::at_url_form();
    panel.package = Some(package::fixtures().remove(0));
    panel.stage = Stage::Pending(session);
    panel.select(Some(Field::Surface));
    panel
}

fn first_view() -> Result<Response, Message> {
    let bytes = br#"{"api":4,"turn":0,"components":[{"kind":"input","id":2,"label":"Text","value":"draft","multiline":false}],"state":""}"#;
    View::parse(bytes, 0).map(Response::View)
}

#[test]
fn an_extension_comes_up_beside_the_panes_and_takes_the_keys_only_if_waited_for() {
    let instance = Arc::new(());
    let mut waited = opening(&instance);
    assert!(waited.setting_up() && !waited.side_visible());
    let aftermath = waited.receive(Delivery { instance: instance.clone(), result: first_view() });
    assert_eq!(aftermath, Some(Aftermath::LeaveSettings));
    assert!(waited.side_visible() && waited.focus == Some(Field::Input(2)));

    let mut left = opening(&instance);
    left.exit_browser();
    assert!(!left.side_visible(), "nothing to show yet");
    assert_eq!(left.receive(Delivery { instance, result: first_view() }), None);
    assert!(left.side_visible() && !left.focused());
}

#[test]
fn a_failure_to_open_stays_on_the_page_or_is_said_once_the_page_is_left() {
    let instance = Arc::new(());
    let failed = || Delivery { instance: instance.clone(), result: Err(says::list_unavailable()) };
    let mut waited = opening(&instance);
    assert_eq!(waited.receive(failed()), None);
    assert!(waited.setting_up() && matches!(&waited.stage, Stage::Stopped(why) if *why == says::list_unavailable()));

    let mut left = opening(&instance);
    left.exit_browser();
    assert_eq!(left.receive(failed()), Some(Aftermath::Say(says::list_unavailable())));
    assert!(matches!(left.stage, Stage::Closed) && !left.visible);
}

#[test]
fn leaving_the_page_ends_an_unfinished_review_and_keeps_a_running_draft() {
    let mut reviewing = Panel::reviewing(package::fixtures().remove(0));
    reviewing.act(Hit::Scope(Scope::Storage), |_| false);
    assert!(reviewing.allowed(Scope::Storage));
    reviewing.exit_browser();
    assert!(matches!(reviewing.stage, Stage::Closed) && !reviewing.allowed(Scope::Storage));

    let mut running = Panel::default();
    running.run_sample();
    running.edit("draft");
    running.browser = browser::Browser { open: true, was_visible: true, ..Default::default() };
    running.exit_browser();
    assert!(running.side_visible());
    assert!(matches!(&running.stage, Stage::Ready(_, view) if view.fields()[0].value == "draft"));
}

#[test]
fn back_leaves_a_removal_then_a_review_then_the_page() {
    let mut panel = Panel::reviewing(package::fixtures().remove(0));
    panel.browser.detail = Some(0);
    let back = |panel: &mut Panel| panel.act(Hit::Browse(browser::Nav::Back), |_| false);
    panel.act(Hit::Remove, |_| false);
    assert!(panel.removing);
    back(&mut panel);
    assert!(!panel.removing && matches!(panel.stage, Stage::Review));
    back(&mut panel);
    assert!(!panel.setting_up() && panel.browser.detail == Some(0));
    back(&mut panel);
    assert!(panel.browser.open && panel.browser.detail.is_none());
}

#[test]
fn removing_from_the_page_reads_the_list_again() {
    let instance = Arc::new(());
    let mut panel = opening(&instance);
    let reply = Delivery { instance, result: Ok(Response::Removed) };
    assert_eq!(panel.receive(reply), Some(Aftermath::Refresh));
    assert!(matches!(panel.stage, Stage::Closed) && panel.browser.open);
}

#[test]
fn an_extension_asked_for_by_name_is_reviewed_once_the_list_is_in() {
    for (approval, aftermath) in
        [(package::Approval::Approved, Some(Aftermath::Review)), (package::Approval::Blocked, None)]
    {
        let mut installed = (*package::fixtures().remove(0)).clone();
        installed.approval = approval;
        let entry = browser::Entry { package: Arc::new(installed), listing: None };
        let loading = Arc::new(());
        let mut panel = Panel::reviewing(package::fixtures().remove(1));
        panel.want(&entry.package.repository);
        assert!(!panel.setting_up(), "it replaces an unfinished review");
        panel.browser.loading = Some(loading.clone());
        let catalog = browser::Catalog { installed: vec![entry], ..Default::default() };
        let result = Ok(Response::Catalog(Box::new(catalog)));
        assert_eq!(panel.receive(Delivery { instance: loading, result }), aftermath);
        assert_eq!(panel.browser.selected().unwrap().package.approval, approval);
    }
}

#[test]
fn a_hidden_extension_that_fails_keeps_its_draft_and_reason() {
    let instance = Arc::new(());
    let mut panel = opening(&instance);
    panel.receive(Delivery { instance: instance.clone(), result: first_view() });
    panel.act(Hit::Hide, |_| false);
    assert_eq!(panel.receive(Delivery { instance, result: Err(says::not_saved()) }), None);
    assert!(!panel.visible);
    panel.show();
    assert!(panel.side_visible() && matches!(&panel.stage, Stage::Stopped(why) if *why == says::not_saved()));
    assert_eq!(panel.recovery.as_ref().unwrap().fields()[0].value, "draft");
}

#[test]
fn a_read_only_view_keeps_input_local_and_a_page_survives_focus_loss() {
    let instance = Arc::new(());
    let session = Session { instance: instance.clone(), sender: None, worker: None, latest: Default::default() };
    let mut panel =
        Panel { visible: true, stage: Stage::Pending(session), focus: Some(Field::Repository), ..Default::default() };
    let bytes = br#"{"api":4,"turn":0,"components":[{"kind":"text","label":"Ready"}],"state":""}"#;
    panel.receive(Delivery { instance, result: View::parse(bytes, 0).map(Response::View) });
    assert!(panel.focused());
    assert_eq!(panel.focus, Some(Field::Surface));
    assert_eq!(panel.primary(), Hit::Background);
    panel.edit("ignored");
    assert_eq!(panel.next_field(), None);
    panel.act(Hit::Page(1), |_| false);
    panel.select(None);
    assert_eq!(panel.page, Page::Number(1));
    panel.select(Some(Field::Input(3)));
    panel.select(None);
    assert_eq!(panel.page, Page::Reveal(3));
}

#[test]
fn failure_during_access_retains_the_last_draft_until_discard() {
    let instance = Arc::new(());
    let session = Session { instance: instance.clone(), sender: None, worker: None, latest: Default::default() };
    let mut p = Panel { visible: true, stage: Stage::Pending(session), ..Default::default() };
    let bytes=br#"{"api":4,"turn":0,"components":[{"kind":"input","id":2,"label":"Text","value":"draft","multiline":false}],"state":""}"#;
    p.receive(Delivery { instance: instance.clone(), result: View::parse(bytes, 0).map(Response::View) });
    p.act(Hit::Access, |_| false);
    p.receive(Delivery { instance, result: Err(says::stopped()) });
    assert!(!p.access);
    p.act(Hit::Discard, |_| false);
    assert!(p.removing);
    p.act(Hit::Cancel, |_| false);
    assert_eq!(p.recovery.as_ref().unwrap().fields()[0].value, "draft");
    p.act(Hit::Discard, |_| false);
    p.act(Hit::ConfirmRemoval, |_| false);
    assert!(matches!(p.stage, Stage::Closed) && p.recovery.is_none() && !p.visible);
}

#[test]
fn repository_edits_and_review_share_a_strict_canonical_form() {
    let mixed = "HTTPS://GitHub.COM/Example-Org/A_Project.v2/";
    let expected = "https://github.com/example-org/a_project.v2";
    assert_eq!(package::canonical_repository(mixed).as_deref(), Some(expected));
    assert!(!package::repository(mixed));
    let mut signed = package::examples().remove(0);
    let original = signed.repository.clone();
    signed.repository = original.to_ascii_uppercase();
    assert!(!signed.valid(&original));
    for invalid in [
        "https://github.com.evil.test/user/repo",
        "https://github.com@evil.test/user/repo",
        "https://user@github.com/user/repo",
        "https://github.com:443/user/repo",
        "https://github.com/org/repo//",
        "https://github.com/org/repo#issue",
        "https://github.com/org/repo?x",
        "https://github.com/../repo",
        "https://github.com/org/%2e%2e",
        "https://github.com/o/r\n",
        "https://github.com/o/r\rmore",
        "https://github.com/o/文",
        "https://github.com/org/repo/tree/main",
    ] {
        assert_eq!(package::canonical_repository(invalid), None);
    }
    let mut p = Panel::at_url_form();
    p.edit(&format!("https://github.com/{}/{}/", "U".repeat(118), "R".repeat(118)));
    assert_eq!(p.cursor, 257);
    assert!(p.problem.is_none());
    p.edit("a");
    assert!(p.problem.is_some());
}

#[test]
fn async_paste_is_one_shot_and_never_follows_focus_or_edits() {
    let mut p = Panel::at_url_form();
    let url = "https://github.com/Team/One/";
    let first = p.request_paste().unwrap();
    let second = p.request_paste().unwrap();
    p.finish_paste(first, Some(url));
    assert_eq!(p.cursor, 0);
    p.finish_paste(second, Some(url));
    let canonical = "https://github.com/team/one";
    assert_eq!(p.cursor, canonical.len());
    p.finish_paste(second, None);
    assert!(p.problem.is_none());
    for change in 0..4 {
        let ticket = p.request_paste().unwrap();
        match change {
            0 => {
                p.select(None);
                p.select(Some(Field::Repository));
            }
            1 => {
                p.edit("Z");
                p.backspace();
            }
            2 => {
                p.cancel_paste();
            }
            _ => {
                p.step(false);
                p.step(true);
            }
        }
        p.finish_paste(ticket, Some("https://github.com/bad/stale"));
        p.finish_paste(ticket, None);
        assert!(matches!(&p.stage, Stage::Install(s) if s==canonical));
        assert!(p.problem.is_none());
    }
    let current = p.request_paste().unwrap();
    p.finish_paste(current, Some("https://github.com/team/one\nsecret"));
    assert!(matches!(&p.stage, Stage::Install(s) if s==canonical));
    assert!(!p.problem.as_ref().unwrap().in_english().contains("secret"));
    p.select(Some(Field::Input(1)));
    assert_eq!(p.request_paste(), None);
}

#[test]
fn empty_text_cannot_clear_warnings_or_invalidate_explicit_paste() {
    let mut panel = Panel::at_url_form();
    let revision = panel.request_paste().unwrap();
    panel.problem = Some(says::not_saved());
    panel.edit("");
    assert_eq!(panel.warning(), Some(&says::not_saved()));
    panel.finish_paste(revision, Some("https://github.com/example/notes"));
    assert!(matches!(panel.stage,Stage::Install(url) if url.ends_with("/notes")));
}

#[test]
fn busy_input_is_never_replayed_and_a_warning_survives_the_reply() {
    let instance = Arc::new(());
    let session = Session { instance: instance.clone(), sender: None, worker: None, latest: Default::default() };
    let mut panel =
        Panel { visible: true, focus: Some(Field::Input(12)), stage: Stage::Pending(session), ..Default::default() };
    panel.edit("private");
    let bytes=br#"{"api":4,"turn":2,"components":[{"kind":"input","id":12,"label":"Value","value":"next","multiline":false}],"state":""}"#;
    panel.receive(Delivery { instance, result: View::parse(bytes, 2).map(Response::View) });
    assert!(matches!(panel.stage,Stage::Ready(_,ref view) if view.fields()[0].value=="next"));
    assert!(panel.warning() == Some(&says::busy()));
    panel.edit("continuation");
    assert!(matches!(panel.stage,Stage::Ready(_,ref view) if view.fields()[0].value=="next"));
    panel.act(Hit::Edit(Field::Input(12)), |_| false);
    assert!(panel.warning().is_none());
}

#[test]
fn closing_does_not_wait_for_a_slow_reply() {
    use std::time::{Duration, Instant};
    let (sender, receiver) = std::sync::mpsc::sync_channel(2);
    let (ready, started) = std::sync::mpsc::channel();
    let (release, hold) = std::sync::mpsc::channel();
    let (done, finished) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        assert!(matches!(receiver.recv(), Ok(Work::SaveDraft)));
        ready.send(()).unwrap();
        let _ = hold.recv_timeout(Duration::from_secs(2));
        assert!(receiver.recv().is_err());
        done.send(()).unwrap();
    });
    let session =
        Session { instance: Arc::new(()), sender: Some(sender), worker: Some(worker), latest: Default::default() };
    assert!(session.send(Work::SaveDraft));
    started.recv().unwrap();
    let mut stage = Stage::Pending(session);
    let mut workers = Workers::default();
    workers.track(&mut stage);
    let start = Instant::now();
    drop(stage);
    assert!(start.elapsed() < Duration::from_millis(200));
    release.send(()).unwrap();
    workers.finish();
    finished.recv_timeout(Duration::from_secs(1)).unwrap();
}

#[test]
fn terminal_ime_and_a_new_url_do_not_inherit_busy_input() {
    let session = Session { instance: Arc::new(()), sender: None, worker: None, latest: Default::default() };
    let mut panel = Panel { stage: Stage::Pending(session), ..Default::default() };
    panel.reject_busy_input();
    assert!(panel.warning().is_none());
    panel.visible = true;
    panel.focus = Some(Field::Input(1));
    panel.edit("private");
    assert!(panel.warning().is_some());
    panel = Panel::at_url_form();
    panel.edit("https://github.com/example/notes");
    assert!(matches!(panel.stage,Stage::Install(url) if url.ends_with("/notes")));
}

impl Panel {
    pub fn reviewing(package: Arc<Package>) -> Self {
        Self { stage: Stage::Review, package: Some(package), focus: Some(Field::Surface), ..Self::at_url_form() }
    }
}

fn permitted(change: impl FnOnce(&mut Package)) -> Panel {
    let mut package = (*package::fixtures().remove(0)).clone();
    package.approval = package::Approval::Approved;
    change(&mut package);
    Panel::reviewing(Arc::new(package))
}

#[test]
fn a_move_cannot_start_before_its_choice_and_a_choice_can_be_taken_back() {
    let handover =
        package::Handover { moving: true, native_notes: true, decrypts: false, own_notes: false, choice: None };
    let mut panel = permitted(|p| p.handover = Some(handover));
    let choice = |panel: &Panel| panel.package().unwrap().handover.as_ref().unwrap().choice;
    panel.act(Hit::Install, |_| panic!("opened without a choice"));
    assert!(matches!(panel.stage, Stage::Review));
    panel.act(Hit::Notes(Notes::Bring), |_| false);
    assert_eq!(choice(&panel), Some(Notes::Bring));
    panel.act(Hit::Notes(Notes::Leave), |_| false);
    assert_eq!(choice(&panel), Some(Notes::Leave));
    panel.act(Hit::Notes(Notes::Leave), |_| false);
    assert_eq!(choice(&panel), None);
    panel.act(Hit::Install, |_| panic!("opened after taking the choice back"));
    assert!(matches!(panel.stage, Stage::Review));
}

#[test]
fn only_an_update_that_never_opened_offers_the_kept_release() {
    let old = Installed { fingerprint: "0".repeat(64), version: "v0.1.0".into(), scopes: vec![] };
    let waiting = |instance: &Arc<()>| {
        let session = Session { instance: instance.clone(), sender: None, worker: None, latest: Default::default() };
        let mut panel = permitted(|p| p.previous = Some(old.clone()));
        panel.stage = Stage::Pending(session);
        panel
    };
    let instance = Arc::new(());
    let mut failed = waiting(&instance);
    failed.receive(Delivery { instance: instance.clone(), result: Err(says::stopped()) });
    assert_eq!(failed.kept_release(), Some(&old));

    let mut opened = waiting(&instance);
    let view = br#"{"api":4,"turn":0,"components":[{"kind":"text","label":"Ready"}],"state":""}"#;
    opened.receive(Delivery { instance: instance.clone(), result: View::parse(view, 0).map(Response::View) });
    assert!(opened.package().unwrap().installed());
    opened.receive(Delivery { instance, result: Err(says::stopped()) });
    assert_eq!(opened.kept_release(), None);
}
