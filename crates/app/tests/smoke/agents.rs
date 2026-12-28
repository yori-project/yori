//! The smoke checks of agents' states:
//! `agents_view`, the Agents view as a tab of its own, and `agent_states`,
//! the agents section's groups, the pane bar's dot and the rail's count in
//! each state's colour. On the smoke suite's own framework (`smoke.rs`),
//! with the stand-in agent ([`STAND_IN`]) on the scratch `PATH` and in the
//! test catalog, speaking the status protocol as agents do; another
//! person's agent is a member's, by a key code (as `m6.rs`'s people are).

use super::part2::pixels_near;
use super::*;
use yori_client::Role;

/// The test catalog: the stand-in agent, with its own mark.
const CATALOG: &str = r##"[[program]]
id = "yori-fake-agent"
name = "yori-fake-agent"
kind = "agent"
match = ["yori-fake-agent"]
detect = "yori-fake-agent"
start = ["yori-fake-agent"]
mark = { letters = "Y", background = "#4CC38A", foreground = "#072116" }
"##;

/// The stand-in agent (the scenario harness's; D12: nothing
/// in it looks like another product's screens). Started as
/// `yori-fake-agent status [word...]` it asks the terminal whether it takes
/// status reports and, answered, reports itself idle; then it hears each
/// word given, then each line typed: `title <text>` and `msg <text>` (its
/// reports carry them from then on), `ask <kind>` (blocked until a line
/// `y`, then a turn), `slow <secs>` (its turns take that long), `fail`,
/// `exit-when <fifo>` (it ends once a line is written there), and any other
/// line a turn: working, then done. Every report says `app=yori-fake-agent`.
/// Started without `status` it never reports, so it is an agent known only
/// from its title: `wtitle <text>` sets the window's title
/// (`OSC 2`: `✳ …` while waiting, a spinner first while working), `bell`
/// rings the bell, `notify9 <text>` and `notify777 <title>;<body>` ask for
/// a notification (`OSC 9`, `OSC 777`), and `progress <n>` reports progress
/// (`OSC 9 ; 4`, never a notification).
pub(super) const STAND_IN: &str = r#"#!/bin/sh
trap 'echo "fake agent ended"; exit 130' INT
echo "fake agent ready"
report() { printf '\033]7501;%s\033\\' "$1"; }
mode=plain answered=no state=idle delay=0.2 title= msg=
b64() { printf '%s' "$1" | base64 | tr -d '\n'; }
say() {
  state=$1
  [ "$answered" = yes ] || return 0
  body="state=$1"
  [ -n "$2" ] && body="$body:kind=$2"
  body="$body:app=yori-fake-agent"
  [ -n "$title" ] && body="$body:title=$(b64 "$title")"
  [ -n "$msg" ] && body="$body:msg=$(b64 "$msg")"
  report "$body"
}
if [ "$1" = status ]; then
  mode=status; shift
  old=$(stty -g); stty -echo -icanon min 0 time 30
  printf '\033]7501;?\033\\'
  answer=$(dd bs=4096 count=1 2>/dev/null)
  stty "$old"
  case "$answer" in
    *'7501;?'*) echo "fake agent status: answered"; answered=yes; say idle ;;
    *) echo "fake agent status: unanswered" ;;
  esac
fi
hear() {
  line=$1
  case "$line" in
    'slow '*) delay=${line#slow }; echo "fake agent turns take ${delay}s" ;;
    'ask '*) kind=${line#ask }; say blocked "$kind"; echo "fake agent asked: $kind"
             while read -r a; do [ "$a" = y ] && break; done
             say working; sleep "$delay"; say done; echo "fake agent was answered" ;;
    fail) say error; echo "fake agent failed" ;;
    'title '*) title=${line#title }; say "$state"; echo "fake agent titled: $title" ;;
    'msg '*) msg=${line#msg }; say "$state"; echo "fake agent says: $msg" ;;
    'exit-when '*) read -r _ < "${line#exit-when }"; echo "fake agent exits"; exit 0 ;;
    'wtitle '*) printf '\033]2;%s\033\\' "${line#wtitle }"; echo "fake agent window titled" ;;
    bell) printf '\007'; echo "fake agent rang" ;;
    'notify9 '*) printf '\033]9;%s\033\\' "${line#notify9 }"; echo "fake agent notified" ;;
    'notify777 '*) printf '\033]777;notify;%s\033\\' "${line#notify777 }"; echo "fake agent notified" ;;
    'progress '*) printf '\033]9;4;1;%s\033\\' "${line#progress }"; echo "fake agent progressed" ;;
    *) say working; echo "fake agent heard: $line"; sleep "$delay"; say done; echo "fake agent done: $line" ;;
  esac
}
for word in "$@"; do hear "$word"; done
while read -r line; do hear "$line"; done
"#;

