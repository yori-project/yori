//! The smoke checks of collaboration, on the smoke
//! suite's own framework (`smoke.rs`): `presence` and `handoff`. Each person in
//! them is a scratch home of its own with a key of its own, on loopback only,
//! as [`Smoke::add_peer`]'s machines are: a member, by a key code. (The session
//! machine's owners, its own socket and its devices, are one person with this
//! window there, D26: you.)

use super::*;
use yori_client::{Event, Role};

/// The pane that shows terminal `t`.
fn pane_of<'a>(s: &'a Value, t: &TerminalId) -> Option<&'a Value> {
    s["panes"].as_array()?.iter().find(|p| p["terminal"] == t.as_str())
}

/// The people on the bar of the pane that shows `t`, as `state` says them.
fn people<'a>(s: &'a Value, t: &TerminalId) -> Vec<&'a Value> {
    pane_of(s, t).and_then(|p| p["bar"]["members"].as_array()).map(|m| m.iter().collect()).unwrap_or_default()
}

/// The names on that bar, in order.
fn names(s: &Value, t: &TerminalId) -> Vec<String> {
    people(s, t).iter().map(|m| m["name"].as_str().unwrap_or("").to_string()).collect()
}

/// That bar has exactly the people `others` (in the order of their
/// connections, which the check can't choose) and then you, last.
fn others_then_you(s: &Value, t: &TerminalId, others: &[&str]) -> bool {
    let mut got = names(s, t);
    if got.pop().as_deref() != Some("laptop") {
        return false;
    }
    got.sort();
    let mut want: Vec<String> = others.iter().map(|o| o.to_string()).collect();
    want.sort();
    got == want
}

/// The person called `name` on that bar.
fn person<'a>(s: &'a Value, t: &TerminalId, name: &str) -> Option<&'a Value> {
    people(s, t).into_iter().find(|m| m["name"] == name)
}

/// A click on the first avatar on `one`'s bar (whose it is, the check can't
/// choose) opens their card (its shot): who, their role, here, looking at it
/// if they do, their key; nothing typed reaches the
/// program while it is open; Escape closes it. "+2" opens the list of the
/// two past the three drawn, and the `fourth`'s name its card; an app key
/// closes it and runs.
fn person_card(app: &Smoke, one: &TerminalId, fourth: &str) {
    let s = app.state();
    let first = people(&s, one).into_iter().find(|m| m["drawn"] == true).expect("someone drawn on one's bar").clone();
    app.click_rect(&first["rect"]);
    let s = app.until("their card", |s| s["person_card"]["card"]["name"] == first["name"]);
    let card = &s["person_card"]["card"];
    let line = card["line"].as_str().unwrap();
    assert!(line.starts_with("editor · here"), "{card}");
    assert_eq!(line.ends_with("· looking at it"), first["looking"] == true, "{card}");
    assert!(card["key"].as_str().is_some_and(|k| k.starts_with("key ")), "{card}");
    app.keep_task_shot_away("smoke", "person-card");
    app.type_text("zz");
    app.key("escape");
    app.until("the card closed", |s| s["person_card"].is_null());
    app.type_text("yy\n");
    let s = app.until("only what was typed after it", |s| pane_of(s, one).is_some_and(|p| shows(p, "yy")));
    assert!(!shows(pane_of(&s, one).unwrap(), "zz"), "the card took the keys typed while it was open");
    let more = pane_of(&s, one).unwrap()["bar"]["more_rect"].clone();
    app.click_rect(&more);
    let s = app
        .until("the list of the rest", |s| s["person_card"]["list"]["people"].as_array().is_some_and(|p| p.len() == 2));
    let listed: Vec<&str> =
        s["person_card"]["list"]["people"].as_array().unwrap().iter().filter_map(|p| p["name"].as_str()).collect();
    assert!(listed.contains(&fourth), "{listed:?}");
    app.click_button(fourth);
    app.until("the fourth's card, from the list", |s| s["person_card"]["card"]["name"] == fourth);
    app.key(crate::SIDEBAR_TOGGLE_KEY);
    app.until("the sidebar, the card closed", |s| s["sidebar"]["rail"] == false && s["person_card"].is_null());
    app.key(crate::SIDEBAR_TOGGLE_KEY);
    app.until("the rail again", |s| s["sidebar"]["rail"] == true);
}

impl Peer {
    /// Another terminal (`cat`) in `session` there, started by Bob.
    fn start_in(&mut self, session: &yori_client::SessionId) -> yori_client::Started {
        let what = StartTerminal {
            session: Some(session.clone()),
            folder: None,
            command: Some(vec!["/bin/cat".into()]),
            size: Size::new(80, 24),
            keep: Some(false),
            conversation: None,
        };
        let client = self.client();
        let started = self.runtime.block_on(async { tokio::time::timeout(WAIT, client.start(what)).await });
        started.expect("started in time").expect("started")
    }

    /// This home's client of machine `host`, which it dials (as one of its
    /// devices): a person of their own key there.
    pub(super) fn client_of(&mut self, host: &str) -> std::sync::Arc<Client> {
        if self.client.is_none() {
            let mut options = Options::new(&self.home);
            options.name = Some(self.name.clone());
            options.yori = Some(yori());
            options.env = Some(self.env().into_iter().map(|(k, v)| (k.into(), v.into())).collect());
            let host = host.to_string();
            let client = self
                .runtime
                .block_on(async { tokio::time::timeout(WAIT, Client::connect_to_with(options, &host)).await });
            self.client = Some(std::sync::Arc::new(client.expect("connected in time").expect("connected")));
        }
        self.client.clone().unwrap()
    }

    /// They watch `terminal` on `host` from their own home (attached until
    /// the attachment is dropped), looking at it or not.
    pub(super) fn watch_on(&mut self, host: &str, terminal: &TerminalId, looking: bool) -> yori_client::Attachment {
        self.watch_on_at(host, terminal, Size::new(80, 24), looking)
    }

    /// As [`Peer::watch_on`], in a window of `size`.
    pub(super) fn watch_on_at(
        &mut self,
        host: &str,
        terminal: &TerminalId,
        size: Size,
        looking: bool,
    ) -> yori_client::Attachment {
        let client = self.client_of(host);
        let attached = self.runtime.block_on(async { tokio::time::timeout(WAIT, client.attach(terminal, size)).await });
        let attachment = attached.expect("attached in time").expect("attached");
        attachment.look(looking).expect("said where they look");
        attachment
    }
}

/// `person` asks to join `session` by a key code `inviter` (a client run
/// on `runtime`) gives for `role`, dialing where `at` says that machine
/// listens once the invite is live; both say yes. From then on their client is
/// of that machine, dialed ([`Peer::client_of`]).
fn joins(
    person: &mut Peer,
    inviter: std::sync::Arc<Client>,
    runtime: &tokio::runtime::Runtime,
    at: impl FnOnce() -> String,
    session: &yori_client::SessionId,
    role: Role,
) {
    let mut invitation = runtime
        .block_on(async {
            tokio::time::timeout(
                WAIT,
                inviter.invite(session, role, Duration::from_secs(600), yori_client::JoinFrom::Networks),
            )
            .await
        })
        .expect("invited in time")
        .expect("invited");
    let code = invitation.code().to_string();
    let at = at();
    let here = person.client();
    let name = person.name.clone();
    let joining = person
        .runtime
        .block_on(async { tokio::time::timeout(WAIT, here.join(&code, &at, Some(&name))).await })
        .expect("asked in time")
        .expect("asked");
    let asked = runtime.block_on(async { tokio::time::timeout(WAIT, invitation.next()).await });
    let Ok(Some(yori_client::InviteEvent::JoinRequest { join, .. })) = asked else {
        panic!("{name}'s host wasn't asked: {asked:?}")
    };
    invitation.confirm(join, true).unwrap();
    person
        .runtime
        .block_on(async { tokio::time::timeout(WAIT, joining.confirm(true)).await })
        .expect("joined in time")
        .expect("joined");
    person.client = None;
}

