//! The `history` smoke check: a session's
//! history tab in the real app, against real daemons in scratch homes, on
//! the smoke suite's own framework (`smoke.rs`), as the `share` check is.

use super::*;
use yori_client::Role;

/// The history tab shown, as `state` has it (null while none is).
fn tab(s: &Value) -> &Value {
    &s["history"]
}

/// Its entries' words, newest first.
fn texts(s: &Value) -> Vec<String> {
    tab(s)["entries"]
        .as_array()
        .map(|e| e.iter().filter_map(|e| e["text"].as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

/// Whether `want` (newest first) are among `got` in that order.
fn in_order(got: &[String], want: &[&str]) -> bool {
    let mut at = 0;
    for w in want {
        match got[at..].iter().position(|g| g == w) {
            Some(i) => at += i + 1,
            None => return false,
        }
    }
    true
}

/// A client of `peer`'s own socket, said to be `name` there.
fn client_as(peer: &Peer, name: &str) -> std::sync::Arc<Client> {
    let mut options = Options::new(&peer.home);
    options.name = Some(name.into());
    options.yori = Some(yori());
    options.env = Some(peer.env().into_iter().map(|(k, v)| (k.into(), v.into())).collect());
    let client = peer.runtime.block_on(async { tokio::time::timeout(WAIT, Client::connect_with(options)).await });
    std::sync::Arc::new(client.expect("connected in time").expect("connected"))
}

/// `/bin/cat` started by `client` on `peer`, in `folder` (made first, so
/// its session takes the folder's name), or in session `session`; kept if `keep`.
fn start_cat(
    peer: &Peer,
    client: &Client,
    folder: Option<&Path>,
    session: Option<&yori_client::SessionId>,
    keep: bool,
) -> yori_client::Started {
    if let Some(f) = folder {
        std::fs::create_dir_all(f).unwrap();
    }
    let what = StartTerminal {
        session: session.cloned(),
        folder: folder.map(Path::to_path_buf),
        command: Some(vec!["/bin/cat".into()]),
        size: Size::new(80, 24),
        keep: Some(keep),
        conversation: None,
    };
    let started = peer.runtime.block_on(async { tokio::time::timeout(WAIT, client.start(what)).await });
    started.expect("started in time").expect("started")
}

impl Smoke {
    /// A shot for the owner: `smoke-history-<label>.png`,
    /// the pointer away from everything; nothing without `YORI_SMOKE_SHOTS`.
    fn keep_history_shot(&self, label: &str) {
        if std::env::var_os("YORI_SMOKE_SHOTS").is_none() {
            return;
        }
        let s = self.state();
        let (w, h) = (s["window"]["width"].as_f64().unwrap(), s["window"]["height"].as_f64().unwrap());
        self.input(json!([{"type": "pointer", "action": "move", "x": w - 4.0, "y": h - 4.0}]));
        std::thread::sleep(Duration::from_millis(100));
        let dir = PathBuf::from(std::env::var_os("YORI_SMOKE_SHOTS").unwrap());
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("smoke-history-{label}.png"));
        let r = self.ask(json!({"cmd": "shot", "path": path}));
        assert_eq!(r["ok"], true, "{r}");
        eprintln!("history: kept {}", path.display());
    }

    /// Scroll the focused history tab to its end (End), then click "Show
    /// earlier", and wait for its read.
    fn show_earlier(&self) {
        self.key("end");
        self.until("Show earlier in view", |s| yori_automation::state::button(s, "Show earlier").is_some());
        self.click_button("Show earlier");
        self.until("the earlier page read", |s| tab(s)["loading"] == false);
    }
}

/// The session history tab. On a scratch
/// peer, studio, Alice (at its own socket) starts `api`; this window, an
/// owner of studio, opens it, makes a key code in the Share dialog, and
/// Kai, at a machine of his own, joins with it and is let in; control is
/// handed to him, taken back, handed again and handed back; Kai is
/// lowered to watch only, an unused key code is revoked, and Kai removed.
/// The Share dialog's footer link opens "api · history" in api's group:
/// every one of those, newest first, under its day, with its people in
/// their colours. A terminal Alice starts meanwhile shows at the top, as
/// it happens. A session of this machine with more than 200 entries shows
/// the newest 200, then "Show earlier" the rest. A session of another
/// peer, lab, whose history file was damaged while its daemon was stopped
/// (moved aside, a new one started) says nothing is recorded yet. A
/// session kai-box shares with this home: `session.history` isn't offered
/// there, and run anyway says only an owner reads it, asking nothing.
/// With `YORI_SMOKE_SHOTS`, the screens with no board for the owner:
/// `smoke-history-*.png`, a narrow window and Yori Light too, and a history past
/// its 10,000 entries with its dropped-entries note.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn history() {
    let shots = std::env::var_os("YORI_SMOKE_SHOTS").is_some();
    let mut app = Smoke::unlaunched("history");
    let studio = app.add_peer("studio");
    let alice = client_as(&app.peers[studio], "alice");
    let api_dir = app.peers[studio].home.parent().unwrap().join("api");
    let api = start_cat(&app.peers[studio], &alice, Some(&api_dir), None, false);
    let mut kai = app.new_peer("kai");

    // Kai-box shares a session of its own with this home, a viewer there.
    let mut kai_box = app.new_peer("kai-box");
    let theirs = kai_box.start_command(&["/bin/cat"]);
    let inviter = kai_box.client();
    let mut invitation = kai_box
        .runtime
        .block_on(async {
            tokio::time::timeout(
                WAIT,
                inviter.invite(
                    &theirs.session,
                    Role::Viewer,
                    Duration::from_secs(600),
                    yori_client::JoinFrom::Networks,
                ),
            )
            .await
        })
        .expect("invited in time")
        .expect("invited");
    let (code, at) = (invitation.code().to_string(), kai_box.listening());
    let here = app.client();
    let joining = app
        .runtime
        .block_on(async { tokio::time::timeout(WAIT, here.join(&code, &at, None)).await })
        .expect("asked in time")
        .expect("asked");
    let asked = kai_box.runtime.block_on(async { tokio::time::timeout(WAIT, invitation.next()).await });
    let Ok(Some(yori_client::InviteEvent::JoinRequest { join, .. })) = asked else { panic!("kai-box wasn't asked") };
    invitation.confirm(join, true).unwrap();
    app.runtime
        .block_on(async { tokio::time::timeout(WAIT, joining.confirm(true)).await })
        .expect("joined in time")
        .expect("joined");
    drop(invitation);
    app.peers.push(kai_box);

    // Lab: `quiet`, its history file damaged while lab's daemon is stopped.
    let lab = app.add_peer("lab");
    let quiet_dir = app.peers[lab].home.parent().unwrap().join("quiet");
    let bob = app.peers[lab].client();
    // Kept, so the answer is the daemon's word that the start settled: a
    // kept start is answered once the sessions file says it is no longer
    // pending. The next daemon records a pending start the damaged history
    // lacks, so quiet's history wouldn't be empty. Kept
    // changes nothing else: its holder outlives the stop, never a new shell.
    let quiet = start_cat(&app.peers[lab], &bob, Some(&quiet_dir), None, true);
    drop(bob);
    // Its history on disk before lab's daemon is stopped (by SIGTERM, which
    // ends it at once): its writer thread writes the first entry a moment
    // after the session starts, so a stop at once may come first.
    let logs = app.peers[lab].home.join("state/history");
    let has_log = |dir: &std::path::Path| {
        std::fs::read_dir(dir).is_ok_and(|d| d.flatten().any(|e| e.path().extension().is_some_and(|x| x == "log")))
    };
    crate::wait_until(WAIT, "quiet's history file", || if has_log(&logs) { Ok(()) } else { Err(()) });
    app.peers[lab].stop();
    let mut damaged = 0;
    for e in std::fs::read_dir(&logs).unwrap().flatten() {
        if e.path().extension().is_some_and(|x| x == "log") {
            std::fs::write(e.path(), b"not a session history").unwrap();
            damaged += 1;
        }
    }
    assert_eq!(damaged, 1, "quiet's history file, in {}", logs.display());
    app.peers[lab].start();

    app.launch();
    let s = app.until_ready();
    let local_session = focused(&s).unwrap()["session"].as_str().unwrap().to_string();
    app.until_machine("studio", "direct", WAIT);
    app.until_machine("lab", "direct", WAIT);
    app.input(json!([{"type": "focus", "focused": true}]));

    // Api, opened from the sidebar; this window drives it.
    let s = app.until("api listed", |s| {
        s["sidebar"]["sessions"].as_array().is_some_and(|r| r.iter().any(|r| r["id"] == api.session.as_str()))
    });
    let row = s["sidebar"]["sessions"].as_array().unwrap().iter().find(|r| r["id"] == api.session.as_str()).unwrap();
    assert_eq!(row["name"], "api");
    app.click_rect(&row["rect"]);
    let t = api.terminal.clone();
    let pane_of =
        |s: &Value| -> Option<Value> { s["panes"].as_array()?.iter().find(|p| p["terminal"] == t.as_str()).cloned() };
    app.until("api's pane, driving", |s| pane_of(s).is_some_and(|p| p["state"] == "running" && p["driving"] == true));

    // A key code made in the Share dialog; Kai joins with it, let in.
    app.key("cmd-s");
    app.until("api's Share dialog, read", |s| {
        s["share"]["session"] == api.session.as_str() && s["share"]["read"] == true
    });
    app.click_button("Watch and drive when handed control");
    app.until("they can drive", |s| s["share"]["they_can"] == "editor");
    app.click_button("Make key code");
    let s = app.until("a key code", |s| s["share"]["code"].is_object());
    let code = s["share"]["code"]["code"].as_str().unwrap().to_string();
    let studio_at = app.peers[studio].listening();
    let kai_here = kai.client();
    let joining = kai
        .runtime
        .block_on(async { tokio::time::timeout(WAIT, kai_here.join(&code, &studio_at, Some("kai"))).await })
        .expect("asked in time")
        .expect("asked");
    app.until("kai asked about, answerable", |s| {
        s["share"]["question"]["name"] == "kai" && s["share"]["question"]["answerable"] == true
    });
    app.click_button("Let in");
    kai.runtime
        .block_on(async { tokio::time::timeout(WAIT, joining.confirm(true)).await })
        .expect("joined in time")
        .expect("joined");
    kai.client = None;
    app.key("Escape");
    app.until("the dialog closed", |s| s["share"].is_null());
    let at_kai = kai.watch_on("studio", &t, true);

    // Control: handed to Kai, taken back, handed again, handed back.
    app.until("kai in the pane", |s| {
        pane_of(s).is_some_and(|p| p["bar"]["driver"].as_str().is_some_and(|d| d.starts_with("you drive")))
    });
    app.hand_over("kai");
    app.until("kai drives", |s| pane_of(s).is_some_and(|p| p["driving"] == false));
    app.run("drive.take-or-hand-back");
    app.until("taken back", |s| pane_of(s).is_some_and(|p| p["driving"] == true));
    app.hand_over("kai");
    app.until("kai drives again", |s| pane_of(s).is_some_and(|p| p["driving"] == false));
    at_kai.hand_back().unwrap();
    app.until("handed back", |s| pane_of(s).is_some_and(|p| p["driving"] == true));

    // Kai lowered to watch only; an unused key code revoked; Kai removed.
    app.key("cmd-s");
    app.until("the dialog, kai there", |s| {
        s["share"]["people"].as_array().is_some_and(|p| p.iter().any(|p| p["name"] == "kai"))
    });
    app.scroll_to_and_click("Role of kai: Watch only");
    app.until("kai a viewer", |s| {
        s["share"]["people"].as_array().is_some_and(|p| p.iter().any(|p| p["name"] == "kai" && p["role"] == "viewer"))
    });
    // Opened again, "They can" is its default, Watch only (client.md,
    // Share), chosen on its segment, so the next key code is a viewer's.
    assert_eq!(app.state()["share"]["they_can"], "viewer");
    app.scroll_to_and_click("Make key code");
    app.until("another key code", |s| s["share"]["code"].is_object());
    app.scroll_to_and_click("Revoke key code");
    // Drawn without it before anything below is clicked: the buttons there
    // move up, and those `state` gives are the last frame's.
    app.until("revoked, and drawn so", |s| {
        s["share"]["code"].is_null() && yori_automation::state::button(s, "Revoke key code").is_none()
    });
    app.scroll_to_and_click("Remove kai");
    app.until("asked first", |s| {
        s["share"]["people"]
            .as_array()
            .is_some_and(|p| p.iter().any(|p| p["name"] == "kai" && p["removing"].is_string()))
    });
    app.scroll_to_and_click("Remove kai from api");
    app.until("kai gone", |s| s["share"]["people"].as_array().is_some_and(|p| !p.iter().any(|p| p["name"] == "kai")));
    drop(at_kai);

    // The footer's link opens "api · history", in api's group.
    app.scroll_to_and_click("Open the session's history");
    let story = [
        "laptop removed kai (viewer)",
        "laptop revoked an unused key code",
        "laptop made a key code (watch only, works for 10 min)",
        "laptop made kai a viewer",
        "kai handed api/1 back to laptop",
        "laptop handed api/1 to kai",
        "laptop took control of api/1 from kai",
        "laptop handed api/1 to kai",
        "kai joined with a key code, as an editor",
        "laptop made a key code (watch and drive when handed control, works for 10 min)",
        "alice started api/1 (/bin/cat)",
    ];
    let s = app.until_within(2 * WAIT, "api's history, its story newest first", |s| {
        s["share"].is_null()
            && tab(s)["session"] == api.session.as_str()
            && tab(s)["loading"] == false
            && in_order(&texts(s), &story)
    });
    let h = tab(&s);
    assert_eq!((h["machine_name"].as_str(), h["session_name"].as_str()), (Some("studio"), Some("api")), "{h}");
    assert_eq!(h["more"], false);
    assert!(h["said"].is_null(), "{h}");
    let entries = h["entries"].as_array().unwrap();
    let numbers: Vec<u64> = entries.iter().map(|e| e["number"].as_u64().unwrap()).collect();
    assert!(numbers.windows(2).all(|w| w[0] > w[1]), "newest first: {numbers:?}");
    for e in entries {
        let time = e["time"].as_str().unwrap();
        assert!(time.len() == 5 && time.as_bytes()[2] == b':', "{e}");
        assert!(e["day"].as_str().is_some_and(|d| d.split(' ').count() == 4), "{e}");
        for p in e["people"].as_array().unwrap() {
            assert!(p["colour"].as_str().is_some_and(|c| c.starts_with('#')), "{e}");
        }
    }
    let took = entries.iter().find(|e| e["text"] == "laptop took control of api/1 from kai").unwrap();
    let names: Vec<&str> = took["people"].as_array().unwrap().iter().filter_map(|p| p["name"].as_str()).collect();
    assert_eq!(names, ["laptop", "kai"], "the one who did it first: {took}");
    assert_eq!(took["people"][1]["initials"], "K");
    assert_ne!(took["people"][0]["colour"], took["people"][1]["colour"], "two people, two colours");
    let shown = s["tabs"].as_array().unwrap().iter().find(|t| t["shown"] == true).unwrap().clone();
    assert_eq!((shown["kind"].as_str(), shown["title"].as_str()), (Some("history"), Some("api · history")), "{shown}");
    assert_eq!(shown["group"]["session"], api.session.as_str(), "in api's group: {shown}");
    app.keep_history_shot("story");

    // A terminal Alice starts now shows at the top, as it happens. Api is
    // solo again (Kai was removed), so this app gives the new terminal a
    // tab of its own and drives it: that
    // may come above it, as it happens too.
    start_cat(&app.peers[studio], &alice, None, Some(&api.session), false);
    let s = app.until("alice's new terminal at the top", |s| {
        let t = texts(s);
        t.iter().take(2).any(|t| t.starts_with("alice started api/2"))
            && t.iter().take_while(|t| !t.starts_with("alice started api/2")).all(|t| t == "laptop drives api/2")
    });
    assert_eq!(tab(&s)["loading"], false);
    app.keep_history_shot("dark");
    if shots {
        let r = app.try_run("theme.switch", &["light"]);
        assert_eq!(r["ok"], true, "{r}");
        app.until("Yori Light", |s| s["theme"]["name"] == "Yori Light");
        app.keep_history_shot("light");
        let r = app.try_run("theme.switch", &["dark"]);
        assert_eq!(r["ok"], true, "{r}");
        app.until("Yori Dark", |s| s["theme"]["name"] == "Yori Dark");
    }

    // A session of this machine with more than 200 entries: the newest
    // 200, then "Show earlier" the rest.
    let cli = app.client();
    let local = yori_client::SessionId::new(local_session.as_str());
    app.runtime.block_on(async {
        for _ in 0..130 {
            let invited = tokio::time::timeout(
                WAIT,
                cli.invite(&local, Role::Viewer, Duration::from_secs(600), yori_client::JoinFrom::Networks),
            )
            .await;
            let invitation = invited.expect("invited in time").expect("invited");
            let id = invitation.invite().id;
            tokio::time::timeout(WAIT, cli.revoke(&id)).await.expect("revoked in time").expect("revoked");
        }
    });
    let r = app.try_run("session.history", &[local_session.as_str()]);
    assert_eq!(r["ok"], true, "{r}");
    let s = app.until("the newest 200 of this machine's session", |s| {
        tab(s)["session"] == local_session.as_str() && tab(s)["loading"] == false && texts(s).len() == 200
    });
    assert_eq!(tab(&s)["more"], true);
    let newest = tab(&s)["entries"][0]["number"].as_u64().unwrap();
    assert!(newest > 260, "{newest}");
    app.show_earlier();
    let s = app.until("every entry", |s| tab(s)["more"] == false && texts(s).len() as u64 == newest);
    let last = tab(&s)["entries"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["number"], 1, "{last}");
    assert!(yori_automation::state::button(&s, "Show earlier").is_none(), "nothing older is kept");

    // Lab's `quiet`: nothing recorded yet.
    let r = app.try_run("session.history", &[quiet.session.as_str(), "lab"]);
    assert_eq!(r["ok"], true, "{r}");
    let s = app.until("quiet's history, empty", |s| {
        tab(s)["session"] == quiet.session.as_str() && tab(s)["loading"] == false && tab(s)["said"].is_string()
    });
    assert_eq!(tab(&s)["entries"], json!([]));
    assert!(tab(&s)["said"].as_str().unwrap().starts_with("Nothing is recorded in quiet's history yet"), "{}", tab(&s));
    app.keep_history_shot("empty");

    // Kai-box's session, shared with this home: not offered, and refused
    // without asking kai-box.
    let s = app.until("kai-box's session shared with this home", |s| {
        s["sidebar"]["shared"].as_array().is_some_and(|r| r.iter().any(|r| r["rect"].is_object()))
    });
    let shared = s["sidebar"]["shared"].as_array().unwrap().iter().find(|r| r["rect"].is_object()).unwrap().clone();
    app.click_rect(&shared["rect"]);
    let theirs_t = theirs.terminal.clone();
    app.until("its pane", |s| {
        s["panes"]
            .as_array()
            .is_some_and(|p| p.iter().any(|p| p["terminal"] == theirs_t.as_str() && p["state"] == "running"))
    });
    app.run("jump");
    let s = app.until("Jump anywhere open", |s| s["jump"].is_object());
    assert!(!s["jump"]["items"].as_array().unwrap().iter().any(|i| i["id"] == "session.history"), "not offered");
    app.run("jump");
    let r = app.try_run("session.history", &[]);
    assert_eq!(r["ok"], false, "{r}");
    let why = "only an owner of kai-box reads its sessions' history";
    let s = app.until("refused, said whole in the pane", |s| {
        s["message"] == why
            && tab(s).is_null()
            && s["panes"]
                .as_array()
                .is_some_and(|p| p.iter().any(|p| p["terminal"] == theirs_t.as_str() && p["announced"]["text"] == why))
    });
    let footer = s["footer_drawn"].as_str().unwrap_or_default();
    assert!(footer == why || footer == "owners only", "{footer:?}");

    if !shots {
        return;
    }
    // A history past its 10,000 entries: its oldest tenth dropped, said
    // at the very bottom.
    let busy = start_cat(
        &app.peers[studio],
        &alice,
        Some(&app.peers[studio].home.parent().unwrap().join("busy")),
        None,
        false,
    );
    let started = Instant::now();
    let mut pairs = 0;
    // Each key code made and revoked is two entries: a bounded 6,000 at most.
    let newest = |alice: &Client, peer: &Peer| -> u64 {
        let read = peer
            .runtime
            .block_on(async { tokio::time::timeout(WAIT, alice.session_history(&busy.session, None, 1)).await });
        read.expect("read in time").expect("read").entries.last().map_or(0, |e| e.number)
    };
    // Past 10,000 entries the oldest tenth is dropped.
    while newest(&alice, &app.peers[studio]) <= 10_000 {
        assert!(pairs < 6000, "no more than 10,000 entries after {pairs} key codes");
        app.peers[studio].runtime.block_on(async {
            for _ in 0..500 {
                let made = tokio::time::timeout(
                    WAIT,
                    alice.invite(
                        &busy.session,
                        Role::Viewer,
                        Duration::from_secs(600),
                        yori_client::JoinFrom::Networks,
                    ),
                );
                let invitation = made.await.expect("invited in time").expect("invited");
                let id = invitation.invite().id;
                tokio::time::timeout(WAIT, alice.revoke(&id)).await.expect("revoked in time").expect("revoked");
            }
        });
        pairs += 500;
    }
    eprintln!("history: {pairs} key codes made and revoked in {:?}", started.elapsed());
    let r = app.try_run("session.history", &[busy.session.as_str(), "studio"]);
    assert_eq!(r["ok"], true, "{r}");
    app.until("busy's history read", |s| tab(s)["session"] == busy.session.as_str() && tab(s)["loading"] == false);
    for _ in 0..60 {
        if tab(&app.state())["more"] == false {
            break;
        }
        app.show_earlier();
    }
    let s = app.state();
    assert_eq!(tab(&s)["more"], false);
    let last = tab(&s)["entries"].as_array().unwrap().last().unwrap().clone();
    assert!(last["text"].as_str().unwrap().starts_with("earlier history was dropped ("), "{last}");
    app.key("end");
    app.keep_history_shot("dropped");

    // A narrow window (the app's narrowest, 640 px): its lines wrap, the
    // time and the avatars stay.
    app.relaunch_with_windows(|w| w["width"] = json!(640.0));
    app.until_machine("studio", "direct", DAEMON_START);
    let r = app.try_run("session.history", &[api.session.as_str(), "studio"]);
    assert_eq!(r["ok"], true, "{r}");
    app.until("api's history, narrow", |s| {
        tab(s)["session"] == api.session.as_str() && tab(s)["loading"] == false && s["window"]["width"] == 640.0
    });
    app.keep_history_shot("narrow");
}