/// The view's empty words.
const EMPTY: &str = "No agents on your machines or in sessions shared with you.";

impl Smoke {
    /// A check's app with the stand-in agent on its `PATH` and in its test
    /// catalog, launched, its first terminal at a prompt; the stand-in's path.
    pub(super) fn with_stand_in(name: &'static str, window: (f64, f64)) -> (Smoke, String) {
        let (mut app, fake) = Smoke::with_stand_in_unlaunched(name, window);
        app.launch();
        app.until_ready();
        (app, fake)
    }

    /// As [`Smoke::with_stand_in`], not launched yet: the check sets more
    /// of the app's environment first.
    pub(super) fn with_stand_in_unlaunched(name: &'static str, window: (f64, f64)) -> (Smoke, String) {
        let mut app = Smoke::build(name, Some("cursor_blink = false\n"), window, &[], false, false);
        let bin = app.h().join(".bin");
        std::fs::create_dir_all(&bin).unwrap();
        use std::os::unix::fs::PermissionsExt as _;
        let fake = bin.join("yori-fake-agent");
        std::fs::write(&fake, STAND_IN).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        app.set_env("PATH", &format!("{}:/usr/bin:/bin", bin.display()));
        std::fs::write(app.root.join("catalog.toml"), CATALOG).unwrap();
        let catalog = app.root.join("catalog.toml").display().to_string();
        app.set_env("YORI_TEST_CATALOG", &catalog);
        (app, fake.display().to_string())
    }

    /// The stand-in started with `words` in a new session in `folder`
    /// (its name), from the other client: started by you.
    pub(super) fn agent_in(&mut self, fake: &str, folder: &str, words: &[&str]) -> yori_client::Started {
        let mut command = vec![fake, "status"];
        command.extend_from_slice(words);
        self.start_in(folder, Some(&command))
    }

    /// A fifo in the check's folder, for a stand-in's `exit-when`.
    fn fifo(&self, name: &str) -> PathBuf {
        let path = self.root.join(name);
        let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
        // SAFETY: a valid NUL-terminated path.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0, "mkfifo: {}", std::io::Error::last_os_error());
        path
    }
}

impl Smoke {
    /// Keep a shot for the owner, `smoke-<check>-<label>.png`
    /// in `YORI_SMOKE_SHOTS`, the pointer away from everything first.
    fn keep_away(&self, label: &str) {
        if std::env::var_os("YORI_SMOKE_SHOTS").is_none() {
            return;
        }
        let s = self.state();
        let (w, h) = (s["window"]["width"].as_f64().unwrap(), s["window"]["height"].as_f64().unwrap());
        self.input(json!([{"type": "pointer", "action": "move", "x": w - 4.0, "y": h - 4.0}]));
        // A frame to draw it without the hover (a working agent's spinner
        // keeps the window drawing, so not `until_settled`).
        std::thread::sleep(Duration::from_millis(150));
        self.keep_task_shot("smoke", label);
    }
}

/// End the stand-in waiting on `fifo` (`exit-when`): a line written there,
/// on a thread of its own (opening a fifo waits for its reader).
fn release(fifo: &Path) -> std::thread::JoinHandle<()> {
    let fifo = fifo.to_path_buf();
    std::thread::spawn(move || std::fs::write(fifo, "go\n").unwrap())
}

/// The agents section's rows.
pub(super) fn section(s: &Value) -> Vec<Value> {
    s["sidebar"]["agents"].as_array().cloned().unwrap_or_default()
}

/// The agents section's row whose line has `text`.
fn in_section(s: &Value, text: &str) -> Option<Value> {
    section(s).into_iter().find(|a| a["line"].as_str().is_some_and(|l| l.contains(text)))
}

/// The view's rows, each with its group's word.
fn view_rows(s: &Value) -> Vec<(String, Value)> {
    s["agents_view"]["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|g| {
            let group = g["group"].as_str().unwrap_or("").to_string();
            g["rows"].as_array().into_iter().flatten().map(move |r| (group.clone(), r.clone()))
        })
        .collect()
}