impl Smoke {
    /// A scratch home called `name`, a member of `session` on `host` (a
    /// peer) as `role`: invited by a key code, both saying yes, so a person of
    /// their own there (D26), dialing it.
    pub(super) fn add_member_of(
        &mut self,
        host: usize,
        name: &str,
        session: &yori_client::SessionId,
        role: Role,
    ) -> usize {
        let mut person = self.new_peer(name);
        let inviter = self.peers[host].client();
        let host = &self.peers[host];
        joins(&mut person, inviter, &host.runtime, || host.listening(), session, role);
        self.peers.push(person);
        self.peers.len() - 1
    }

    /// A scratch home called `name`, a member of `session` on this check's
    /// own machine as `role` (invited from its other client): another
    /// person here (D26), dialing it on loopback. Its index in `peers`, and
    /// this machine's name as they know it (for [`Peer::watch_on`]).
    pub(super) fn add_member_here(
        &mut self,
        name: &str,
        session: &yori_client::SessionId,
        role: Role,
    ) -> (usize, String) {
        let mut person = self.new_peer(name);
        let inviter = self.client();
        // A live invite has this machine listen, on loopback only.
        let env = self.env.clone();
        joins(&mut person, inviter, &self.runtime, || listening(&env, "this check's machine"), session, role);
        let machines: Value = serde_json::from_str(&person.yori(&["machines", "--json", "--no-check"])).unwrap();
        let host = machines[0]["name"].as_str().expect("the machine they joined").to_string();
        self.peers.push(person);
        (self.peers.len() - 1, host)
    }
}

