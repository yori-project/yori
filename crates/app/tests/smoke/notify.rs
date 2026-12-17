//! The smoke check of agents' notifications:
//! `notifications`, on the smoke suite's own framework (`smoke.rs`). The
//! app is a harness build, which shows notifications only through the
//! command `YORI_TEST_NOTIFY_SEND` names: here a stand-in for `notify-send`
//! ([`STAND_IN`]) that records how it was run and waits as `notify-send`
//! does, so nothing ever reaches a real notification server, on Linux and
//! on the Mac alike (the Mac's own notifications need the installed app:
//! checked by hand there).

use super::agents::section;
use super::*;
use std::io::Write as _;

/// The stand-in for `notify-send` 0.8, in `$1`'s folder (put in by
/// [`Notes::new`]): it writes its arguments, NUL-separated, to
/// `args-<pid>`, logs `show <id> <pid>`, prints its id (`--print-id`: its
/// pid, or the id it replaces), then waits as `notify-send` does with an
/// action. A line written to its `click-<pid>` fifo is the person clicking
/// it: it writes a token to the fd `--activation-token-fd` names, prints
/// the action and logs `clicked <id>`. SIGINT withdraws it (`closed <id>`,
/// as `notify-send` closes its notification); SIGTERM ends it and leaves it
/// shown (`ended <id>`), as `notify-send` does.
const STAND_IN: &str = r#"#!/bin/sh
dir=@DIR@
replace= token=
for a in "$@"; do
  case "$a" in
    --replace-id=*) replace=${a#--replace-id=} ;;
    --activation-token-fd=*) token=${a#--activation-token-fd=} ;;
  esac
done
id=${replace:-$$}
printf '%s\0' "$@" > "$dir/args-$$"
mkfifo "$dir/click-$$"
echo "show $id $$" >> "$dir/log"
echo "$id"
cat "$dir/click-$$" > "$dir/action-$$" &
reader=$!
trap 'echo "closed $id" >> "$dir/log"; kill $reader 2>/dev/null; exit 130' INT
trap 'echo "ended $id" >> "$dir/log"; kill $reader 2>/dev/null; exit 143' TERM
wait $reader
[ -n "$token" ] && eval "printf 'token-%s' $$ >&$token"
echo "clicked $id" >> "$dir/log"
cat "$dir/action-$$"
"#;

/// The stand-in's folder: its log and each run's arguments.
struct Notes {
    dir: PathBuf,
}

/// One run of the stand-in, as its log says it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    /// The id it printed.
    id: String,
    /// Its pid (its files' names).
    pid: String,
    /// How it was run.
    args: Vec<String>,
}

impl Notes {
    /// The stand-in at `<root>/notes/notify-send`, its log beside it.
    fn new(root: &Path) -> (Notes, PathBuf) {
        let dir = root.join("notes");
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("notify-send");
        std::fs::write(&fake, STAND_IN.replace("@DIR@", &dir.display().to_string())).unwrap();
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        (Notes { dir }, fake)
    }

    fn log(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.join("log")).unwrap_or_default().lines().map(str::to_string).collect()
    }

    /// Every run so far, in order.
    fn shown(&self) -> Vec<Shown> {
        self.log()
            .iter()
            .filter_map(|l| {
                let mut words = l.strip_prefix("show ")?.split(' ');
                let (id, pid) = (words.next()?.to_string(), words.next()?.to_string());
                let args = std::fs::read(self.dir.join(format!("args-{pid}"))).ok()?;
                let args = args.split(|b| *b == 0).filter(|a| !a.is_empty()).map(|a| String::from_utf8_lossy(a).into());
                Some(Shown { id, pid, args: args.collect() })
            })
            .collect()
    }

    /// Wait until the log has `line`.
    fn until_logged(&self, line: &str) {
        wait_until(WAIT, &format!("the stand-in to log {line:?}"), || {
            let log = self.log();
            if log.iter().any(|l| l == line) { Ok(()) } else { Err(log) }
        });
    }

    /// Wait until the stand-in has been run `n` times; the last run.
    fn until_shown(&self, n: usize) -> Shown {
        let shown = wait_until(WAIT, &format!("the stand-in run {n} times"), || {
            let shown = self.shown();
            if shown.len() >= n { Ok(shown) } else { Err(self.log()) }
        });
        assert_eq!(shown.len(), n, "more runs than asked: {shown:?}");
        shown[n - 1].clone()
    }

    /// The person clicks run `shown`'s default action.
    fn click(&self, shown: &Shown) {
        let fifo = self.dir.join(format!("click-{}", shown.pid));
        std::fs::OpenOptions::new().write(true).open(fifo).unwrap().write_all(b"default\n").unwrap();
    }
}