/// The view's row whose line has `text`.
fn in_view(s: &Value, text: &str) -> Option<Value> {
    view_rows(s).into_iter().map(|(_, r)| r).find(|r| r["line"].as_str().is_some_and(|l| l.contains(text)))
}

/// The view's groups' titles and counts, in order.
fn view_groups(s: &Value) -> Vec<(String, u64)> {
    s["agents_view"]["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|g| (g["title"].as_str().unwrap_or("").to_string(), g["count"].as_u64().unwrap_or(0)))
        .collect()
}

/// The pane that shows terminal `t`.
pub(super) fn pane_showing<'a>(s: &'a Value, t: &TerminalId) -> Option<&'a Value> {
    s["panes"].as_array()?.iter().find(|p| p["terminal"] == t.as_str())
}

/// The Agents view: a tab of its own, from each way
/// in (`agents.view`, the agents section's heading, the rail's Agents), one
/// per window. Empty, it says so. Then a realistic mix on three machines:
/// here, needing you (nobody drives), finished, working, idle, exiting
/// later, and a reporter outside the catalog from a plain shell; Kai's,
/// an editor here by a key code, needing you while he drives; on studio
/// (a machine this home owns), one working; on kai-box, a session shared
/// with this home as an Editor, Bob's needing you while he drives. Groups
/// most urgent first, in each the one in it longest first; who and how
/// long; each button (Answer, Take, Ask to drive, Review, Open) doing what
/// it says; a row's click going to its pane; "By machine" and "Mine
/// only"; an agent exiting while shown; narrow (who dropped, then how
/// long, the choices kept across a relaunch); Yori Light. With
/// `YORI_SMOKE_SHOTS`, `smoke-agents_view-*.png` for the owner.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn agents_view() {
    let (mut app, fake) = Smoke::with_stand_in("agents_view", (960.0, 640.0));

    // Empty, from Jump anywhere's command: its own tab, its words.
    app.run("agents.view");
    let s = app.until("the empty view", |s| s["agents_view"]["shown"] == true && s["agents_view"]["empty"] == EMPTY);
    let tab = s["agents_view"]["tab"].as_str().unwrap().to_string();
    assert_eq!(s["active_tab"], tab.as_str());
    let kinds: Vec<&str> = s["tabs"].as_array().unwrap().iter().map(|t| t["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds.last(), Some(&"agents"), "at the strip's end: {kinds:?}");
    assert!(s["tabs"].as_array().unwrap().last().unwrap()["group"].is_null(), "in no session's group");
    app.keep_away("empty");
    // Opened again: the same tab.
    app.run("tab.select-1");
    app.run("agents.view");
    let s = app.until("the same tab", |s| s["agents_view"]["shown"] == true);
    assert_eq!((s["agents_view"]["tab"].as_str(), s["tabs"].as_array().unwrap().len()), (Some(tab.as_str()), 2));
    // Closed like a pane.
    app.run("pane.close");
    app.until("closed", |s| s["agents_view"].is_null() && s["tabs"].as_array().unwrap().len() == 1);

    // The mix. Here, started by you (the other client is this machine's
    // own socket: you, D26).
    let exits = app.fifo("ci.fifo");
    let asks = app.agent_in(&fake, "docs-site", &["msg Asks to run the database migration", "ask permission"]);
    let finished = app.agent_in(&fake, "deploy", &["title Deploy preview built and checked", "build"]);
    let working = app.agent_in(&fake, "api-server", &["title Refactor auth: fixing a failing test", "slow 3600", "go"]);
    let idle = app.agent_in(&fake, "notes", &["title Waiting for the next task"]);
    let exiting =
        app.agent_in(&fake, "ci-runner", &["title Triage flaky CI jobs", &format!("exit-when {}", exits.display())]);
    // A program outside the catalog, reporting from the shell itself.
    app.type_text(
        "printf '\\033]7501;state=working:app=indexer:title=%s\\033\\\\' \"$(printf 'Index the docs' | base64)\"\n",
    );
    // Kai, an editor of `notes` by a key code: his agent, which he drives.
    let (kai, host) = app.add_member_here("kai", &idle.session, Role::Editor);
    let kais = {
        let client = app.peers[kai].client_of(&host);
        let what = StartTerminal {
            session: Some(idle.session.clone()),
            folder: None,
            command: Some(
                [fake.as_str(), "status", "msg Wants approval to push to main", "ask permission"]
                    .iter()
                    .map(|w| w.to_string())
                    .collect(),
            ),
            size: Size::new(80, 24),
            keep: Some(false),
            conversation: None,
        };
        let started = app.peers[kai].runtime.block_on(async { tokio::time::timeout(WAIT, client.start(what)).await });
        started.expect("started in time").expect("started").terminal
    };
    let at_kai = app.peers[kai].watch_on(&host, &kais, true);
    at_kai.take().expect("kai takes");
    // Studio, a machine this home owns: Bob there, its owner (you, D26).
    let studio = app.add_peer("studio");
    let on_studio = app.peers[studio].start_terminal(
        Some(&[fake.as_str(), "status", "title Write load test for /v1/sessions", "slow 3600", "go"]),
        false,
    );
    // Kai-box shares `pair` with this home as an Editor; Bob drives its agent.
    let mut kai_box = app.new_peer("kai-box");
    let pair = kai_box
        .start_terminal(Some(&[fake.as_str(), "status", "msg Asks which branch to deploy", "ask question"]), false);
    let at_bob = kai_box.watch(&pair.terminal);
    at_bob.take().expect("bob takes");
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
    // The app hears of the new machines once it reads them again (focus).
    app.input(json!([{"type": "focus", "focused": true}]));
    app.input(json!([{"type": "focus", "focused": false}]));
    let s = app.until_within(3 * WAIT, "every agent in the agents section", |s| {
        let a = section(s);
        a.len() == 9
            && in_section(s, "database migration").is_some_and(|a| a["group"] == "needs you")
            && in_section(s, "push to main").is_some_and(|a| a["group"] == "needs you" && !a["driver"].is_null())
            && in_section(s, "which branch").is_some_and(|a| a["group"] == "needs you" && !a["driver"].is_null())
            && in_section(s, "Deploy preview").is_some_and(|a| a["group"] == "finished")
            && in_section(s, "load test").is_some_and(|a| a["group"] == "working")
            && in_section(s, "Index the docs").is_some_and(|a| a["group"] == "working" && a["generic_mark"] == true)
    });
    eprintln!("{}", json!({"check": "agents_view", "section": section(&s)}));

    // From the agents section's heading.
    app.click("Open the Agents view");
    let s = app.until("the view from the heading, every agent", |s| {
        s["agents_view"]["shown"] == true && view_rows(s).len() == 9
    });
    // By urgency: the groups most urgent first, each only with rows.
    assert_eq!(
        view_groups(&s),
        [("Needs you".into(), 3), ("Finished".into(), 1), ("Working".into(), 3), ("Idle".into(), 2)],
        "{}",
        s["agents_view"]
    );
    // In a group, the one in it longest first.
    for g in s["agents_view"]["groups"].as_array().unwrap() {
        let held: Vec<u64> = g["rows"].as_array().unwrap().iter().filter_map(|r| r["held_secs"].as_u64()).collect();
        assert!(held.windows(2).all(|w| w[0] >= w[1]), "{}: {held:?}", g["title"]);
    }
    let row =
        |s: &Value, text: &str| in_view(s, text).unwrap_or_else(|| panic!("no row {text:?}: {}", s["agents_view"]));
    // Who, how long and the button.
    let r = row(&s, "database migration");
    assert_eq!((r["who"].as_str(), r["button"].as_str()), (Some("started by you"), Some("Answer")), "{r}");
    assert!(r["age"].as_str().is_some_and(|a| a.ends_with('m')), "{r}");
    assert_eq!(r["place"], "docs-site");
    let r = row(&s, "push to main");
    assert_eq!((r["who"].as_str(), r["button"].as_str()), (Some("kai’s agent · kai drives"), Some("Take")), "{r}");
    let r = row(&s, "which branch");
    assert_eq!(r["button"], "Ask to drive", "an Editor there asks: {r}");
    assert!(r["who"].as_str().is_some_and(|w| w.contains("’s agent · ") && w.ends_with(" drives")), "{r}");
    assert!(r["place"].as_str().is_some_and(|p| p.ends_with(" · kai-box")), "{r}");
    assert_eq!(row(&s, "Deploy preview")["button"], "Review");
    for open in ["Refactor auth", "load test", "Index the docs", "next task", "flaky CI"] {
        assert_eq!(row(&s, open)["button"], "Open", "{open}");
    }
    assert!(row(&s, "load test")["place"].as_str().is_some_and(|p| p.ends_with(" · studio")));
    assert_eq!(s["agents_view"]["dropped"], json!([]), "all of it fits at 960 px");
    app.keep_away("by-urgency");

    // By machine: the sidebar's order, most urgent first in each.
    app.click("By machine");
    let s = app.until("by machine", |s| s["agents_view"]["order"] == "machine");
    let titles: Vec<String> = view_groups(&s).into_iter().map(|(t, _)| t).collect();
    let local = s["sidebar"]["machine"]["name"].as_str().unwrap().to_string();
    assert_eq!(titles, [local.as_str(), "studio", "kai-box"], "{}", s["agents_view"]);
    let first = &s["agents_view"]["groups"][0]["rows"];
    assert_eq!(first[0]["group"], "needs you", "{first}");
    app.keep_away("by-machine");
    app.click("By urgency");
    // Mine only: kai's and bob's go.
    app.click("Mine only");
    let s = app.until("mine only", |s| s["agents_view"]["mine_only"] == true);
    let lines: Vec<String> = view_rows(&s).iter().map(|(_, r)| r["line"].as_str().unwrap().to_string()).collect();
    assert_eq!(lines.len(), 7, "{lines:?}");
    assert!(!lines.iter().any(|l| l.contains("push to main") || l.contains("which branch")), "{lines:?}");
    app.keep_away("mine-only");
    app.click("Mine only");
    app.until("every agent again", |s| s["agents_view"]["mine_only"] == false && view_rows(s).len() == 9);

    // From the rail: the same tab.
    app.run("sidebar.toggle");
    let s = app.until("the rail", |s| s["sidebar"]["rail"] == true);
    let rail = yori_automation::state::button(&s, "Agents · 9").expect("the rail's agents").clone();
    let tab = s["agents_view"]["tab"].as_str().unwrap().to_string();
    app.run("tab.select-1");
    app.click_rect(&rail["rect"]);
    app.until("the view from the rail, the same tab", |s| {
        s["agents_view"]["shown"] == true && s["agents_view"]["tab"] == tab.as_str()
    });
    app.run("sidebar.toggle");

    // An agent exiting while shown: its row moves to Exited, no age (its
    // report went with it: its line is its program's name now).
    let released = release(&exits);
    let by_id = |s: &Value| view_rows(s).into_iter().find(|(_, r)| r["terminal"] == exiting.terminal.as_str());
    let s = app.until("flaky CI exited", |s| by_id(s).is_some_and(|(g, _)| g == "exited"));
    released.join().unwrap();
    let (_, r) = by_id(&s).unwrap();
    assert_eq!((r["age"].clone(), r["button"].as_str()), (Value::Null, Some("Open")), "{r}");
    assert_eq!(view_groups(&s).last(), Some(&("Exited".to_string(), 1)));
    // The wheel over the view scrolls its groups: the lower ones.
    let r = rect(&in_view(&s, "Deploy preview").unwrap()["rect"]);
    app.input(json!([{"type": "scroll", "x": r.0 + 40.0, "y": r.1, "rows": 30}]));
    app.until("scrolled", |s| s["agents_view"]["scroll"].as_f64().is_some_and(|y| y > 0.0));
    app.keep_away("by-urgency-lower");
    app.input(json!([{"type": "scroll", "x": r.0 + 40.0, "y": r.1, "rows": -60}]));
    app.until("scrolled back", |s| s["agents_view"]["scroll"] == 0.0);

    // The buttons. The window has the focus: what it shows is viewed (seen).
    app.input(json!([{"type": "focus", "focused": true}]));
    let click_button = |app: &Smoke, text: &str| {
        let s = app.until("the view shown", |s| s["agents_view"]["shown"] == true && in_view(s, text).is_some());
        app.click_rect(&in_view(&s, text).unwrap()["button_rect"]);
    };
    // Review: its pane, which, viewed, sees the turn: Idle.
    click_button(&app, "Deploy preview");
    app.until("Review went to its pane and it was seen", |s| {
        focused(s).is_some_and(|p| p["terminal"] == finished.terminal.as_str())
            && in_section(s, "Deploy preview").is_some_and(|a| a["group"] == "idle")
    });
    // Answer: its pane, focused; y answers it (nobody drove: the first key
    // takes). Typed once the pane shows the question on its screen: the
    // pane is focused as soon as it opens, while it is still attaching,
    // and keys typed then go nowhere.
    app.run("agents.view");
    click_button(&app, "database migration");
    app.until("Answer went to its pane, attached, showing the question", |s| {
        focused(s).is_some_and(|p| {
            p["terminal"] == asks.terminal.as_str()
                && p["state"] == "running"
                && shows_line(p, "fake agent asked: permission")
        })
    });
    app.type_text("y\n");
    app.until("answered: no longer needing you", |s| {
        in_section(s, "Asks to run").is_none()
            && section(s).iter().any(|a| a["terminal"] == asks.terminal.as_str() && a["group"] == "idle")
    });
    // Take: kai's session's tab, attached, then taken (an Owner here).
    app.run("agents.view");
    click_button(&app, "push to main");
    app.until("Take went to its pane and took it", |s| {
        pane_showing(s, &kais).is_some_and(|p| p["focused"] == true && p["driving"] == true)
    });
    // Ask to drive: kai-box's shared session's tab, attached, asking bob.
    app.run("agents.view");
    click_button(&app, "which branch");
    app.until("Ask to drive went to its pane and asked", |s| {
        pane_showing(s, &pair.terminal).is_some_and(|p| p["focused"] == true && p["bar"]["link"] == "cancel")
    });
    // Open: a working one's pane; and a row's click (not its button) on studio's.
    app.run("agents.view");
    click_button(&app, "Refactor auth");
    app.until("Open went to its pane", |s| focused(s).is_some_and(|p| p["terminal"] == working.terminal.as_str()));
    app.run("agents.view");
    let s = app.until("the view", |s| s["agents_view"]["shown"] == true && in_view(s, "load test").is_some());
    app.click_rect(&in_view(&s, "load test").unwrap()["rect"]);
    app.until("the row went to its pane", |s| focused(s).is_some_and(|p| p["terminal"] == on_studio.terminal.as_str()));
    app.input(json!([{"type": "focus", "focused": false}]));

    // Narrow: the sidebar dragged to 400 px drops who; how long stays.
    app.run("agents.view");
    app.click("By machine");
    let s = app
        .until("the view, by machine", |s| s["agents_view"]["shown"] == true && s["agents_view"]["order"] == "machine");
    let edge = s["window"]["sidebar"]["width"].as_f64().unwrap();
    let y = s["window"]["height"].as_f64().unwrap() / 2.0;
    app.input(json!([
        {"type": "pointer", "action": "down", "x": edge, "y": y},
        {"type": "pointer", "action": "move", "x": 400.0, "y": y},
        {"type": "pointer", "action": "up", "x": 400.0, "y": y},
    ]));
    app.until("who dropped", |s| s["agents_view"]["dropped"] == json!(["who"]));
    app.keep_away("narrow-who");
    // Quit, and open again 640 px wide: who and how long dropped, the
    // choice kept in window-state.json. (The exited agent isn't listed after a
    // relaunch: the app remembers which agent a terminal ran only while it
    // runs.)
    let layout = app.relaunch_with_windows(|w| {
        w["width"] = json!(640.0);
        w["sidebar_width"] = json!(260.0);
    });
    assert_eq!(layout["window"]["agents_order"], "machine", "{layout}");
    app.until_within(DAEMON_START, "connected again", |s| s["daemon"]["state"] == "connected");
    let s = app.state();
    assert!(s["agents_view"].is_null(), "the view isn't kept as a tab");
    app.run("agents.view");
    let s = app.until("narrow: who and how long dropped", |s| {
        s["agents_view"]["order"] == "machine"
            && s["agents_view"]["dropped"] == json!(["who", "age"])
            && view_rows(s).len() == 8
    });
    eprintln!(
        "{}",
        json!({"check": "agents_view", "narrow": s["agents_view"]["dropped"], "window": s["window"]["width"]})
    );
    app.keep_away("narrow");
    app.click("By urgency");

    // Yori Light: the rows in its dialog colour.
    let r = app.try_run("theme.switch", &["light"]);
    assert_eq!(r["ok"], true, "{r}");
    let s = app.until("Yori Light", |s| s["theme"]["name"] == "Yori Light" && s["agents_view"]["shown"] == true);
    let dialog = rgb(s["theme"]["ui"]["dialog"].as_str().unwrap());
    let r = rect(&in_view(&s, "load test").unwrap()["rect"]);
    let (shot, scale) = app.pixels_now("light");
    // The row's padding at its left, below its dot: the dialog colour.
    let fill = pixels_near(&shot, scale, (r.0 + 4.0, r.1 + 4.0, 8.0, r.3 - 8.0), dialog, 4);
    assert!(fill as f64 >= 0.8 * 8.0 * (r.3 - 8.0) * scale * scale, "{fill} pixels of {dialog:?} in the row");
    app.keep_away("light");
    drop((at_kai, at_bob));
}

impl Smoke {
    /// Open `session` here (its tab, shown), once the app has heard of it;
    /// the pane that shows `terminal` then.
    pub(super) fn show_session(&self, session: &yori_client::SessionId, terminal: &TerminalId) -> Value {
        wait_until(WAIT, "the app to open the session", || {
            let r = self.try_run("session.open", &[session.as_str()]);
            if r["ok"] == true {
                return Ok(());
            }
            assert!(r["error"].as_str().is_some_and(|e| e.starts_with("no session")), "{r}");
            Err(r)
        });
        let s = self.until("its pane shown, attached", |s| {
            pane_showing(s, terminal)
                .is_some_and(|p| p["shown"] == true && (p["state"] == "running" || p["state"] == "exited"))
        });
        pane_showing(&s, terminal).unwrap().clone()
    }
}

/// How many pixels in `r` (logical pixels) of a shot are red: well more
/// red than green or blue. The rail's count is 11 px Manrope, whose thin
/// strokes leave few pixels at the needs-you red itself, but its edges
/// blended with the chip stay red, where the grey (`label`) never is.
fn reddish(shot: &(u32, u32, Vec<u8>), scale: f64, r: (f64, f64, f64, f64)) -> usize {
    let (x0, y0) = ((r.0 * scale).max(0.0) as u32, (r.1 * scale).max(0.0) as u32);
    let (x1, y1) = (((r.0 + r.2) * scale) as u32, ((r.1 + r.3) * scale) as u32);
    let red = |x: u32, y: u32| {
        let i = ((y * shot.0 + x) * 4) as usize;
        let (red, green, blue) = (shot.2[i] as i32, shot.2[i + 1] as i32, shot.2[i + 2] as i32);
        red - green >= 48 && red - blue >= 48
    };
    (y0..y1.min(shot.1)).flat_map(|y| (x0..x1.min(shot.0)).map(move |x| (x, y))).filter(|&(x, y)| red(x, y)).count()
}

/// How many pixels around the centre of the pane bar's state dot of `p`
/// ([`bar_dot`]) are within a little of `colour`.
fn dot_pixels(shot: &(u32, u32, Vec<u8>), scale: f64, p: &Value, colour: [u8; 3]) -> usize {
    let (cx, cy) = bar_dot(p);
    pixels_near(shot, scale, (cx - 1.5, cy - 1.5, 3.0, 3.0), colour, 12)
}

/// The agents section, the pane bar and the rail in each state's colour, in
/// Yori Dark: here, the stand-in needing you, finished, working, idle and (once
/// this app has seen it run) exited, and a program outside the catalog
/// reporting from a plain shell (our generic mark). The section's groups in
/// that order, each headed in its colour (Needs you `#FF8A8A`, Finished
/// `#4CC38A`, Working the accent, Idle and Exited grey: Yori Dark's), checked
/// in a shot's pixels, the window tall enough to draw every row; each pane's
/// bar dot, dulled as the bar's are (`bar_needs_you`, `bar_finished`,
/// `bar_working`, running's for idle, exited's), the window unfocused so a
/// finished turn stays unseen; the rail's Agents count in the needs-you red
/// while one needs you, and grey once it is answered. With `YORI_SMOKE_SHOTS`,
/// `smoke-agent_states-*.png` for the owner.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn agent_states() {
    let (mut app, fake) = Smoke::with_stand_in("agent_states", (960.0, 860.0));
    let exits = app.fifo("states.fifo");
    let asks = app.agent_in(&fake, "docs-site", &["msg Asks to run the database migration", "ask permission"]);
    let finished = app.agent_in(&fake, "deploy", &["title Deploy preview built and checked", "build"]);
    let working = app.agent_in(&fake, "api-server", &["title Refactor auth", "slow 3600", "go"]);
    let idle = app.agent_in(&fake, "notes", &["title Waiting for the next task"]);
    let exiting =
        app.agent_in(&fake, "ci-runner", &["title Triage flaky CI jobs", &format!("exit-when {}", exits.display())]);
    app.type_text(
        "printf '\\033]7501;state=working:app=indexer:title=%s\\033\\\\' \"$(printf 'Index the docs' | base64)\"\n",
    );
    let group_of = |s: &Value, t: &TerminalId| {
        section(s)
            .into_iter()
            .find(|a| a["terminal"] == t.as_str())
            .map(|a| a["group"].as_str().unwrap_or("").to_string())
    };
    app.until("every agent, each in its state", |s| {
        group_of(s, &asks.terminal).as_deref() == Some("needs you")
            && group_of(s, &finished.terminal).as_deref() == Some("finished")
            && group_of(s, &working.terminal).as_deref() == Some("working")
            && group_of(s, &idle.terminal).as_deref() == Some("idle")
            && group_of(s, &exiting.terminal).as_deref() == Some("idle")
            && in_section(s, "Index the docs").is_some_and(|a| a["group"] == "working" && a["generic_mark"] == true)
    });
    let released = release(&exits);
    let s = app.until("the exited one under Exited, every row drawn", |s| {
        group_of(s, &exiting.terminal).as_deref() == Some("exited") && section(s).iter().all(|a| a["rect"].is_object())
    });
    released.join().unwrap();
    // The groups in order, most urgent first, as drawn (top to bottom).
    let mut drawn = section(&s);
    drawn.sort_by(|a, b| rect(&a["rect"]).1.total_cmp(&rect(&b["rect"]).1));
    let mut order: Vec<String> = Vec::new();
    for a in drawn {
        let g = a["group"].as_str().unwrap().to_string();
        if order.last() != Some(&g) {
            order.push(g);
        }
    }
    assert_eq!(order, ["needs you", "finished", "working", "idle", "exited"], "{}", s["sidebar"]["agents"]);
    // Each group's heading in its colour: in the 22 px above its first row.
    let (shot, scale) = app.pixels_now("section");
    let mut said = Vec::new();
    for (group, colour) in [
        ("needs you", "#FF8A8A"),
        ("finished", "#4CC38A"),
        ("working", "#D7F25A"),
        ("idle", "#8F9196"),
        ("exited", "#8F9196"),
    ] {
        let first = section(&s).into_iter().find(|a| a["group"] == group).unwrap();
        let r = rect(&first["rect"]);
        let n = pixels_near(&shot, scale, (r.0, r.1 - 22.0, r.2, 20.0), rgb(colour), 24);
        said.push(json!({"group": group, "pixels": n}));
        assert!(n as f64 >= 3.0 * scale * scale, "{group}'s heading in {colour}: {n} pixels");
    }
    eprintln!("{}", json!({"check": "agent_states", "headings": said}));
    app.keep_away("section");

    // Each pane bar's dot, the window unfocused (nothing is seen).
    let mut said = Vec::new();
    for (name, started, colour) in [
        ("needs-you", &asks, "#9D5A5A"),
        ("finished", &finished, "#4CC38A"),
        ("working", &working, "#A3B84A"),
        ("idle", &idle, "#4C8A6C"),
        ("exited", &exiting, "#6B6E75"),
    ] {
        let p = app.show_session(&started.session, &started.terminal);
        assert_eq!(p["state"], if name == "exited" { "exited" } else { "running" }, "{p}");
        let (shot, scale) = app.pixels_now(name);
        let n = dot_pixels(&shot, scale, &p, rgb(colour));
        said.push(json!({"state": name, "pixels": n}));
        assert!(n >= 1, "{name}'s bar dot in {colour}: {n} pixels");
        app.keep_away(&format!("bar-{name}"));
    }
    eprintln!("{}", json!({"check": "agent_states", "dots": said}));
    let s = app.state();
    assert_eq!(group_of(&s, &finished.terminal).as_deref(), Some("finished"), "shown unfocused: not seen");

    // The rail's count in the needs-you red while one needs you.
    app.run("sidebar.toggle");
    let s = app.until("the rail", |s| s["sidebar"]["rail"] == true);
    let b = yori_automation::state::button(&s, "Agents · 6").expect("the rail's agents").clone();
    assert!(b["label"].as_str().unwrap().ends_with(", 1 need you"), "{b}");
    let (shot, scale) = app.pixels_now("rail-red");
    let n = reddish(&shot, scale, rect(&b["rect"]));
    assert!(n as f64 >= 3.0 * scale * scale, "the rail's count in red: {n} pixels");
    app.keep_away("rail-red");
    // Answered: grey again.
    app.show_session(&asks.session, &asks.terminal);
    app.type_text("y\n");
    let s = app.until("answered", |s| group_of(s, &asks.terminal).as_deref() == Some("finished"));
    let b = yori_automation::state::button(&s, "Agents · 6").expect("the rail's agents").clone();
    assert_eq!(b["label"], "Agents · 6");
    let (shot, scale) = app.pixels_now("rail-grey");
    assert_eq!(reddish(&shot, scale, rect(&b["rect"])), 0, "no red once nothing needs you");
    app.keep_away("rail-grey");
}
