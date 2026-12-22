use super::*;

#[test]
fn a_noncanonical_url_is_refused_before_downloading() {
    let repo = &package::fixtures()[0].repository;
    for url in
        [repo.replace("https:", "http:"), format!("{repo}/releases/download/latest/asset"), format!("{repo}?token=bad")]
    {
        let mut panel = Panel::default();
        panel.open();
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
    panel.receive(Delivery { instance: Arc::new(()), result: Err("stale") });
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
    panel.problem = Some("Storage unavailable");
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

#[test]
fn reopening_after_a_background_failure_keeps_the_reason_until_retry() {
    let instance = Arc::new(());
    let session = Session { instance: instance.clone(), sender: None, worker: None, latest: Default::default() };
    let mut panel = Panel { visible: true, stage: Stage::Pending(session), ..Default::default() };
    panel.act(Hit::Hide, |_| false);
    panel.receive(Delivery { instance, result: Err("cannot save panel changes") });
    assert!(!panel.visible);
    panel.open();
    assert!(matches!(panel.stage, Stage::Stopped("cannot save panel changes")));
    panel.act(Hit::Retry, |_| false);
    assert!(matches!(panel.stage, Stage::Install(_)));
}

#[test]
fn retry_preserves_identity_and_invalidates_old_hit_areas() {
    let mut panel = Panel { visible: true, packages: package::examples(), ..Default::default() };
    panel.choose(1);
    let chosen = package::fixtures().remove(1);
    panel.package = Some(chosen.clone());
    panel.stage = Stage::Stopped("unavailable");
    for hit in [Hit::Retry, Hit::Hide] {
        let before = panel.generation;
        panel.act(hit, |_| false);
        assert_ne!(before, panel.generation);
    }
    panel.open();
    assert!(panel.package().is_none());
    assert!(matches!(panel.stage,Stage::Install(url) if url==chosen.repository));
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
    p.receive(Delivery { instance, result: Err("stopped") });
    assert!(!p.access);
    p.act(Hit::Retry, |_| false);
    assert!(p.removing);
    p.act(Hit::Cancel, |_| false);
    assert_eq!(p.recovery.as_ref().unwrap().fields()[0].value, "draft");
    p.act(Hit::Retry, |_| false);
    p.act(Hit::ConfirmRemoval, |_| false);
    assert!(matches!(p.stage, Stage::Install(_)) && p.recovery.is_none());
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
    let mut p = Panel::default();
    p.open();
    p.edit(&format!("https://github.com/{}/{}/", "U".repeat(118), "R".repeat(118)));
    assert_eq!(p.cursor, 257);
    assert!(p.problem.is_none());
    p.edit("a");
    assert!(p.problem.is_some());
}

#[test]
fn async_paste_is_one_shot_and_never_follows_focus_or_edits() {
    let mut p = Panel::default();
    p.open();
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
    for change in 0..5 {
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
                p.act(Hit::Hide, |_| false);
                p.open();
            }
            3 => {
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
    assert!(!p.problem.unwrap().contains("secret"));
    p.select(Some(Field::Input(1)));
    assert_eq!(p.request_paste(), None);
}

#[test]
fn empty_text_cannot_clear_warnings_or_invalidate_explicit_paste() {
    let mut panel = Panel::default();
    panel.open();
    let revision = panel.request_paste().unwrap();
    panel.problem = Some("Cannot save this draft");
    panel.edit("");
    assert_eq!(panel.warning(), Some("Cannot save this draft"));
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
    assert!(panel.warning().is_some_and(|s| s.contains("retype")));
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
fn terminal_ime_and_return_to_install_do_not_inherit_busy_input() {
    let session = Session { instance: Arc::new(()), sender: None, worker: None, latest: Default::default() };
    let mut panel = Panel { stage: Stage::Pending(session), ..Default::default() };
    panel.reject_busy_input();
    assert!(panel.warning().is_none());
    panel.visible = true;
    panel.focus = Some(Field::Input(1));
    panel.edit("private");
    assert!(panel.warning().is_some());
    panel.retry();
    panel.edit("https://github.com/example/notes");
    assert!(matches!(panel.stage,Stage::Install(url) if url.ends_with("/notes")));
}

impl Panel {
    pub fn reviewing(package: Arc<Package>) -> Self {
        Self { visible: true, stage: Stage::Review, package: Some(package), ..Default::default() }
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
    failed.receive(Delivery { instance: instance.clone(), result: Err("panel stopped") });
    assert_eq!(failed.kept_release(), Some(&old));

    let mut opened = waiting(&instance);
    let view = br#"{"api":4,"turn":0,"components":[{"kind":"text","label":"Ready"}],"state":""}"#;
    opened.receive(Delivery { instance: instance.clone(), result: View::parse(view, 0).map(Response::View) });
    assert!(opened.package().unwrap().installed());
    opened.receive(Delivery { instance, result: Err("panel stopped") });
    assert_eq!(opened.kept_release(), None);
}