/// Presence: on a scratch peer, studio, a session
/// of two terminals that this machine's window shows, and seven other
/// people, eight in all, each a key of their own: seven scratch homes,
/// each an editor of the session by a key code, dialing it. (Studio's
/// owners, Bob at its own socket and this window among them, are one
/// person, D26: you.) Zoe drives `two`.
/// A pane only you are in shows no avatars and no ring; others come: each
/// one avatar in their colour, eight people eight colours, you last, three
/// then "+N", whoever looks here at full strength and the rest at 70%;
/// the ring is the accent while you drive and Zoe's colour where she does,
/// his dot dulled in it; each avatar's tooltip says the name, the role and
/// the fingerprint's ends, "+N"'s who else; the sidebar's row draws the
/// others in their colours, three then "+N"; and a narrow bar drops the
/// avatars whole, as before. With `YORI_SMOKE_SHOTS` it keeps shots of
/// each for the owner: `smoke-presence-*.png`.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn presence() {
    // Wide enough for both bars' pills side by side.
    let mut app = Smoke::build("presence", None, (1120.0, 640.0), &[], false, false);
    let studio = app.add_peer("studio");
    // Bob's session at studio: `one`, and `two`, which Zoe drives (she
    // attached it first), Lea watching it.
    let one = app.peers[studio].start_terminal(Some(&["/bin/cat"]), false);
    let two = app.peers[studio].start_in(&one.session).terminal;
    let homes = ["ana", "kai", "mia", "noa", "raj", "zoe", "lea"];
    let at: Vec<usize> = homes.iter().map(|n| app.add_member_of(studio, n, &one.session, Role::Editor)).collect();
    let home_of = |name: &str| at[homes.iter().position(|n| *n == name).unwrap()];
    let zoe = home_of("zoe");
    let zoe_two = app.peers[zoe].watch_on("studio", &two, true);
    let lea = home_of("lea");
    let lea_two = app.peers[lea].watch_on("studio", &two, true);
    app.launch();
    app.until_ready();
    app.until_machine("studio", "direct", WAIT);

    // This window opens it: a tab with both, side by side.
    let s = app.until("studio's session listed", |s| {
        s["sidebar"]["sessions"].as_array().is_some_and(|r| r.iter().any(|r| r["id"] == one.session.as_str()))
    });
    let row = s["sidebar"]["sessions"].as_array().unwrap().iter().find(|r| r["id"] == one.session.as_str()).unwrap();
    app.click_rect(&row["rect"]);
    let one = one.terminal;
    app.until("both panes, running", |s| {
        pane_of(s, &one).is_some_and(|p| p["state"] == "running")
            && pane_of(s, &two).is_some_and(|p| p["state"] == "running")
    });
    let one_pane = pane_of(&app.state(), &one).unwrap()["id"].as_str().unwrap().to_string();
    app.input(json!([{"type": "focus", "focused": true}]));
    // Room on each bar for who drives it ("you drive · hand back", "zoe
    // drives · take") and its avatars: the sidebar as the rail, and one's divider
    // dragged left.
    app.key(crate::SIDEBAR_TOGGLE_KEY);
    app.until("the rail", |s| s["sidebar"]["rail"] == true);
    narrow(&app, &one_pane, 500.0);

    // `one` is only this window's: no avatars, no ring, as before.
    let s = app.until("one driven here, alone: no avatars and no ring", |s| {
        pane_of(s, &one).is_some_and(|p| p["driving"] == true && p["bar"]["ring"].is_null())
            && people(s, &one).is_empty()
    });
    assert_eq!(pane_of(&s, &one).unwrap()["bar"]["more"], 0);
    // `two`: Zoe drives it, and she and Lea look at it: their avatars at
    // full strength, her colour on the ring (33%) and her dot (dulled),
    // you last.
    let s = app.until("two: lea and zoe, then you, her ring and dot", |s| {
        others_then_you(s, &two, &["lea", "zoe"])
            && person(s, &two, "lea").is_some_and(|b| b["looking"] == true)
            && person(s, &two, "zoe").is_some_and(|z| z["looking"] == true)
            && pane_of(s, &two).is_some_and(|p| p["bar"]["ring"]["driver"] == true)
    });
    let lea_avatar = person(&s, &two, "lea").unwrap().clone();
    let zoe_avatar = person(&s, &two, "zoe").unwrap().clone();
    let bar_two = &pane_of(&s, &two).unwrap()["bar"];
    assert_eq!(bar_two["ring"]["colour"], zoe_avatar["colour"]);
    assert_eq!(bar_two["ring"]["alpha"], 0.33);
    assert_eq!(bar_two["driver_colour"], zoe_avatar["dulled"]);
    assert!(bar_two["driver"].as_str().is_some_and(|d| d.starts_with("zoe drives")), "{bar_two}");
    assert!(zoe_avatar["tooltip"].as_str().is_some_and(|t| t.starts_with("zoe · editor · ")), "{zoe_avatar}");
    let you = person(&s, &two, "laptop").unwrap().clone();
    assert_eq!((you["you"].clone(), you["looking"].clone()), (json!(true), json!(false)), "{you}");
    assert_eq!(lea_avatar["fingerprint"], app.peers[lea].fingerprint.as_str(), "her own key");
    assert!(lea_avatar["tooltip"].as_str().is_some_and(|t| t.starts_with("lea · editor · ")), "{lea_avatar}");

    // Five more come: kai, mia, noa and raj watch `one`, kai looking at
    // it; ana watches `two`. (Zoe looks elsewhere now.)
    zoe_two.look(false).unwrap();
    let mut watching = Vec::new();
    for (name, t, looks) in
        [("kai", &one, true), ("mia", &one, false), ("noa", &one, false), ("raj", &one, false), ("ana", &two, false)]
    {
        let i = home_of(name);
        watching.push(app.peers[i].watch_on("studio", t, looks));
    }
    let s = app.until("one: kai, mia, noa, raj, then you; two: lea, ana, zoe, then you", |s| {
        others_then_you(s, &one, &["kai", "mia", "noa", "raj"])
            && others_then_you(s, &two, &["lea", "ana", "zoe"])
            && person(s, &one, "kai").is_some_and(|k| k["looking"] == true)
            // And the session's listing has them all (its events may come
            // after the terminals' presences): the sidebar's row.
            && session_row(s, &one).is_some_and(|r| r["members"].as_array().is_some_and(|m| m.len() == 7))
    });
    let bar_one = &pane_of(&s, &one).unwrap()["bar"];
    for t in [&one, &two] {
        let dropped = &pane_of(&s, t).unwrap()["bar"]["dropped"];
        assert!(!dropped.as_array().unwrap().iter().any(|d| d == "members"), "room for the avatars: {dropped}");
    }
    // Three drawn, then "+2" (the fourth and you), whose tooltip names them.
    let drawn: Vec<bool> = people(&s, &one).iter().map(|m| m["drawn"] == true).collect();
    assert_eq!(drawn, [true, true, true, false, false]);
    assert_eq!(bar_one["more"], 2);
    assert_eq!(pane_of(&s, &two).unwrap()["bar"]["more"], 1);
    let fourth = names(&s, &one)[3].clone();
    let labels = yori_automation::state::labels(&s);
    assert!(labels.contains(&format!("and {fourth}, you").as_str()), "{labels:?}");
    assert!(labels.contains(&"and you"), "{labels:?}");
    // Strength: kai looks here, mia doesn't.
    assert_eq!(person(&s, &one, "mia").unwrap()["looking"], false);
    // You drive `one` while others watch: the accent's ring, at 40%.
    assert_eq!(bar_one["ring"]["colour"], s["theme"]["ui"]["accent"]);
    assert_eq!(bar_one["ring"]["alpha"], 0.4);
    // Eight people, eight colours, each a key of their own, and the same
    // person the same colour on both bars.
    let mut everyone: Vec<&Value> = people(&s, &one);
    everyone.extend(people(&s, &two));
    let mut colours = std::collections::BTreeMap::new();
    for m in &everyone {
        let earlier = colours.insert(m["name"].as_str().unwrap().to_string(), m["colour"].clone());
        assert!(earlier.is_none_or(|c| c == m["colour"]), "{} in two colours", m["name"]);
    }
    assert_eq!(colours.len(), 8, "{colours:?}");
    let distinct: std::collections::BTreeSet<String> = colours.values().map(|c| c.to_string()).collect();
    assert_eq!(distinct.len(), 8, "eight people, eight colours: {colours:?}");
    assert!(colours.values().all(|c| *c != s["theme"]["ui"]["accent"]), "never the accent");
    // Their tooltips: name, role, fingerprint's ends.
    let kai = person(&s, &one, "kai").unwrap();
    let kai_fp = app.peers[home_of("kai")].fingerprint.clone();
    assert_eq!(kai["tooltip"], format!("kai · editor · {}…{}", &kai_fp[..4], &kai_fp[12..]));
    assert_eq!(kai["initial"], "K");
    // The sidebar's row: the others in their colours, three then "+N".
    let row = session_row(&s, &one).unwrap();
    let row_names: Vec<&str> = row["members"].as_array().unwrap().iter().map(|m| m["name"].as_str().unwrap()).collect();
    assert_eq!(row_names.len(), 7, "{row_names:?}");
    assert!(!row_names.contains(&"laptop"), "you aren't on the row: {row_names:?}");
    assert_eq!(row["more"], 4);
    for m in row["members"].as_array().unwrap() {
        assert_eq!(m["colour"], colours[m["name"].as_str().unwrap()], "{m}");
    }
    app.keep_task_shot_away("smoke", "everyone");
    person_card(&app, &one, &fourth);
    // The sidebar's row, the sidebar shown again.
    app.key(crate::SIDEBAR_TOGGLE_KEY);
    app.until("the sidebar", |s| s["sidebar"]["rail"] == false);
    app.keep_task_shot_away("smoke", "sidebar");
    // With shots asked for, the same in Yori Light, its initials dark, then
    // back to Yori Dark.
    if std::env::var_os("YORI_SMOKE_SHOTS").is_some() {
        let r = app.try_run("theme.switch", &["light"]);
        assert_eq!(r["ok"], true, "{r}");
        app.until("Yori Light", |s| s["theme"]["name"] == "Yori Light");
        app.keep_task_shot_away("smoke", "light-sidebar");
        app.key(crate::SIDEBAR_TOGGLE_KEY);
        app.until("the rail", |s| s["sidebar"]["rail"] == true);
        app.keep_task_shot_away("smoke", "light-everyone");
        let r = app.try_run("theme.switch", &["dark"]);
        assert_eq!(r["ok"], true, "{r}");
        app.until("Yori Dark", |s| s["theme"]["name"] == "Yori Dark");
    } else {
        app.key(crate::SIDEBAR_TOGGLE_KEY);
        app.until("the rail", |s| s["sidebar"]["rail"] == true);
    }

    // Kai looks away (another pane of his): dimmed; mia looks: full.
    let (kai_at, mia_at) = (0, 1);
    watching[kai_at].look(false).unwrap();
    watching[mia_at].look(true).unwrap();
    app.until("kai away from one, mia looking at it", |s| {
        person(s, &one, "kai").is_some_and(|k| k["looking"] == false)
            && person(s, &one, "mia").is_some_and(|m| m["looking"] == true)
    });
    // Mia and noa leave `one`: raj and you are drawn (all eight colours
    // seen across the two shots).
    let noa = watching.remove(2);
    let mia = watching.remove(mia_at);
    drop((noa, mia));
    app.until("one: kai, raj, you", |s| others_then_you(s, &one, &["kai", "raj"]));
    app.keep_task_shot_away("smoke", "strength-and-the-rest");

    // A tooltip: kai's, hovered.
    let s = app.state();
    let tip = s["buttons"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["label"].as_str().is_some_and(|l| l.starts_with("kai · ")))
        .cloned()
        .expect("kai's avatar is something to hover");
    let r = rect(&tip["rect"]);
    app.input(json!([{"type": "pointer", "action": "move", "x": r.0 + r.2 / 2.0, "y": r.1 + r.3 / 2.0}]));
    app.until("kai's tooltip", |s| s["hover"].as_str().is_some_and(|h| h.starts_with("kai · editor · ")));
    app.keep_task_shot("smoke", "tooltip");

    // A narrow bar drops the avatars whole, in the bar's drop order, as before.
    for want in [300.0, 270.0, 240.0, 210.0] {
        narrow(&app, &one_pane, want);
    }
    let s = app.until("the narrow bar left the avatars out", |s| {
        pane(s, &one_pane)
            .is_some_and(|p| p["bar"]["dropped"].as_array().is_some_and(|d| d.iter().any(|d| d == "members")))
    });
    let dropped: Vec<&str> =
        pane(&s, &one_pane).unwrap()["bar"]["dropped"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    let at = |p: &str| dropped.iter().position(|d| *d == p);
    assert!(at("folder").is_none_or(|f| f < at("members").unwrap()), "{dropped:?}");
    assert!(
        !s["buttons"].as_array().unwrap().iter().any(|b| b["label"].as_str().is_some_and(|l| l.starts_with("raj · ")))
    );
    app.keep_task_shot_away("smoke", "narrow");
    drop(watching);
    drop(lea_two);
    drop(zoe_two);
}

/// The pane `id` made `width` wide by its divider (on its right) dragged,
/// past the double-click time since any drag before.
fn narrow(app: &Smoke, id: &str, width: f64) {
    std::thread::sleep(yori_proto::timers::get().double_click + Duration::from_millis(50));
    let s = app.state();
    let a = rect(&pane(&s, id).unwrap()["rect"]);
    let (gap, y) = (a.0 + a.2 + 3.0, a.1 + a.3 / 2.0);
    let to = a.0 + width + 3.0;
    app.input(json!([
        {"type": "pointer", "action": "down", "x": gap, "y": y},
        {"type": "pointer", "action": "move", "x": to, "y": y},
        {"type": "pointer", "action": "up", "x": to, "y": y},
    ]));
}