/// The notification of terminal `t` the app shows now, if one is.
fn showing<'a>(s: &'a Value, t: &TerminalId) -> Option<&'a Value> {
    s["notifications"]["showing"].as_array()?.iter().find(|n| n["terminal"] == t.as_str())
}

/// The agents section's group of terminal `t`.
fn group_of(s: &Value, t: &TerminalId) -> Option<String> {
    section(s).into_iter().find(|a| a["terminal"] == t.as_str()).and_then(|a| a["group"].as_str().map(str::to_string))
}

/// Notifications through a stand-in `notify-send`:
/// with the window unfocused, the stand-in agent asking permission shows
/// one, run as `notify-send` is (`--app-name=Yori`, a default action,
/// `--print-id`, the activation token's fd, its words: "docs/1 needs you"
/// over its line and "on <machine>"); clicking it goes to its pane. A turn
/// ending while its tab isn't viewed shows "docs/1 finished"; viewing it
/// withdraws it (SIGINT, which closes it). Viewed, a turn ending shows
/// none. Working again withdraws a "needs you"; asking straight from done
/// replaces the "finished" shown (`--replace-id`, its waiter ended by
/// SIGTERM, which leaves it shown). The turn seen on another of your
/// devices (here the check's own client, the same person) withdraws it.
/// A helper of yours started `--outlive` (by `yori run` in a shell) shows
/// none when its turn ends while its parent runs, and "finished" once the
/// parent has ended. An agent known only from its
/// title (the stand-in not reporting) that rings the bell while its title
/// has no spinner needs you, with "yori-fake-agent in <address> needs
/// you" over its title, its bell sounding once as ever; its title showing a
/// spinner withdraws it, a bell while working shows none, viewing its tab
/// withdraws it. A shell's `OSC 777` shows its title over its text (an
/// `OSC 9;4` before it none, and no sound); clicking it goes to the shell's
/// pane; the stand-in's `OSC 9` shows its address over its text, and
/// viewing its tab withdraws it. `notify = "off"` shows none. In a 960 x 420 window the settings tab's
/// Agents & sounds section has its last row below the fold
/// until it scrolls (End, the wheel); its "Notifications" row is clicked
/// like any row. With `YORI_SMOKE_SHOTS`,
/// the row scrolled into view in Yori Dark and Light and what each
/// notification carried (`smoke-notifications-*`) for the owner.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn notifications() {
    let (mut app, fake) = Smoke::with_stand_in_unlaunched("notifications", (960.0, 420.0));
    let (notes, stand_in) = Notes::new(&app.root);
    app.set_env("YORI_TEST_NOTIFY_SEND", &stand_in.display().to_string());
    app.launch();
    app.until_ready();
    let s = app.state();
    assert_eq!(s["notifications"]["setting"], "mine", "the default: {}", s["notifications"]);
    let machine = s["sidebar"]["machine"]["name"].as_str().unwrap().to_string();

    // Started by you (this machine's own socket: you, D26), idle.
    let docs = app.agent_in(&fake, "docs", &["title Deploy preview built and checked"]);
    let t = docs.terminal.clone();
    // Idle by its own report (its title), not the catalog's idle before it
    // reports: until then it is still asking whether the terminal takes
    // reports, and a line typed then is read as part of the answer.
    let s = app.until("docs idle in the agents section, reporting", |s| {
        section(s).into_iter().any(|a| {
            a["terminal"] == t.as_str() && a["group"] == "idle" && a["line"] == "Deploy preview built and checked"
        })
    });
    let address = section(&s).into_iter().find(|a| a["terminal"] == t.as_str()).unwrap()["address"].clone();
    let address = address.as_str().unwrap().to_string();
    let at = app.watch(t.as_str());
    app.input(json!([{"type": "focus", "focused": false}]));

    // It asks, the window unfocused: one, as notify-send is run.
    at.input("msg Asks to run the database migration\nask permission\n").unwrap();
    let s = app.until("a notification: docs needs you", |s| {
        showing(s, &t).is_some_and(|n| n["kind"] == "needs_you") && s["notifications"]["shown"] == 1
    });
    let note = showing(&s, &t).unwrap().clone();
    assert_eq!(note["title"], format!("{address} needs you"), "{note}");
    let body = format!("Asks to run the database migration\non {machine}");
    assert_eq!(note["body"], body.as_str(), "{note}");
    let first = notes.until_shown(1);
    assert_eq!(
        first.args,
        [
            "--app-name=Yori",
            "--print-id",
            "--action=default=Open",
            "--activation-token-fd=3",
            "--",
            &format!("{address} needs you"),
            body.as_str()
        ],
        "{first:?}"
    );
    keep_args(&first, "needs-you");

    // Clicked: its pane, opened and focused; nothing left to withdraw.
    notes.click(&first);
    notes.until_logged(&format!("clicked {}", first.id));
    app.until("the click went to its pane", |s| {
        focused(s).is_some_and(|p| p["terminal"] == t.as_str())
            && s["notifications"]["clicked"] == 1
            && showing(s, &t).is_none()
    });
    // (A window opened in the background never comes forward; the person
    // is still in another program.)
    assert_eq!(app.state()["window"]["focused"], false);

    // Answered with the window still unfocused: the turn ends unseen.
    at.input("y\n").unwrap();
    let s = app.until("docs finished", |s| {
        showing(s, &t).is_some_and(|n| n["kind"] == "finished") && s["notifications"]["shown"] == 2
    });
    assert_eq!(showing(&s, &t).unwrap()["title"], format!("{address} finished"));
    let second = notes.until_shown(2);
    assert!(!second.args.iter().any(|a| a.starts_with("--replace-id")), "nothing shown to replace: {second:?}");
    assert_eq!(
        second.args.last().map(String::as_str),
        Some(format!("Deploy preview built and checked\non {machine}").as_str())
    );
    keep_args(&second, "finished");
    // Viewed (the window focused on its tab): withdrawn, closing it.
    app.input(json!([{"type": "focus", "focused": true}]));
    app.until("viewing it withdrew it", |s| showing(s, &t).is_none() && s["notifications"]["withdrawn"] == 1);
    notes.until_logged(&format!("closed {}", second.id));

    // Viewed, a turn ending shows nothing.
    at.input("go\n").unwrap();
    app.until("the turn ended in front of them", |s| {
        super::agents::pane_showing(s, &t).is_some_and(|p| p["agent"]["turn"] == 2 && p["agent"]["state"] == "done")
    });
    let s = app.state();
    assert_eq!((s["notifications"]["shown"].clone(), showing(&s, &t)), (json!(2), None));

    // Asking with the window unfocused, then answered: working again
    // withdraws it (it moved on); the turn ending shows "finished".
    // Its turns slow from here, so working is listed on its own.
    app.input(json!([{"type": "focus", "focused": false}]));
    at.input("slow 1\nask permission\n").unwrap();
    app.until("docs needs you again", |s| showing(s, &t).is_some_and(|n| n["kind"] == "needs_you"));
    let third = notes.until_shown(3);
    at.input("y\n").unwrap();
    app.until("finished, after working withdrew the ask", |s| {
        showing(s, &t).is_some_and(|n| n["kind"] == "finished") && s["notifications"]["shown"] == 4
    });
    notes.until_logged(&format!("closed {}", third.id));
    let fourth = notes.until_shown(4);
    assert!(!fourth.args.iter().any(|a| a.starts_with("--replace-id")), "{fourth:?}");
    assert_eq!(app.state()["notifications"]["withdrawn"], 2);
    // Asking again straight from done: a newer one replaces it, its waiter
    // ended without closing it. (Once the app has the desktop's id for it.)
    app.until("the desktop's id for it", |s| {
        showing(s, &t).is_some_and(|n| n["desktop_id"].as_str() == Some(fourth.id.as_str()))
    });
    at.input("ask permission\n").unwrap();
    app.until("replaced by needs you", |s| {
        showing(s, &t).is_some_and(|n| n["kind"] == "needs_you") && s["notifications"]["shown"] == 5
    });
    let fifth = notes.until_shown(5);
    assert!(fifth.args.contains(&format!("--replace-id={}", fourth.id)), "{fifth:?}");
    assert_eq!(fifth.id, fourth.id, "the id it replaced");
    notes.until_logged(&format!("ended {}", fourth.id));
    assert!(!notes.log().contains(&format!("closed {}", fourth.id)), "replacing never closes: {:?}", notes.log());

    // The turn it asked after, seen on another of your devices (the
    // check's own client is this machine's socket, the same person):
    // withdrawn here.
    let s = app.state();
    let turn = super::agents::pane_showing(&s, &t).unwrap()["agent"]["turn"].as_u64().unwrap();
    at.seen(turn).unwrap();
    app.until("seen elsewhere withdrew it", |s| showing(s, &t).is_none() && s["notifications"]["withdrawn"] == 3);
    notes.until_logged(&format!("closed {}", fifth.id));

    // A helper of yours started to outlive its parent (a shell running
    // `yori run --outlive`): its turn ending while that parent runs is the
    // parent's to wait on, none; once the parent has ended, it shows
    // "finished" as any agent of yours.
    let lead = app.start_in("lead", None);
    let at_lead = app.watch(lead.terminal.as_str());
    let run = format!(
        "'{}' run --outlive --name helper -- '{fake}' status 'title Helper checks the build'\n",
        yori().display()
    );
    at_lead.input(run).unwrap();
    let client = app.client();
    let (h, helper_address) = wait_until(WAIT, "the helper idle on the daemon", || {
        client
            .sessions_now()
            .into_iter()
            .flat_map(|s| {
                let sname = s.name.clone();
                s.terminals.into_iter().map(move |t| (sname.clone(), t))
            })
            .find(|(_, t)| {
                t.parent.as_ref() == Some(&lead.terminal)
                    && t.agent.as_ref().and_then(|a| a.title.as_deref()) == Some("Helper checks the build")
                    && yori_client::agents::State::of_terminal(t) == Some(yori_client::agents::State::Idle)
            })
            .map(|(sname, t)| {
                let addr = format!("{sname}/{}", t.name);
                (t.id, addr)
            })
            .ok_or("waiting for helper")
    });
    // Typed into as an agent does (`yori send`), never driving it: a helper
    // you drive is yours to see finish.
    let send = |text: &str| {
        let sent = app
            .runtime
            .block_on(async { tokio::time::timeout(WAIT, client.send(h.as_str(), text.into(), true)).await });
        sent.expect("sent in time").expect("sent").expect("delivered");
    };
    send("go");
    wait_until(WAIT, "the helper finished, its parent running", || {
        match client.terminal(h.as_str()).and_then(|t| yori_client::agents::State::of_terminal(&t)) {
            Some(yori_client::agents::State::Finished) => Ok(()),
            other => Err(other),
        }
    });
    let s = app.state();
    assert_eq!((s["notifications"]["shown"].clone(), showing(&s, &h)), (json!(5), None), "its parent waits on it");
    // Its parent ends; the helper carries on, and its next turn ending shows.
    at_lead.input("exit\n").unwrap();
    wait_until(WAIT, "the helper's parent to end", || {
        match client.terminal(lead.terminal.as_str()).filter(|t| t.state == yori_client::TerminalState::Running) {
            Some(t) => Err(t.state),
            None => Ok(()),
        }
    });
    send("go again");
    let s = app.until("the helper finished, its parent ended", |s| {
        showing(s, &h).is_some_and(|n| n["kind"] == "finished") && s["notifications"]["shown"] == 6
    });
    assert_eq!(showing(&s, &h).unwrap()["title"], format!("{helper_address} finished"));
    let sixth = notes.until_shown(6);
    assert_eq!(sixth.args.last().map(String::as_str), Some(format!("Helper checks the build\non {machine}").as_str()));

    // The settings row, in Yori Dark and Light.
    settings_shots(&app);

    // An agent known only from its title (the stand-in, not reporting) that
    // rings the bell while not working needs you, notified while out of
    // view. Its bell is heard
    // where the app has a pane, so its tab is opened, then left.
    app.input(json!([{"type": "focus", "focused": false}]));
    let titled = app.start_in("titled", Some(&[fake.as_str()]));
    let b = titled.terminal.clone();
    let at_b = app.watch(b.as_str());
    at_b.input("wtitle ✳ Waiting for your answer\n").unwrap();
    app.show_session(&titled.session, &b);
    app.run("tab.select-1");
    let s = app.until("idle by its title", |s| {
        section(s).into_iter().any(|a| a["terminal"] == b.as_str() && a["group"] == "idle" && a["reports"] == false)
    });
    let row = section(&s).into_iter().find(|a| a["terminal"] == b.as_str()).unwrap();
    let b_address = row["address"].as_str().unwrap().to_string();
    let played = s["sounds"]["played"].as_u64().unwrap();
    at_b.input("bell\n").unwrap();
    let s = app.until("needs you by its bell, notified", |s| {
        group_of(s, &b).as_deref() == Some("needs you") && showing(s, &b).is_some_and(|n| n["kind"] == "bell_needs_you")
    });
    let note = showing(&s, &b).unwrap().clone();
    assert_eq!(note["title"], format!("yori-fake-agent in {b_address} needs you"), "{note}");
    let body = format!("Waiting for your answer\non {machine}");
    assert_eq!(note["body"], body.as_str(), "{note}");
    // Its bell sounded once, as ever: nothing more for the same event.
    assert_eq!(s["sounds"]["played"].as_u64(), Some(played + 1), "{}", s["sounds"]);
    let seventh = notes.until_shown(7);
    assert_eq!(seventh.args.last().map(String::as_str), Some(body.as_str()), "{seventh:?}");
    // Working again (a spinner in its title): withdrawn.
    at_b.input("wtitle ⠋ Working on it\n").unwrap();
    app.until("working, withdrawn", |s| group_of(s, &b).as_deref() == Some("working") && showing(s, &b).is_none());
    notes.until_logged(&format!("closed {}", seventh.id));
    // Ringing while working: still working, nothing shown.
    let bells = super::agents::pane_showing(&app.state(), &b).unwrap()["bells"].as_u64().unwrap();
    at_b.input("bell\n").unwrap();
    let s = app.until("rang while working", |s| {
        super::agents::pane_showing(s, &b).is_some_and(|p| p["bells"].as_u64() == Some(bells + 1))
    });
    assert_eq!((group_of(&s, &b).as_deref(), showing(&s, &b)), (Some("working"), None));
    // Waiting and ringing again, then its tab viewed: Idle, withdrawn.
    at_b.input("wtitle ✳ Waiting again\n").unwrap();
    app.until("idle again", |s| group_of(s, &b).as_deref() == Some("idle"));
    at_b.input("bell\n").unwrap();
    app.until("needs you again", |s| showing(s, &b).is_some_and(|n| n["kind"] == "bell_needs_you"));
    let eighth = notes.until_shown(8);
    app.show_session(&titled.session, &b);
    app.input(json!([{"type": "focus", "focused": true}]));
    app.until("viewed: idle, withdrawn", |s| group_of(s, &b).as_deref() == Some("idle") && showing(s, &b).is_none());
    notes.until_logged(&format!("closed {}", eighth.id));

    // A program's own (OSC 777 from a shell's printf), out of view: its
    // title over its text; a progress report (OSC 9;4) before it shows
    // nothing; no sound. Viewed: withdrawn.
    app.input(json!([{"type": "focus", "focused": false}]));
    let poster = app.start_in("poster", None);
    let p = poster.terminal.clone();
    let at_p = app.watch(p.as_str());
    app.show_session(&poster.session, &p);
    app.run("tab.select-1");
    let played = app.state()["sounds"]["played"].as_u64().unwrap();
    at_p.input("printf '\\033]9;4;1;50\\033\\\\'; printf '\\033]777;notify;Tests;All 812 passed\\033\\\\'\n").unwrap();
    let s = app.until("the program's own", |s| showing(s, &p).is_some_and(|n| n["kind"] == "program"));
    let note = showing(&s, &p).unwrap().clone();
    assert_eq!(note["title"], "Tests", "{note}");
    let body = note["body"].as_str().unwrap().to_string();
    assert!(body.starts_with("All 812 passed\n") && body.ends_with(&format!(" on {machine}")), "{note}");
    assert_eq!(s["notifications"]["shown"], 9, "the progress report showed none: {}", s["notifications"]);
    assert_eq!(s["sounds"]["played"].as_u64(), Some(played), "no sound for it");
    let ninth = notes.until_shown(9);
    assert_eq!(ninth.args[ninth.args.len() - 2..], ["Tests".to_string(), body.clone()], "{ninth:?}");
    // Clicked: its pane (a plain shell's, not an agent's), focused.
    notes.click(&ninth);
    notes.until_logged(&format!("clicked {}", ninth.id));
    app.until("the click went to the shell's pane", |s| {
        focused(s).is_some_and(|f| f["terminal"] == p.as_str())
            && s["notifications"]["clicked"] == 2
            && showing(s, &p).is_none()
    });
    // An OSC 9 (the stand-in's), its tab left: its address over its text;
    // viewing its tab withdraws it.
    app.run("tab.select-1");
    at_b.input("notify9 Tests are green\n").unwrap();
    let s = app.until("the stand-in's own", |s| showing(s, &b).is_some_and(|n| n["kind"] == "program"));
    let note = showing(&s, &b).unwrap().clone();
    assert_eq!(note["title"], b_address.as_str(), "{note}");
    assert_eq!(note["body"], format!("Tests are green\non {machine}").as_str(), "{note}");
    let tenth = notes.until_shown(10);
    app.show_session(&titled.session, &b);
    app.input(json!([{"type": "focus", "focused": true}]));
    app.until("viewed: withdrawn", |s| showing(s, &b).is_none());
    notes.until_logged(&format!("closed {}", tenth.id));
    app.input(json!([{"type": "focus", "focused": false}]));
    drop((at_b, at_p));

    // Off: none.
    app.edit_settings("cursor_blink = false\nnotify = \"off\"\n");
    app.until("notify off", |s| s["notifications"]["setting"] == "off");
    at.input("y\n").unwrap();
    app.until("answered", |s| group_of(s, &t).as_deref() == Some("finished"));
    at.input("ask permission\n").unwrap();
    app.until("docs needs you, no notification", |s| group_of(s, &t).as_deref() == Some("needs you"));
    let s = app.state();
    assert_eq!((s["notifications"]["shown"].clone(), showing(&s, &t)), (json!(10), None));
    assert_eq!(notes.shown().len(), 10);
    eprintln!("{}", json!({"check": "notifications", "log": notes.log(), "notifications": s["notifications"]}));
    drop((at, at_lead));
}