/// The sidebar's row of the session `t` is in.
fn session_row<'a>(s: &'a Value, t: &TerminalId) -> Option<&'a Value> {
    let session = one_session(s, t);
    s["sidebar"]["sessions"].as_array()?.iter().find(|r| r["id"] == session)
}

/// The session `t` is in, as the window lists it.
fn one_session(s: &Value, t: &TerminalId) -> Value {
    pane_of(s, t).map(|p| p["session"].clone()).unwrap_or(Value::Null)
}

impl Smoke {
    /// [`Smoke::keep_task_shot`], the pointer moved away first so no
    /// tooltip is in it.
    pub(super) fn keep_task_shot_away(&self, topic: &str, label: &str) {
        if std::env::var_os("YORI_SMOKE_SHOTS").is_none() {
            return;
        }
        let s = self.state();
        let (w, h) = (s["window"]["width"].as_f64().unwrap(), s["window"]["height"].as_f64().unwrap());
        self.input(json!([{"type": "pointer", "action": "move", "x": w - 4.0, "y": h - 4.0}]));
        std::thread::sleep(Duration::from_millis(100));
        self.keep_task_shot(topic, label);
    }
}

/// The rows of the pane that shows `t`, as its screen has them.
fn rows_of(s: &Value, t: &TerminalId) -> Vec<String> {
    pane_of(s, t)
        .and_then(|p| p["rows"].as_array())
        .map(|r| r.iter().filter_map(|r| r.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

/// The note shown on the pane of `t` now, and whether in the needs-you colour.
fn announced(s: &Value, t: &TerminalId) -> Option<(String, bool)> {
    let a = &pane_of(s, t)?["announced"];
    Some((a["text"].as_str()?.to_string(), a["needs_you"] == true))
}

/// The words of who drives on the bar of the pane of `t`, as drawn.
fn drawn_bar(s: &Value, t: &TerminalId) -> String {
    pane_of(s, t).and_then(|p| p["bar"]["drawn_driver"].as_str()).unwrap_or("").to_string()
}

/// The note of the pane of `t`, as drawn, its lines joined by a space.
fn drawn_note(s: &Value, t: &TerminalId) -> String {
    let lines = pane_of(s, t).and_then(|p| p["announced"]["drawn"].as_array().cloned()).unwrap_or_default();
    lines.iter().filter_map(|l| l.as_str()).collect::<Vec<_>>().join(" ")
}

/// Wait until `attachment` hears an event `want` picks, at most `WAIT`.
pub(super) fn hears(peer: &Peer, attachment: &mut yori_client::Attachment, what: &str, want: impl Fn(&Event) -> bool) {
    let found = peer.runtime.block_on(async {
        tokio::time::timeout(WAIT, async {
            while let Some(e) = attachment.next().await {
                if want(&e) {
                    return true;
                }
            }
            false
        })
        .await
    });
    assert_eq!(found, Ok(true), "{} never heard {what}", peer.name);
}

impl Peer {
    /// Start `command` in a new session there, as Bob; it and its session.
    pub(super) fn start_command(&mut self, command: &[&str]) -> yori_client::Started {
        self.start_terminal(Some(command), false)
    }
}

/// The hand-off (D26), on a scratch peer,
/// studio, whose session `api` this window drives (a device of studio's:
/// its owner), its program `cat -v` with the terminal's echo off, so every
/// key it is sent is on its screen. Kai and Mia are editors of `api` by
/// key codes. Kai asks: the card at the pane's bottom right, his name and
/// fingerprint's ends, no key taken from the program (Escape and Enter
/// reach it); Mia asks too: "and 1 other"; "Not now" to Kai: Mia's card;
/// ⌘Y hands over to her: her keys reach it, this window's go nowhere,
/// said in the needs-you colour; ⌘J takes it back at once; a pane not
/// shown that someone asks about: its tab's label shows them, the footer
/// says so; Mia hands back to nobody: "nobody drives api/1 now", "nobody
/// drives · type to drive", and this window's next key takes it and is
/// sent. Then this window as the asker, an editor of `pair` on kai-box
/// (its asks ending unanswered after 6 s): "asked bob · cancel", Bob's
/// "Not now", unanswered, handed control, and Bob, kai-box's owner,
/// taking. With `YORI_SMOKE_SHOTS`, `smoke-handoff-*.png` for the owner.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn handoff() {
    // Wide enough for "mia drives · Ctrl+Shift+J take" whole on a bar of
    // pills beside the other pane.
    let mut app = Smoke::build("handoff", None, (1100.0, 640.0), &[], false, false);
    let studio = app.add_peer("studio");
    let api = app.peers[studio].start_command(&["/bin/sh", "-c", "stty -echo -icanon; exec cat -v"]);
    let api_two = app.peers[studio].start_in(&api.session).terminal;
    let kai = app.add_member_of(studio, "kai", &api.session, Role::Editor);
    let mia = app.add_member_of(studio, "mia", &api.session, Role::Editor);
    app.launch();
    app.until_ready();
    app.until_machine("studio", "direct", WAIT);
    let s = app.until("api listed", |s| {
        s["sidebar"]["sessions"].as_array().is_some_and(|r| r.iter().any(|r| r["id"] == api.session.as_str()))
    });
    let row = s["sidebar"]["sessions"].as_array().unwrap().iter().find(|r| r["id"] == api.session.as_str()).unwrap();
    app.click_rect(&row["rect"]);
    let t = api.terminal;
    app.until("api's panes, this window driving api/1", |s| {
        pane_of(s, &t).is_some_and(|p| p["state"] == "running" && p["driving"] == true)
            && pane_of(s, &api_two).is_some_and(|p| p["state"] == "running")
    });
    let t_pane = pane_of(&app.state(), &t).unwrap()["id"].as_str().unwrap().to_string();
    app.click_rect(&pane(&app.state(), &t_pane).unwrap()["terminal_rect"]);
    app.input(json!([{"type": "focus", "focused": true}]));

    // Kai asks: the card, at the bottom right of the pane, over the terminal.
    let mut at_kai = app.peers[kai].watch_on("studio", &t, true);
    let mut at_mia = app.peers[mia].watch_on("studio", &t, false);
    app.until("you drive with others here, its link drawn whole", |s| {
        pane_of(s, &t).is_some_and(|p| p["bar"]["driver"] == "you drive · hand back")
            && drawn_bar(s, &t).ends_with(" · hand back")
    });
    at_kai.take().unwrap();
    let s = app.until("kai's card", |s| pane_of(s, &t).is_some_and(|p| p["card"]["asker"] == "kai"));
    let card = &pane_of(&s, &t).unwrap()["card"];
    let kai_fp = &app.peers[kai].fingerprint;
    assert_eq!(card["fingerprint"], format!("{}…{}", &kai_fp[..4], &kai_fp[12..]), "{card}");
    assert_eq!(card["others"], json!([]));
    for label in ["Hand over", "Not now"] {
        assert!(
            yori_automation::state::labels(&s).iter().any(|l| l.starts_with(label)),
            "the card has {label:?}: {:?}",
            yori_automation::state::labels(&s)
        );
    }
    app.keep_task_shot_away("smoke", "card");
    // It takes no key from the program: Escape and Enter reach it.
    app.key("Escape");
    app.key("Enter");
    app.type_text("after-the-keys");
    let s = app.until("Escape and Enter reached cat", |s| {
        rows_of(s, &t).iter().any(|r| r.contains("^[")) && rows_of(s, &t).iter().any(|r| r.contains("after-the-keys"))
    });
    assert!(pane_of(&s, &t).unwrap()["card"]["asker"] == "kai", "the card is still there");

    // Mia asks too: one card, Kai's, "and 1 other".
    at_mia.take().unwrap();
    app.until("kai's card, and mia", |s| pane_of(s, &t).is_some_and(|p| p["card"]["others"] == json!(["mia"])));
    app.keep_task_shot_away("smoke", "several-askers");
    // Not now to Kai: he is told, and Mia's card shows.
    let s = app.state();
    let not_now = s["buttons"].as_array().unwrap().iter().find(|b| b["label"] == "Not now").cloned().unwrap();
    app.click_rect(&not_now["rect"]);
    hears(&app.peers[kai], &mut at_kai, "his ask turned down", |e| {
        matches!(e, Event::AskEnded(yori_client::AskEnd::TurnedDown { .. }))
    });
    app.until("mia's card", |s| pane_of(s, &t).is_some_and(|p| p["card"]["asker"] == "mia"));

    // ⌘Y hands over to Mia: her keys reach it; this window's go nowhere,
    // said in the needs-you colour.
    app.key("cmd-y");
    hears(&app.peers[mia], &mut at_mia, "she drives", |e| matches!(e, Event::Driver(Some(m)) if m.is_you));
    app.until("mia drives: no card, her name with take", |s| {
        pane_of(s, &t)
            .is_some_and(|p| p["driving"] == false && p["card"].is_null() && p["bar"]["driver"] == "mia drives · take")
    });
    at_mia.input(b"from-mia".to_vec()).unwrap();
    app.until("mia's keys on the screen", |s| rows_of(s, &t).iter().any(|r| r.contains("from-mia")));
    app.type_text("nope");
    // In this pane, about 410 px, neither the bar nor the note cuts the
    // action.
    let s = app.until("this window's keys go nowhere, said in the needs-you colour, the action whole", |s| {
        announced(s, &t).is_some_and(|(text, needs_you)| needs_you && text.contains("your keys go nowhere"))
            && pane_of(s, &t).is_some_and(|p| p["bar"]["needs_you"] == true)
            && drawn_bar(s, &t).starts_with("mia drives")
            && drawn_bar(s, &t).ends_with(" take")
            && drawn_note(s, &t).starts_with("mia drives")
            && drawn_note(s, &t).ends_with(" take")
    });
    assert!(!rows_of(&s, &t).iter().any(|r| r.contains("nope")), "{:?}", rows_of(&s, &t));
    app.keep_task_shot_away("smoke", "keys-go-nowhere");

    // ⌘J takes it back at once (an owner takes).
    app.key("cmd-j");
    app.until("this window drives again", |s| pane_of(s, &t).is_some_and(|p| p["driving"] == true));
    hears(&app.peers[mia], &mut at_mia, "control taken", |e| matches!(e, Event::Driver(Some(m)) if !m.is_you));

    // An ask on a pane not shown: its tab shows the asker, the footer says so.
    app.run("tab.new");
    app.until("a new tab shown", |s| pane_of(s, &t).is_some_and(|p| p["shown"] == false));
    std::thread::sleep(Duration::from_millis(10_500)); // Kai's 10 s after "Not now"
    at_kai.take().unwrap();
    let s = app.until("the tab's label shows kai, the footer says so, the pane's name whole", |s| {
        s["tabs"].as_array().is_some_and(|t| t.iter().any(|t| t["asker"] == "kai"))
            && s["message"].as_str().is_some_and(|m| m.starts_with("kai asks to drive "))
            && s["footer_drawn"].as_str().is_some_and(|f| f.starts_with("kai asks") && f.ends_with("/1"))
    });
    assert!(s["message"].as_str().unwrap().ends_with("/1"), "{}", s["message"]);
    app.keep_task_shot_away("smoke", "not-shown");
    app.key("cmd-w");
    app.until("api shown again", |s| pane_of(s, &t).is_some_and(|p| p["shown"] == true));

    // Hand over to Kai from Jump anywhere; his window then closes
    // (handing back would give it back to this window, who drove
    // before): nobody drives, said, and this window's next key
    // takes it and is sent.
    app.hand_over("kai");
    hears(&app.peers[kai], &mut at_kai, "he drives", |e| matches!(e, Event::Driver(Some(m)) if m.is_you));
    drop(at_kai);
    app.until("nobody drives, said, its words and the pane's name whole", |s| {
        pane_of(s, &t).is_some_and(|p| p["bar"]["driver"] == "nobody drives · type to drive")
            && announced(s, &t).is_some_and(|(text, _)| text.starts_with("nobody drives ") && text.ends_with(" now"))
            && drawn_bar(s, &t).ends_with(" · type to drive")
            && drawn_note(s, &t).ends_with("/1 now")
    });
    app.keep_task_shot_away("smoke", "nobody-drives");
    app.type_text("taken-by-a-key");
    app.until("the key took it and was sent", |s| {
        pane_of(s, &t).is_some_and(|p| p["driving"] == true)
            && rows_of(s, &t).iter().any(|r| r.contains("taken-by-a-key"))
    });

    // A narrower pane, 230 px: the bar
    // still ends with its link, and a note with its action, said shorter
    // or on two lines, never cut there.
    narrow(&app, &t_pane, 230.0);
    app.until("230 px: you drive · hand back, its link whole", |s| {
        pane(s, &t_pane).is_some_and(|p| p["rect"]["width"].as_f64().is_some_and(|w| w < 260.0))
            && drawn_bar(s, &t).ends_with(" · hand back")
    });
    app.hand_over("mia");
    hears(&app.peers[mia], &mut at_mia, "she drives", |e| matches!(e, Event::Driver(Some(m)) if m.is_you));
    app.until("230 px: mia drives · take", |s| drawn_bar(s, &t).ends_with(" take"));
    app.type_text("q");
    let s = app.until("230 px: keys go nowhere, the action whole on bar and note", |s| {
        announced(s, &t).is_some_and(|(_, needs_you)| needs_you)
            && drawn_bar(s, &t).ends_with(" take")
            && drawn_note(s, &t).ends_with(" take")
    });
    let note = pane_of(&s, &t).unwrap()["announced"]["drawn"].clone();
    assert!(note.as_array().is_some_and(|l| l.iter().all(|l| !l.as_str().unwrap_or("").ends_with('…'))), "{note}");
    app.keep_task_shot_away("smoke", "narrow");
    app.key("cmd-j");
    app.until("this window drives again", |s| pane_of(s, &t).is_some_and(|p| p["driving"] == true));
    drop(at_mia);

    // This window as the asker: an editor of `pair` on kai-box, whose asks
    // end unanswered after the short timers' wait, Bob (kai-box's own
    // socket) driving it.
    let mut kai_box = app.new_peer("kai-box");
    let pair = kai_box.start_command(&["/bin/sh", "-c", "stty -echo -icanon; exec cat -v"]);
    let mut at_bob = kai_box.watch(&pair.terminal);
    let bob = kai_box.client();
    let mut invitation = kai_box
        .runtime
        .block_on(async {
            tokio::time::timeout(
                WAIT,
                bob.invite(&pair.session, Role::Editor, Duration::from_secs(600), yori_client::JoinFrom::Networks),
            )
            .await
        })
        .unwrap()
        .unwrap();
    let code = invitation.code().to_string();
    let at = kai_box.listening();
    let here = app.client();
    let joining = app
        .runtime
        .block_on(async { tokio::time::timeout(WAIT, here.join(&code, &at, Some("laptop"))).await })
        .unwrap()
        .unwrap();
    let asked = kai_box.runtime.block_on(async { tokio::time::timeout(WAIT, invitation.next()).await }).unwrap();
    let Some(yori_client::InviteEvent::JoinRequest { join, .. }) = asked else { panic!("bob wasn't asked: {asked:?}") };
    invitation.confirm(join, true).unwrap();
    app.runtime.block_on(async { tokio::time::timeout(WAIT, joining.confirm(true)).await }).unwrap().unwrap();
    app.peers.push(kai_box);
    let kai_box = app.peers.len() - 1;
    let shared = |s: &Value| -> Option<Value> {
        s["sidebar"]["shared"].as_array()?.iter().find(|r| r["id"] == pair.session.as_str()).cloned()
    };
    app.until("kai-box's session shared with you", |s| shared(s).is_some());
    let p = pair.terminal;
    // Its row may still move as the sidebar takes it in: found once it is
    // in the same place in two looks in a row with every frame asked for
    // drawn, just before each click, and clicked again (read afresh) until
    // a pane shows it, at most 3 times, each given as long as any condition.
    for _ in 0..3 {
        let (mut rect, started) = (Value::Null, Instant::now());
        loop {
            let s = app.state();
            let now = shared(&s).expect("still shared")["rect"].clone();
            if now == rect && s["perf"]["frame_wanted"] == false {
                break;
            }
            rect = now;
            assert!(started.elapsed() < WAIT, "the shared session's row kept moving: {rect}");
            std::thread::sleep(Duration::from_millis(25));
        }
        app.click_rect(&rect);
        let started = Instant::now();
        while started.elapsed() < WAIT && pane_of(&app.state(), &p).is_none() {
            std::thread::sleep(Duration::from_millis(50));
        }
        if pane_of(&app.state(), &p).is_some() {
            break;
        }
    }
    let s = app.until("pair's pane: bob drives · ask", |s| {
        pane_of(s, &p).is_some_and(|x| x["state"] == "running" && x["bar"]["driver"] == "bob drives · ask")
    });
    app.click_rect(&pane_of(&s, &p).unwrap()["terminal_rect"]);
    // A key goes nowhere, said; then "ask" (the bar's link) asks.
    app.type_text("x");
    app.until("keys go nowhere · ask", |s| {
        announced(s, &p)
            .is_some_and(|(text, needs_you)| needs_you && text.starts_with("bob drives: your keys go nowhere"))
    });
    let s = app.state();
    let ask = s["buttons"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["label"].as_str().is_some_and(|l| l.starts_with("Ask to drive")));
    app.click_rect(&ask.expect("the bar's ask").clone()["rect"]);
    app.until("asked bob · cancel", |s| pane_of(s, &p).is_some_and(|x| x["bar"]["driver"] == "asked bob · cancel"));
    app.keep_task_shot_away("smoke", "asking");
    // Bob says not now: said; asked again within 10 s: refused, saying when.
    let me = app.peers[kai_box].runtime.block_on(async {
        tokio::time::timeout(WAIT, async {
            while let Some(e) = at_bob.next().await {
                if let Event::ControlRequested(m) = e {
                    return Some(m.id);
                }
            }
            None
        })
        .await
    });
    let me = me.ok().flatten().expect("bob was asked");
    at_bob.not_now(me).unwrap();
    app.until("bob said not now", |s| announced(s, &p).is_some_and(|(text, _)| text == "bob said not now"));
    app.keep_task_shot_away("smoke", "not-now");
    app.run("drive.take-or-hand-back");
    app.until("asked again: refused, saying when", |s| {
        pane_of(s, &p)
            .is_some_and(|x| x["error"].as_str().is_some_and(|e| e.starts_with("bob said not now: ask again in ")))
    });
    // After the "Not now" wait, asked again and left unanswered: after the
    // ask's wait, said.
    let timers = yori_proto::timers::get();
    std::thread::sleep(timers.not_now_wait + Duration::from_millis(500));
    app.run("drive.take-or-hand-back");
    app.until("asked again", |s| pane_of(s, &p).is_some_and(|x| x["asking"] == true));
    app.until_within(timers.ask_wait + Duration::from_secs(9), "bob didn't answer", |s| {
        announced(s, &p).is_some_and(|(text, _)| text == "bob didn't answer")
    });
    app.keep_task_shot_away("smoke", "unanswered");
    // Bob hands over, then takes it back (an owner takes): each said.
    at_bob.give(me).unwrap();
    app.until("bob handed you control", |s| {
        announced(s, &p).is_some_and(|(text, _)| text == "bob handed you control: your keys go here")
            && pane_of(s, &p).is_some_and(|x| x["driving"] == true)
    });
    app.keep_task_shot_away("smoke", "handed-you-control");
    at_bob.take().unwrap();
    app.until("bob took control", |s| {
        announced(s, &p).is_some_and(|(text, _)| text == "bob took control")
            && pane_of(s, &p).is_some_and(|x| x["driving"] == false)
    });
    app.keep_task_shot_away("smoke", "taken");
    drop(at_bob);
}

/// The Share dialog as `state` has it (null while it's closed).
fn dialog(s: &Value) -> &Value {
    &s["share"]
}

/// The row of People with access called `name`.
fn with_access<'a>(s: &'a Value, name: &str) -> Option<&'a Value> {
    dialog(s)["people"].as_array()?.iter().find(|p| p["name"] == name)
}

/// The live invites `peer`'s daemon lists, as `yori invite ls --json` does.
fn live_invites(peer: &Peer) -> Vec<Value> {
    serde_json::from_str::<Value>(&peer.yori(&["invite", "ls", "--json"]))
        .unwrap()
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// `who`'s role in session `session` as `peer`'s trust store keeps it.
fn trusted_role(peer: &Peer, who: &str, session: &yori_client::SessionId) -> Option<String> {
    let trust: Value = serde_json::from_str(&peer.yori(&["trust", "ls", "--json"])).unwrap();
    let m = trust["members"].as_array()?.iter().find(|m| m["name"] == who)?;
    let s = m["sessions"].as_array()?.iter().find(|s| s["session"] == session.as_str())?;
    s["role"].as_str().map(str::to_string)
}

impl Smoke {
    /// Wait until the button labelled `label` is there and wholly in view
    /// (the Share dialog scrolled to it with the wheel, as a person
    /// would), then click it.
    pub(super) fn scroll_to_and_click(&self, label: &str) {
        let b = self.scroll_into_view(label);
        self.click_rect(&b["rect"]);
    }

    /// Scroll the button labelled `label` wholly into view (the Share
    /// dialog's wheel); the button.
    pub(super) fn scroll_into_view(&self, label: &str) -> Value {
        let started = Instant::now();
        loop {
            let s = self.state();
            if let Some(b) = yori_automation::state::button(&s, label) {
                let (x, y, w, h) = rect(&b["rect"]);
                if h >= 20.0 {
                    return b.clone();
                }
                let rows = if y < 100.0 { -3 } else { 3 };
                self.input(json!([{"type": "scroll", "x": x + w / 2.0, "y": if rows > 0 { y - 8.0 } else { y + 8.0 }, "rows": rows}]));
            }
            assert!(started.elapsed() < WAIT, "no {label:?} came into view: {:?}", yori_automation::state::labels(&s));
            std::thread::sleep(Duration::from_millis(40));
        }
    }

    /// A shot in Yori Dark (`smoke-share-<label>.png`), and with `light`
    /// one in Yori Light too (`-light-<label>`), back in Dark after.
    fn keep_share_shots(&self, label: &str, light: bool) {
        if std::env::var_os("YORI_SMOKE_SHOTS").is_none() {
            return;
        }
        self.keep_task_shot_away("smoke", label);
        if light {
            let r = self.try_run("theme.switch", &["light"]);
            assert_eq!(r["ok"], true, "{r}");
            self.until("Yori Light", |s| s["theme"]["name"] == "Yori Light");
            self.keep_task_shot_away("smoke", &format!("light-{label}"));
            let r = self.try_run("theme.switch", &["dark"]);
            assert_eq!(r["ok"], true, "{r}");
            self.until("Yori Dark", |s| s["theme"]["name"] == "Yori Dark");
        }
    }
}

/// The Share dialog. On this machine: ⌘S
/// opens it for the focused pane's session, nobody else with access, and
/// a key code there names this machine; Revoke takes it away. On a
/// scratch peer, studio, this home an owner of it: the pane bar's invite
/// button opens it, and nothing is made until "Make key code" (studio
/// lists no invite); a changed choice takes the code away; Copy puts the
/// whole line on the clipboard (this check's own display's), and says
/// "Copied" only then; Mia, at a machine of her own, joins with it: the
/// question shows the six digits her screen shows, is refused, then
/// asked again and let in, and the list gains her. Kai, an editor, is
/// lowered to "Watch only" (studio's trust store says so) and removed,
/// asked first. A session shared with this home (kai-box's): no invite
/// button, and ⌘S says only an owner of kai-box shares it. Studio stopped
/// (SIGSTOP) until it isn't answering: the dialog says so and makes
/// nothing. No key code is in a log, or in any file of the app's. With
/// `YORI_SMOKE_SHOTS` it keeps the screens with no board:
/// `smoke-share-*.png`, two in Yori Light too.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn share() {
    let mut app = Smoke::unlaunched("share");
    let studio = app.add_peer("studio");
    let api = app.peers[studio].start_command(&["/bin/cat"]);
    let kai = app.add_member_of(studio, "kai", &api.session, Role::Editor);
    let _at_kai = app.peers[kai].watch_on("studio", &api.terminal, false);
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
    let (kai_box_code, kai_box_at) = (invitation.code().to_string(), kai_box.listening());
    let here = app.client();
    let joining = app
        .runtime
        .block_on(async { tokio::time::timeout(WAIT, here.join(&kai_box_code, &kai_box_at, None)).await })
        .expect("asked in time")
        .expect("asked");
    let asked = kai_box.runtime.block_on(async { tokio::time::timeout(WAIT, invitation.next()).await });
    let Ok(Some(yori_client::InviteEvent::JoinRequest { join, .. })) = asked else { panic!("kai-box wasn't asked") };
    invitation.confirm(join, true).unwrap();
    app.runtime
        .block_on(async { tokio::time::timeout(WAIT, joining.confirm(true)).await })
        .expect("joined in time")
        .expect("joined");
    app.peers.push(kai_box);
    let kai_box = app.peers.len() - 1;
    let mut mia = app.new_peer("mia");
    app.launch();
    app.until_ready();
    app.until_machine("studio", "direct", WAIT);
    app.input(json!([{"type": "focus", "focused": true}]));
    let mut codes: Vec<String> = Vec::new();

    // This machine's own session (the first launch's): ⌘S, nobody else
    // with access yet, and a code there names this machine.
    app.until("this machine's terminal running", |s| {
        s["panes"].as_array().is_some_and(|p| p.iter().any(|p| p["state"] == "running"))
    });
    app.key("cmd-s");
    let s = app.until("the Share dialog of this machine's session, read", |s| {
        dialog(s)["read"] == true && dialog(s)["machine"] == s["sidebar"]["machines"][0]["id"]
    });
    let d = dialog(&s);
    assert!(d["code"].is_null() && d["they_can"] == "viewer" && d["works_for"] == 600, "{d}");
    let names: Vec<&str> = d["people"].as_array().unwrap().iter().filter_map(|p| p["name"].as_str()).collect();
    assert_eq!(names, ["You"], "{d}");
    assert_eq!(d["people"][0]["sub"], "owner · this machine");
    app.keep_share_shots("nobody", false);
    app.click_button("Make key code");
    let s = app.until("a key code for this machine's session", |s| dialog(s)["code"].is_object());
    let line = dialog(&s)["code"]["line"].as_str().unwrap().to_string();
    let here_name = s["sidebar"]["machine"]["name"].as_str().unwrap().to_string();
    assert!(line.ends_with(&format!(" --at {here_name}")), "{line}");
    codes.push(dialog(&s)["code"]["code"].as_str().unwrap().to_string());
    app.scroll_to_and_click("Revoke key code");
    app.until("the code revoked: none shown, none listed", |s| {
        dialog(s)["code"].is_null()
            && dialog(s)["people"].as_array().is_some_and(|p| !p.iter().any(|p| p["kind"] == "invite"))
    });
    app.key("Escape");
    app.until("the dialog closed", |s| dialog(s).is_null());

    // Studio's session, from the pane bar's invite button.
    let s = app.until("api listed", |s| {
        s["sidebar"]["sessions"].as_array().is_some_and(|r| r.iter().any(|r| r["id"] == api.session.as_str()))
    });
    let row = s["sidebar"]["sessions"].as_array().unwrap().iter().find(|r| r["id"] == api.session.as_str()).unwrap();
    let session_name = row["name"].as_str().unwrap().to_string();
    app.click_rect(&row["rect"]);
    let t = api.terminal.clone();
    app.until("api's pane, its invite button drawn", |s| {
        pane_of(s, &t).is_some_and(|p| p["state"] == "running" && p["bar"]["invite"] == true)
    });
    app.click_button("Invite people");
    let s = app.until("the dialog of api on studio, read", |s| {
        dialog(s)["session"] == api.session.as_str() && dialog(s)["read"] == true
    });
    assert_eq!(dialog(&s)["machine_name"], "studio");
    assert!(live_invites(&app.peers[studio]).is_empty(), "opening it makes nothing");
    let kai_row = with_access(&s, "kai").expect("kai has access");
    assert_eq!((kai_row["role"].as_str(), kai_row["kind"].as_str()), (Some("editor"), Some("member")), "{kai_row}");
    assert!(kai_row["doing"].as_str().unwrap().starts_with("here"), "{kai_row}");

    // A code: made only now, studio's, an editor's for 10 minutes.
    app.click_button("Watch and drive when handed control");
    app.until("they can drive", |s| dialog(s)["they_can"] == "editor");
    assert!(live_invites(&app.peers[studio]).is_empty(), "a choice makes nothing");
    app.click_button("Make key code");
    let s = app.until("a key code", |s| dialog(s)["code"].is_object());
    let listed = live_invites(&app.peers[studio]);
    assert_eq!((listed.len(), listed[0]["role"].as_str()), (1, Some("editor")), "{listed:?}");
    let studio_at = app.peers[studio].listening();
    let line = dialog(&s)["code"]["line"].as_str().unwrap().to_string();
    let code = dialog(&s)["code"]["code"].as_str().unwrap().to_string();
    assert_eq!(line, format!("yori join {code} --at {studio_at}"), "studio as this home dials it");
    codes.push(code);
    // Copy: the whole line on the clipboard, then "Copied".
    app.click_button("Copy");
    app.until("Copied", |s| dialog(s)["copied"] == true);
    #[cfg(all(unix, not(target_os = "macos")))]
    assert_eq!(clipboard_text(&app), line, "the clipboard holds the line");
    app.keep_share_shots("code", true);

    // A choice changed takes it away; made again, for an hour.
    app.click_button("1 hour");
    app.until("the code taken away", |s| dialog(s)["code"].is_null() && dialog(s)["works_for"] == 3600);
    wait_until(WAIT, "studio to stop listing the code taken away", || {
        let live = live_invites(&app.peers[studio]);
        if live.is_empty() { Ok(()) } else { Err(live) }
    });
    app.click_button("Make key code");
    let s = app.until("another key code", |s| dialog(s)["code"].is_object());
    let code = dialog(&s)["code"]["code"].as_str().unwrap().to_string();
    codes.push(code.clone());

    // Mia joins with it: asked in the dialog with her digits; refused.
    let mia_here = mia.client();
    let joining = mia
        .runtime
        .block_on(async { tokio::time::timeout(WAIT, mia_here.join(&code, &studio_at, Some("mia"))).await })
        .expect("asked in time")
        .expect("asked");
    let digits = joining.code().to_string();
    // A key typed before the question answers nothing.
    app.key("Enter");
    let s = app.until("mia asked about", |s| dialog(s)["question"]["name"] == "mia");
    // Its buttons take no click for a moment after it shows.
    assert!(yori_automation::state::button(&s, "Let in").is_none() || dialog(&s)["question"]["answerable"] == true);
    app.until("its buttons take a click", |s| dialog(s)["question"]["answerable"] == true);
    let q = &dialog(&s)["question"];
    assert_eq!(q["digits"], format!("{} · {}", &digits[..3], &digits[3..]), "{q}");
    let mia_fp = &mia.fingerprint;
    let ends = format!("{}…{}", &mia_fp[..4], &mia_fp[12..]);
    assert_eq!(
        q["text"],
        format!(
            "mia ({ends}) wants to join {session_name} as an editor. Does their screen show {}?",
            q["digits"].as_str().unwrap()
        ),
    );
    app.key("Enter");
    app.key("y");
    // The socket's requests run in order on the window's loop: this state
    // is after both keys.
    assert_eq!(dialog(&app.state())["question"]["name"], "mia", "keys answer nothing");
    app.keep_share_shots("join", true);
    app.click_button("Refuse");
    let refused = mia.runtime.block_on(async { tokio::time::timeout(WAIT, joining.confirm(true)).await });
    assert!(matches!(refused, Ok(Err(_))), "mia wasn't let in: {refused:?}");
    app.until("said she wasn't let in", |s| {
        dialog(s)["said"].as_str().is_some_and(|t| t.starts_with("mia wasn't let in"))
    });
    assert!(trusted_role(&app.peers[studio], "mia", &api.session).is_none(), "nothing recorded");

    // Asked again, and let in: the list gains her.
    let joining = mia
        .runtime
        .block_on(async { tokio::time::timeout(WAIT, mia_here.join(&code, &studio_at, Some("mia"))).await })
        .expect("asked in time")
        .expect("asked");
    app.until("mia asked about again, its buttons taking a click", |s| {
        dialog(s)["question"]["name"] == "mia" && dialog(s)["question"]["answerable"] == true
    });
    app.click_button("Let in");
    mia.runtime
        .block_on(async { tokio::time::timeout(WAIT, joining.confirm(true)).await })
        .expect("joined in time")
        .expect("joined");
    app.until("mia joined, with access", |s| {
        dialog(s)["said"] == format!("mia joined {session_name}").as_str()
            && with_access(s, "mia").is_some_and(|p| p["role"] == "editor")
    });
    assert_eq!(trusted_role(&app.peers[studio], "mia", &api.session).as_deref(), Some("editor"));

    // Kai lowered to watch only, then removed, asked first.
    app.scroll_to_and_click("Role of kai: Watch only");
    app.until("kai a viewer", |s| with_access(s, "kai").is_some_and(|p| p["role"] == "viewer"));
    assert_eq!(trusted_role(&app.peers[studio], "kai", &api.session).as_deref(), Some("viewer"));
    app.scroll_to_and_click("Remove kai");
    let s = app.until("asked first", |s| with_access(s, "kai").is_some_and(|p| p["removing"].is_string()));
    let asks = with_access(&s, "kai").unwrap()["removing"].as_str().unwrap().to_string();
    assert!(
        asks.starts_with(&format!("Remove kai from {session_name}? They are disconnected from it now: watching ")),
        "{asks}"
    );
    app.scroll_into_view(&format!("Remove kai from {session_name}"));
    app.keep_share_shots("remove", false);
    app.scroll_to_and_click(&format!("Remove kai from {session_name}"));
    app.until("kai gone", |s| {
        with_access(s, "kai").is_none() && dialog(s)["said"].as_str().is_some_and(|t| t.contains("kai was removed"))
    });
    assert!(trusted_role(&app.peers[studio], "kai", &api.session).is_none());
    app.key("Escape");
    app.until("closed", |s| dialog(s).is_null());

    // A session shared with this home: no invite button, ⌘S refused.
    let s = app.until("kai-box's session shared with this home", |s| {
        s["sidebar"]["shared"].as_array().is_some_and(|r| r.iter().any(|r| r["rect"].is_object()))
    });
    let shared = s["sidebar"]["shared"].as_array().unwrap().iter().find(|r| r["rect"].is_object()).unwrap().clone();
    app.click_rect(&shared["rect"]);
    let theirs_t = theirs.terminal.clone();
    app.until("its pane, no invite button", |s| {
        pane_of(s, &theirs_t).is_some_and(|p| p["state"] == "running" && p["bar"]["invite"] == false)
    });
    app.key("cmd-s");
    let s = app.until("only an owner shares it", |s| {
        s["message"] == "only an owner of kai-box shares its sessions"
            && dialog(s).is_null()
            && pane_of(s, &theirs_t)
                .is_some_and(|p| p["announced"]["text"] == "only an owner of kai-box shares its sessions")
    });
    // Said whole in the pane, shorter in the narrow footer: never cut.
    let drawn = pane_of(&s, &theirs_t).unwrap()["announced"]["drawn"].as_array().unwrap().clone();
    let drawn: Vec<&str> = drawn.iter().filter_map(|l| l.as_str()).collect();
    assert_eq!(drawn.join(" "), "only an owner of kai-box shares its sessions", "{drawn:?}");
    let footer = s["footer_drawn"].as_str().unwrap_or_default();
    assert!(footer == "only an owner of kai-box shares its sessions" || footer == "owners only", "{footer:?}");
    assert_eq!(live_invites(&app.peers[kai_box]).len(), 0, "nothing asked of kai-box");
    app.keep_share_shots("not-an-owner", false);

    // Studio not answering: the dialog says so and makes nothing.
    app.click_rect(&row["rect"]);
    app.until("api's pane again", |s| pane_of(s, &t).is_some_and(|p| p["state"] == "running"));
    app.peers[studio].signal(libc::SIGSTOP);
    app.until_machine("studio", "not-answering", Duration::from_secs(30));
    app.key("cmd-s");
    let s = app.until("the dialog says studio isn't answering", |s| {
        dialog(s)["unreachable"].as_str().is_some_and(|u| u.starts_with("studio isn't answering"))
    });
    assert!(dialog(&s)["code"].is_null());
    app.keep_share_shots("not-answering", false);
    app.peers[studio].signal(libc::SIGCONT);
    app.key("Escape");

    // No key code in any log, or any file of the app's.
    let mut logs = vec![("the app", app.log())];
    for p in &app.peers {
        logs.push((p.name.as_str(), std::fs::read_to_string(p.home.join("daemon.log")).unwrap_or_default()));
    }
    logs.push(("this machine", std::fs::read_to_string(app.home.join("daemon.log")).unwrap_or_default()));
    for code in &codes {
        for (whose, log) in &logs {
            assert!(!log.contains(code.as_str()), "{whose}'s log holds a key code");
        }
        for dir in [&app.app_home, &app.config] {
            for file in files_under(dir) {
                let bytes = std::fs::read(&file).unwrap_or_default();
                assert!(
                    !bytes.windows(code.len()).any(|w| w == code.as_bytes()),
                    "{} holds a key code",
                    file.display()
                );
            }
        }
    }
}

/// Every regular file under `dir`, a few folders deep.
fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut todo = vec![(dir.to_path_buf(), 0)];
    while let Some((d, depth)) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() && depth < 6 {
                todo.push((e.path(), depth + 1));
            } else if kind.is_file() {
                out.push(e.path());
            }
        }
    }
    out
}