/// What run `shown` of the stand-in carried, for the owner:
/// `smoke-notifications-<label>.txt` in `YORI_SMOKE_SHOTS`.
fn keep_args(shown: &Shown, label: &str) {
    let Some(dir) = std::env::var_os("YORI_SMOKE_SHOTS").map(PathBuf::from) else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let text: String = shown.args.iter().map(|a| format!("{a:?}\n")).collect();
    std::fs::write(dir.join(format!("smoke-notifications-{label}.txt")), text).unwrap();
}

/// The settings tab's Agents & sounds section, in a 960 x 420 window: its
/// last row below the fold, out of reach, until the section scrolls to it
/// (End, the wheel); its "Notifications" row clicked, "All" is written
/// and applies, back at the top. In Yori Dark and Light, for the owner.
fn settings_shots(app: &Smoke) {
    let row = |s: &Value, label: &str| {
        let b = yori_automation::state::button(s, label).unwrap_or_else(|| panic!("no {label:?}"));
        rect(&b["rect"])
    };
    let reachable = |s: &Value, label: &str| {
        let r = row(s, label);
        r.3 > 20.0 && r.1 + r.3 <= s["window"]["height"].as_f64().unwrap()
    };
    app.run("settings.open");
    app.until("the settings tab", |s| s["focus"] == s["settings"]["tab"]);
    // Notifications are in Agents & sounds.
    app.click("Settings: Agents & sounds");
    let s = app.until("its Notifications row", |s| yori_automation::state::button(s, "Notifications: Mine").is_some());
    assert_eq!(s["window"]["height"], 420.0);
    let last = "Repeat agent sounds: Every time";
    assert!(!reachable(&s, last), "below the fold at first: {:?}", row(&s, last));
    // End: scrolled to the bottom, the last row in view.
    app.key("end");
    let s = app.until("scrolled to the end", |s| {
        s["settings"]["scroll"].as_f64().is_some_and(|y| y > 0.0) && reachable(s, last)
    });
    let bottom = s["settings"]["scroll"].as_f64().unwrap();
    // Home, then the wheel, the same.
    app.key("home");
    app.until("back at the top", |s| s["settings"]["scroll"] == 0.0);
    let page = row(&s, "Notifications: Mine");
    let (x, y) = (page.0 - 200.0, s["window"]["height"].as_f64().unwrap() / 2.0);
    app.input(json!([{"type": "scroll", "x": x, "y": y, "rows": 200}]));
    let s = app.until("wheeled to the end", |s| s["settings"]["scroll"].as_f64() == Some(bottom));
    assert!(reachable(&s, last));
    // In view, a row is clicked like any: written, and applied. (Its words
    // whole, a row whose control has no room beside them puts it under
    // them, so Notifications is back up at the top.)
    app.key("home");
    app.until("Notifications in view", |s| s["settings"]["scroll"] == 0.0 && reachable(s, "Notifications: All"));
    app.click("Notifications: All");
    app.until("notify all", |s| s["notifications"]["setting"] == "all");
    assert!(app.settings_file().contains("notify = \"all\""), "{}", app.settings_file());
    app.click("Notifications: Mine");
    app.until("notify mine again", |s| s["notifications"]["setting"] == "mine");
    app.keep_task_shot_away("smoke", "settings-dark");
    let r = app.try_run("theme.switch", &["light"]);
    assert_eq!(r["ok"], true, "{r}");
    app.until("Yori Light", |s| s["theme"]["name"] == "Yori Light");
    app.keep_task_shot_away("smoke", "settings-light");
    let r = app.try_run("theme.switch", &["dark"]);
    assert_eq!(r["ok"], true, "{r}");
    app.until("Yori Dark", |s| s["theme"]["name"] == "Yori Dark");
    app.run("pane.close");
}
