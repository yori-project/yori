//! The smoke checks of the app's part 2, on the smoke
//! suite's own framework (`smoke.rs`: [`Smoke`], its watchdog, its
//! display): `panebar`, `files` and `viewer`, `changes` and
//! `branch`, `catalog`, `connect` and `many`
//! (the bounds for many machines and sessions). Each records the numbers
//! of the perf budgets it measures as a JSON line (seen with
//! `--nocapture`); on Linux they are reported, not judged: the budgets are
//! the Mac's.
//!
//! Every repository is a scratch one in the check's own home folder, made
//! with git kept from this host's settings ([`GIT_ENV`]); every program a
//! check starts is the shell, a stand-in, or `yori` itself.

use super::*;

/// The pane that shows terminal `t`.
fn pane_of<'a>(s: &'a Value, t: &TerminalId) -> Option<&'a Value> {
    s["panes"].as_array()?.iter().find(|p| p["terminal"] == t.as_str())
}

/// A JSON array of strings, as strings.
pub(super) fn strs(v: &Value) -> Vec<&str> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default()
}

/// What git is run with by [`Smoke::sh`]: the same author and dates on
/// every run, and never this host's settings.
const GIT_ENV: [(&str, &str); 8] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_SYSTEM", "/dev/null"),
    ("GIT_AUTHOR_NAME", "alice"),
    ("GIT_AUTHOR_EMAIL", "alice@example.invalid"),
    ("GIT_COMMITTER_NAME", "alice"),
    ("GIT_COMMITTER_EMAIL", "alice@example.invalid"),
    ("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z"),
    ("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z"),
];

/// A repository on `main`: `notes.txt`, four lines over two commits.
const REPO: &str = "git init -q -b main && printf 'one\\ntwo\\nthree\\n' > notes.txt && git add -A && \
                    git commit -qm first && printf 'four\\n' >> notes.txt && git commit -qam second";

/// `cd` to `folder` in a plain shell, then report it as a shell set up for
/// it does (OSC 7): the daemon lists a terminal's folder from that, else
/// where it started. A line to type.
fn cd(folder: &str) -> String {
    format!("cd {folder} && printf '\\033]7;file://localhost%s\\007' \"$PWD\"\n")
}

/// The order the pieces of a narrow pane's bar drop in.
const DROP_ORDER: [&str; 10] =
    ["bell", "cropped", "folder", "diff", "members", "ports", "branch", "invite", "zoom", "split"];

/// Whether `dropped` is in [`DROP_ORDER`].
fn in_drop_order(dropped: &[&str]) -> bool {
    let at: Vec<Option<usize>> = dropped.iter().map(|d| DROP_ORDER.iter().position(|o| o == d)).collect();
    at.iter().all(Option::is_some) && at.windows(2).all(|w| w[0] < w[1])
}

/// The `q` quantile of `ms`.
fn quantile(ms: &[f64], q: f64) -> f64 {
    let mut ms = ms.to_vec();
    ms.sort_by(|a, b| a.total_cmp(b));
    if ms.is_empty() { 0.0 } else { ms[((ms.len() - 1) as f64 * q).round() as usize] }
}

impl Smoke {
    /// This machine's name, as the sidebar shows it (what commands name it by).
    pub(super) fn local_name(&self) -> String {
        self.state()["sidebar"]["machine"]["name"].as_str().expect("this machine's name").to_string()
    }

    /// Set `key` in the environment the app, its daemon and `yori` get,
    /// in place of what it was.
    pub(super) fn set_env(&mut self, key: &str, value: &str) {
        self.env.retain(|(k, _)| k != key);
        self.env.push((key.into(), value.into()));
    }

    /// The home folder its shells start in (`$HOME`).
    pub(super) fn h(&self) -> PathBuf {
        self.root.join("h")
    }

    /// Run `script` with `/bin/sh` in `dir` of this check's home folder
    /// (made first), as the person would at the command line there, git
    /// kept to scratch settings ([`GIT_ENV`]). What it printed; it must
    /// succeed within a minute.
    pub(super) fn sh(&self, dir: &str, script: &str) -> String {
        let at = self.h().join(dir);
        std::fs::create_dir_all(&at).unwrap();
        let mut child = Command::new("/bin/sh")
            .args(["-c", script])
            .current_dir(&at)
            .env_clear()
            .env("HOME", self.h())
            .env("PATH", "/usr/bin:/bin")
            .env("LANG", "C.UTF-8")
            .envs(GIT_ENV)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("running /bin/sh");
        let started = Instant::now();
        while child.try_wait().unwrap().is_none() {
            if started.elapsed() > 6 * WAIT {
                let _ = child.kill();
                panic!("`{script}` didn't finish");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let out = child.wait_with_output().unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success(), "`{script}` failed ({}): {said}", out.status);
        said
    }

    /// Start `command` (the shell when `None`) in a new session in
    /// `folder` of this check's home folder, from the other client.
    pub(super) fn start_in(&mut self, folder: &str, command: Option<&[&str]>) -> yori_client::Started {
        let folder = self.h().join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let what = StartTerminal {
            session: None,
            folder: Some(folder),
            command: command.map(|c| c.iter().map(|a| a.to_string()).collect()),
            size: Size::new(80, 24),
            keep: Some(false),
            conversation: None,
        };
        let client = self.client();
        let started = self.runtime.block_on(async { tokio::time::timeout(WAIT, client.start(what)).await });
        started.expect("started in time").expect("started")
    }

    /// A shell started in `folder` (of the home folder) in a session of its
    /// own, opened here in a tab and at a prompt: its terminal.
    pub(super) fn open_in(&mut self, folder: &str) -> TerminalId {
        let started = self.start_in(folder, None);
        // Once the app has heard of the session (its daemon's event).
        wait_until(WAIT, "the app to open the session", || {
            let r = self.try_run("session.open", &[started.session.as_str()]);
            if r["ok"] == true {
                return Ok(());
            }
            assert!(r["error"].as_str().is_some_and(|e| e.starts_with("no session")), "{r}");
            Err(r)
        });
        let t = started.terminal.clone();
        self.until("the session's shell in a pane, at a prompt", |s| {
            focused(s).is_some_and(|p| p["terminal"] == t.as_str() && p["state"] == "running" && shows(p, "$"))
        });
        started.terminal
    }

    /// A shot of the window now, read back: its pixels and its scale.
    pub(super) fn pixels_now(&self, label: &str) -> ((u32, u32, Vec<u8>), f64) {
        let s = self.state();
        let path = self.shot(label).expect("a shot of the window");
        let shot = pixels(&path);
        let _ = std::fs::remove_file(&path);
        (shot, s["window"]["scale"].as_f64().unwrap_or(1.0))
    }
}

/// How many pixels of `shot` (at `scale`) in the logical rectangle `r`
/// (x, y, width, height) are within `tolerance` of `colour` in each channel.
pub(super) fn pixels_near(
    shot: &(u32, u32, Vec<u8>),
    scale: f64,
    r: (f64, f64, f64, f64),
    colour: [u8; 3],
    tolerance: i32,
) -> usize {
    let (x0, y0) = ((r.0 * scale).max(0.0) as u32, (r.1 * scale).max(0.0) as u32);
    let (x1, y1) = (((r.0 + r.2) * scale) as u32, ((r.1 + r.3) * scale) as u32);
    let mut n = 0;
    for y in y0..y1.min(shot.1) {
        for x in x0..x1.min(shot.0) {
            let i = ((y * shot.0 + x) * 4) as usize;
            if (0..3).all(|c| (shot.2[i + c] as i32 - colour[c] as i32).abs() <= tolerance) {
                n += 1;
            }
        }
    }
    n
}

/// A colour dulled as the pane bar and the tabs dull a program's mark: 63% of
/// its saturation (towards its grey) and
/// 72.5% of its brightness.
fn dulled(c: [u8; 3]) -> [u8; 3] {
    let grey = 0.299 * c[0] as f64 + 0.587 * c[1] as f64 + 0.114 * c[2] as f64;
    let f = |x: u8| ((grey + (x as f64 - grey) * 0.63) * 0.725).round().clamp(0.0, 255.0) as u8;
    [f(c[0]), f(c[1]), f(c[2])]
}

#[test]
fn a_mark_is_dulled_as_the_boards_placeholder() {
    // The board's sidebar placeholder `#D9775A` on `#2A0E05` is `#8A5E50`
    // on `#1A0B06` in its pane bar.
    let near = |a: [u8; 3], b: [u8; 3]| (0..3).all(|i| (a[i] as i32 - b[i] as i32).abs() <= 2);
    assert!(near(dulled([0xD9, 0x77, 0x5A]), [0x8A, 0x5E, 0x50]), "{:?}", dulled([0xD9, 0x77, 0x5A]));
    assert!(near(dulled([0x2A, 0x0E, 0x05]), [0x1A, 0x0B, 0x06]), "{:?}", dulled([0x2A, 0x0E, 0x05]));
    assert!(in_drop_order(&["folder", "diff", "branch"]) && !in_drop_order(&["diff", "folder"]));
}

/// Pane bar: a shell
/// in a scratch repository shows the terminal icon, its title, its folder,
/// the branch and the diff, read on its machine and nothing dropped; an
/// edit in the pane is read again once its output is quiet; out of the
/// repository the branch and diff go; who drives when it isn't this pane.
/// Narrowed width by width (a divider dragged), pieces drop whole in
/// [`DROP_ORDER`], never fewer as it narrows, the folder first; zoom fills the tab
/// with the focused pane, its terminal at that size, until zoomed again or
/// another pane is focused.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn panebar() {
    // Wide enough for the whole bar's pills beside a split.
    let mut app = Smoke::with_settings("panebar", Some("cursor_blink = false\n"), (1240.0, 640.0), &[]);
    app.until_ready();
    // Three lines added and one taken away.
    app.sh(
        "api",
        &format!("{REPO} && printf 'a\\nb\\nc\\n' >> notes.txt && tail -n +2 notes.txt > n && mv n notes.txt"),
    );
    let t = app.open_in("api");
    let bar = |s: &Value| pane_of(s, &t).map(|p| p["bar"].clone()).unwrap_or(Value::Null);
    let s = app.until("its bar: the terminal icon, a title, ~/api, main, +3 −1, nothing dropped", |s| {
        let b = bar(s);
        b["icon"]["kind"] == "terminal"
            && b["title"].as_str().is_some_and(|t| !t.is_empty())
            && b["folder"].as_str().is_some_and(|f| f.ends_with("api"))
            && b["branch"] == "main"
            && b["diff"]["added"] == 3
            && b["diff"]["removed"] == 1
            && b["dropped"].as_array().is_some_and(|d| d.is_empty())
            && b["zoomed"] == false
            && b["zoomable"] == false
            && b["driver"].is_null()
    });
    // The branch opens the switcher and the diff the changes view.
    let labels = yori_automation::state::labels(&s);
    // One pane in its tab: no zoom button.
    assert!(!labels.iter().any(|l| l.starts_with("Zoom")), "{labels:?}");
    // The branch between its icon and its chevron.
    app.keep_shot("bar");
    assert!(labels.contains(&"Switch branch from main"), "{labels:?}");
    assert!(labels.contains(&"Show changes"), "{labels:?}");
    // Live: an edit in the pane is read again once its output is quiet.
    app.type_text("echo more >> notes.txt\n");
    app.until("+4 −1 after the edit", |s| bar(s)["diff"]["added"] == 4 && bar(s)["diff"]["removed"] == 1);
    // Out of the repository: no branch, no diff, and nothing said.
    app.type_text(&cd("/"));
    app.until("no branch or diff outside it", |s| {
        let b = bar(s);
        b["folder"] == "/" && b["branch"].is_null() && b["diff"].is_null()
    });
    assert!(app.state()["message"].is_null());
    app.type_text(&cd("\"$HOME/api\""));
    app.until("back in api: main, +4 −1", |s| bar(s)["branch"] == "main" && bar(s)["diff"]["added"] == 4);
    // Who drives, when it isn't this pane: another person (Kai, an editor
    // of the session, handed control: D26).
    let p = pane_of(&app.state(), &t).unwrap().clone();
    let cells = Size::new(p["cells"]["cols"].as_u64().unwrap() as u16, p["cells"]["rows"].as_u64().unwrap() as u16);
    let session = yori_client::SessionId::new(p["session"].as_str().unwrap());
    let (kai, here) = app.add_member_here("kai", &session, yori_client::Role::Editor);
    let attachment = app.peers[kai].watch_on_at(&here, &t, cells, true);
    app.hand_over("kai");
    app.until("kai driving, on its bar", |s| bar(s)["driver"].as_str().is_some_and(|d| d.starts_with("kai drives")));
    // ⌘J takes it back (an owner takes); with Kai still here, the bar
    // says so, and once he goes it says nothing again.
    app.key("cmd-j");
    app.until("this pane driving again", |s| {
        pane_of(s, &t).is_some_and(|p| p["driving"] == true) && bar(s)["driver"] == "you drive · hand back"
    });
    drop(attachment);
    app.until("alone again: no driver on the bar", |s| bar(s)["driver"].is_null());

    // Narrow: a long title (shortens first to its least share, then pieces
    // drop), a split, then its divider dragged left, width by width.
    app.type_text("printf '\\033]2;%s\\007' the-title-of-a-pane-bar-check; clear\n");
    app.until("the long title", |s| bar(s)["title"] == "the-title-of-a-pane-bar-check");
    app.run("pane.split-right");
    let s = app.until("two panes", |s| shown(s).len() == 2 && focused(s).is_some_and(|p| p["state"] == "running"));
    let left = pane_of(&s, &t).unwrap()["id"].as_str().unwrap().to_string();
    let right = focused(&s).unwrap()["id"].as_str().unwrap().to_string();
    // Two: each has its zoom button, where there's room for it.
    for p in [&left, &right] {
        assert_eq!(pane(&s, p).unwrap()["bar"]["zoomable"], true, "{}", pane(&s, p).unwrap()["bar"]);
    }
    app.run("pane.previous");
    let mut seen: Vec<(f64, Vec<String>)> = Vec::new();
    // (The window's 1240 px leave the two about 960: the right one keeps
    // its 20 columns at 640.)
    for want in [640.0, 560.0, 480.0, 420.0, 380.0, 340.0, 300.0, 260.0, 230.0, 200.0] {
        let s = app.state();
        let a = rect(&pane(&s, &left).unwrap()["rect"]);
        let (gap, y) = (a.0 + a.2 + 3.0, a.1 + a.3 / 2.0);
        let to = a.0 + want + 3.0;
        // Past the double-click time since the last drag, which a second
        // press on the divider would be (and even the panes).
        std::thread::sleep(yori_proto::timers::get().double_click + Duration::from_millis(50));
        app.input(json!([
            {"type": "pointer", "action": "down", "x": gap, "y": y},
            {"type": "pointer", "action": "move", "x": to, "y": y},
            {"type": "pointer", "action": "up", "x": to, "y": y},
        ]));
        let s = app.state();
        let p = pane(&s, &left).unwrap();
        let width = rect(&p["rect"]).2;
        let dropped: Vec<String> = strs(&p["bar"]["dropped"]).iter().map(|d| d.to_string()).collect();
        let d: Vec<&str> = dropped.iter().map(String::as_str).collect();
        assert!(in_drop_order(&d), "at {width} px the bar dropped {d:?}, not in the drop order");
        if let Some((w, before)) = seen.last() {
            assert!(width <= *w + 1.0, "the pane didn't narrow: {w} → {width}");
            assert!(d.len() >= before.len(), "narrower ({w} → {width} px) dropped fewer: {before:?} → {d:?}");
        }
        seen.push((width, dropped));
    }
    eprintln!("{}", json!({"check": "panebar", "dropped_by_width": seen}));
    let (narrowest, dropped) = seen.last().unwrap();
    assert_eq!(dropped.first().map(String::as_str), Some("folder"), "the folder drops first, at {narrowest} px");
    for piece in ["diff", "branch", "invite", "zoom", "split"] {
        assert!(dropped.iter().any(|d| d == piece), "at {narrowest} px {piece} had dropped too: {dropped:?}");
    }
    assert!(seen[0].1.is_empty(), "at {} px nothing drops: {:?}", seen[0].0, seen[0].1);

    // Zoom: the focused pane fills the tab, its terminal at that size.
    let s = app.state();
    let before = (rect(&pane(&s, &left).unwrap()["rect"]), rect(&pane(&s, &right).unwrap()["rect"]));
    let cols = pane(&s, &left).unwrap()["size"]["cols"].as_u64().unwrap();
    app.run("pane.zoom");
    let s = app.until("the left pane zoomed, filling the tab", |s| {
        s["zoomed"] == left.as_str()
            && pane(s, &left).is_some_and(|p| {
                p["bar"]["zoomed"] == true
                    && p["bar"]["dropped"].as_array().is_some_and(|d| d.is_empty())
                    && p["size"]["cols"].as_u64().is_some_and(|c| c > cols)
            })
            && pane(s, &right).is_some_and(|p| p["rect"].is_null())
    });
    let z = rect(&pane(&s, &left).unwrap()["rect"]);
    assert!(
        (z.0 - before.0.0).abs() < 1.0 && (z.0 + z.2 - (before.1.0 + before.1.2)).abs() < 1.0,
        "zoomed {z:?}, not the whole of {before:?}"
    );
    assert!(yori_automation::state::labels(&s).iter().any(|l| l.starts_with("Zoom back")), "its button says so");
    // Again: both back where they were.
    app.run("pane.zoom");
    let s =
        app.until("not zoomed", |s| s["zoomed"].is_null() && pane(s, &right).is_some_and(|p| p["rect"].is_object()));
    assert_eq!(rect(&pane(&s, &left).unwrap()["rect"]), before.0);
    assert_eq!(pane(&s, &left).unwrap()["bar"]["zoomed"], false);
    // Another pane focused ends it too.
    app.run("pane.zoom");
    app.until("zoomed", |s| s["zoomed"] == left.as_str());
    app.run("pane.next");
    app.until("not zoomed once the other pane is focused", |s| s["zoomed"].is_null() && s["focus"] == right.as_str());
}

/// The folder tree's rows of `machine` (its id) whose path is in `folder`
/// (from home; "" for home itself), as the sidebar lists them.
fn tree_rows<'a>(s: &'a Value, machine: &str, folder: &str) -> Vec<&'a Value> {
    s["sidebar"]["files"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter(|r| r["machine"] == machine && r["depth"].as_u64().is_some_and(|d| d >= 1))
                .filter(|r| {
                    let path = r["path"].as_str().unwrap_or("");
                    match r["kind"].as_str() {
                        // A note's and "N more"'s path is their folder's.
                        Some("note") | Some("more") => path == folder,
                        _ => Path::new(path).parent().is_some_and(|p| p == Path::new(folder)),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The names of `rows` that are entries (not notes or "N more").
fn entry_names<'a>(rows: &[&'a Value]) -> Vec<&'a str> {
    rows.iter().filter(|r| r["kind"] == "folder" || r["kind"] == "file").filter_map(|r| r["name"].as_str()).collect()
}

/// Files: this
/// machine's folders, shown, list its home as its daemon reads it: folders first, then files, each by name, hidden ones only
/// once shown; a folder expands under it; a folder of 12 000 entries says
/// it shows 10 000 of more, draws 500 rows and "N more", which opens the
/// rest; read again when the window gains focus and on Refresh; at most 64
/// folders expanded, the oldest collapsing; a folder's "New terminal tab
/// here" and "Pin", and a file clicked opening a viewer tab.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn files() {
    let app = Smoke::with_settings("files", Some("cursor_blink = false\n"), (960.0, 640.0), &[]);
    let s = app.until_ready();
    let me = app.local_name();
    let id = s["sidebar"]["machines"][0]["id"].as_str().unwrap().to_string();
    let h = app.h();
    for dir in ["src/util", "docs", ".hidden-dir"] {
        std::fs::create_dir_all(h.join(dir)).unwrap();
    }
    for (file, text) in [("src/main.rs", "fn main() {}\n"), ("src/lib.rs", "\n"), ("b.txt", "b\n"), ("a.txt", "a\n")] {
        std::fs::write(h.join(file), text).unwrap();
    }
    std::fs::write(h.join(".secret"), "s\n").unwrap();
    // 12 000 entries: past the daemon's 10 000.
    std::fs::create_dir_all(h.join("big")).unwrap();
    for i in 0..12_000 {
        std::fs::write(h.join(format!("big/f{i:05}")), "").unwrap();
    }
    // 64 folders, to expand at once (with src, 65).
    for i in 0..64 {
        std::fs::create_dir_all(h.join(format!("many/d{i:02}"))).unwrap();
    }
    // Hidden until shown, this machine's too; shown, its home's contents at
    // once (no "~ (all folders)" to expand): folders first, then files, by
    // name; no hidden ones.
    let s = app.until("this machine's folders hidden", |s| s["sidebar"]["machines"][0]["folders"] == false);
    assert!(tree_rows(&s, &id, "").is_empty(), "home listed while its folders are hidden");
    app.click(&format!("Show folders on {me}"));
    let s = app.until("home listed", |s| entry_names(&tree_rows(s, &id, "")).contains(&"src"));
    assert!(!s["sidebar"]["files"].as_array().unwrap().iter().any(|r| r["name"] == "~"), "no ~ row");
    let names = entry_names(&tree_rows(&s, &id, ""));
    assert_eq!(names, ["big", "docs", "many", "src", "a.txt", "b.txt"], "home's rows");
    let kinds: Vec<&str> = tree_rows(&s, &id, "").iter().filter_map(|r| r["kind"].as_str()).collect();
    assert_eq!(kinds, ["folder", "folder", "folder", "folder", "file", "file"]);
    // Hidden ones, once shown (this device's own toggle), then hidden again.
    app.run_with("folder.hidden", &[&me]);
    let s = app.until("hidden entries shown", |s| entry_names(&tree_rows(s, &id, "")).contains(&".secret"));
    // (Besides what the app's own libraries keep in this home, `.cache`.)
    let ours = [".hidden-dir", "big", "docs", "many", "src", ".profile", ".secret", "a.txt", "b.txt"];
    let names: Vec<&str> = entry_names(&tree_rows(&s, &id, "")).into_iter().filter(|n| ours.contains(n)).collect();
    assert_eq!(names, ours, "with hidden");
    app.run_with("folder.hidden", &[&me]);
    app.until("hidden again", |s| !entry_names(&tree_rows(s, &id, "")).contains(&".secret"));
    // A folder expands under it.
    app.click(&format!("Folder src on {me}"));
    let s = app.until("src listed", |s| entry_names(&tree_rows(s, &id, "src")).contains(&"main.rs"));
    assert_eq!(entry_names(&tree_rows(&s, &id, "src")), ["util", "lib.rs", "main.rs"]);
    let src = tree_rows(&s, &id, "src");
    assert!(src.iter().all(|r| r["depth"] == 2), "src's rows one deeper: {src:?}");

    // 12 000 entries: cut at 10 000 and said so; 500 rows, then "N more".
    app.run_with("folder.toggle", &[&me, "big"]);
    let s = app.until("big listed", |s| tree_rows(s, &id, "big").len() > 1);
    let big = tree_rows(&s, &id, "big");
    let notes: Vec<&str> = big.iter().filter(|r| r["kind"] == "note").filter_map(|r| r["note"].as_str()).collect();
    assert_eq!(notes, ["showing 10 000 of more"], "{notes:?}");
    assert_eq!(entry_names(&big).len(), 500, "500 rows drawn");
    let more: Vec<&&Value> = big.iter().filter(|r| r["kind"] == "more").collect();
    assert_eq!(more.len(), 1);
    assert_eq!(more[0]["more"], 9_500, "{}", more[0]);
    let label = yori_automation::state::labels(&s)
        .into_iter()
        .find(|l| l.starts_with("Show ") && l.ends_with(&format!(" in big on {me}")))
        .map(str::to_string);
    // "N more" opens the rest (scrolled to it, if need be, by its command's row).
    match label {
        Some(l) => app.click(&l),
        None => {
            // Off screen: scroll the sidebar to the end, where it is drawn.
            let s = app.state();
            let side = rect(&s["sidebar"]["machines"][0]["rect"]);
            app.input(json!([{"type": "scroll", "x": side.0 + 40.0, "y": side.1 + 40.0, "rows": 5000}]));
            let l = yori_automation::state::labels(&app.state())
                .into_iter()
                .find(|l| l.starts_with("Show ") && l.ends_with(&format!(" in big on {me}")))
                .map(str::to_string)
                .unwrap_or_else(|| {
                    let s = app.state();
                    panic!(
                        "big's \"N more\" isn't drawn at the end: {} rows of big, scrolled {}, buttons {:?}",
                        tree_rows(&s, &id, "big").len(),
                        s["sidebar"]["scroll"],
                        yori_automation::state::labels(&s)
                    )
                });
            app.click(&l);
        }
    }
    let s = app.until("big's every row", |s| entry_names(&tree_rows(s, &id, "big")).len() == 10_000);
    assert!(tree_rows(&s, &id, "big").iter().all(|r| r["kind"] != "more"), "no \"N more\" once opened");
    app.run_with("folder.toggle", &[&me, "big"]);
    app.until("big collapsed", |s| tree_rows(s, &id, "big").is_empty());
    // Back to the top: only expanded folders on screen are read again.
    let s = app.state();
    let side = s["window"]["sidebar"]["width"].as_f64().unwrap() / 2.0;
    app.input(json!([{"type": "scroll", "x": side, "y": 200.0, "rows": -5000}]));
    app.until("the sidebar at its top", |s| s["sidebar"]["scroll"].as_f64() == Some(0.0));

    // Read again when the window gains focus, and on Refresh; never by itself.
    std::fs::write(h.join("src/new.rs"), "\n").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(!entry_names(&tree_rows(&app.state(), &id, "src")).contains(&"new.rs"), "read again on no timer");
    app.input(json!([{"type": "focus", "focused": true}]));
    app.until("new.rs after focus", |s| entry_names(&tree_rows(s, &id, "src")).contains(&"new.rs"));
    std::fs::write(h.join("src/other.rs"), "\n").unwrap();
    app.run("folder.refresh");
    app.until("other.rs after Refresh", |s| entry_names(&tree_rows(s, &id, "src")).contains(&"other.rs"));

    // At most 64 folders expanded: the 65th collapses the oldest (src).
    app.run_with("folder.toggle", &[&me, "many"]);
    app.until("many listed", |s| entry_names(&tree_rows(s, &id, "many")).len() == 64);
    for i in 0..63 {
        app.run_with("folder.toggle", &[&me, &format!("many/d{i:02}")]);
    }
    let s = app.until("65 asked, 64 expanded", |s| {
        let expanded = s["sidebar"]["files"]
            .as_array()
            .map(|r| {
                r.iter().filter(|r| r["machine"] == id.as_str() && r["expanded"] == true && r["depth"] != 0).count()
            })
            .unwrap_or(0);
        expanded == 64
    });
    assert!(tree_rows(&s, &id, "src").is_empty(), "src, the oldest expanded, collapsed");
    app.run_with("folder.toggle", &[&me, "many"]);

    // A folder's "New terminal tab here", and "Pin".
    app.run_with("folder.new-terminal", &[&me, "docs"]);
    app.until("a terminal tab in docs", |s| {
        focused(s).is_some_and(|p| p["state"] == "running" && p["folder"].as_str().is_some_and(|f| f.ends_with("docs")))
    });
    app.run_with("pin.add", &[&me, "docs"]);
    let s = app.until("docs pinned, drawn", |s| {
        s["sidebar"]["pins"].as_array().is_some_and(|p| {
            p.iter().any(|p| p["folder"] == "docs" && p["machine"] == id.as_str() && p["rect"].is_object())
        })
    });
    // Hovered, a pin shows it drags: the open hand.
    let pin = s["sidebar"]["pins"].as_array().unwrap().iter().find(|p| p["folder"] == "docs").unwrap().clone();
    let (px, py, _, ph) = rect(&pin["rect"]);
    app.input(json!([{"type": "pointer", "action": "move", "x": px + 60.0, "y": py + ph / 2.0}]));
    let s = app.state();
    assert_eq!(s["window"]["cursor"], "grab", "{}", s["window"]);
    // Clicked, the pin shows its files under it and opens no tab; with the
    // folders hidden, the machine's row has no button for hidden files.
    let tabs = |s: &Value| s["tabs"].as_array().map_or(0, Vec::len);
    let before = tabs(&s);
    app.run_with("machine.folders", &[&me]);
    app.click(&format!("Pin docs on {me}: show its files"));
    let s = app.until("docs' files drawn under its pin", |s| {
        s["sidebar"]["files"]
            .as_array()
            .is_some_and(|r| r.iter().any(|r| r["pin"] == pin["id"] && r["kind"] == "note" && r["note"] == "empty"))
    });
    assert_eq!(tabs(&s), before, "a pin's click opens no tab");
    assert!(
        !yori_automation::state::labels(&s).contains(&format!("Show hidden files on {me}").as_str()),
        "hidden-files toggle moved off the machine header into the sidebar right-click menu"
    );
    // Its menu shows and hides the hidden files of the machine's trees.
    let dotfile = |s: &Value| {
        s["sidebar"]["files"]
            .as_array()
            .is_some_and(|r| r.iter().any(|r| r["pin"] == pin["id"] && r["name"] == ".draft"))
    };
    std::fs::write(app.h().join("docs/.draft"), "").unwrap();
    app.run("folder.refresh");
    app.pick_from_pin(&pin["id"], "Show hidden files");
    app.until("docs' hidden file shown", dotfile);
    app.pick_from_pin(&pin["id"], "Hide hidden files");
    app.until("docs' hidden file hidden again", |s| !dotfile(s));
    app.click(&format!("Pin docs on {me}: hide its files"));
    app.until("docs' files hidden", |s| {
        s["sidebar"]["files"].as_array().is_some_and(|r| !r.iter().any(|r| r["pin"] == pin["id"]))
    });
    app.run_with("machine.folders", &[&me]);
    // A file clicked: a viewer tab.
    app.run_with("folder.toggle", &[&me, "src"]);
    app.until("src listed again", |s| entry_names(&tree_rows(s, &id, "src")).contains(&"main.rs"));
    app.click(&format!("File main.rs on {me}"));
    app.until("main.rs in a viewer tab", |s| {
        s["viewer"]["path"] == "src/main.rs"
            && s["tabs"].as_array().is_some_and(|t| t.iter().any(|t| t["kind"] == "viewer" && t["shown"] == true))
    });
}

impl Smoke {
    /// Run a command by id with `args`; it must succeed.
    pub(crate) fn run_with(&self, id: &str, args: &[&str]) {
        let r = self.try_run(id, args);
        assert_eq!(r["ok"], true, "`do {id} {args:?}`: {r}");
    }

    /// Right-click the pin `id` in the sidebar, and click `item` in the menu
    /// that opens.
    fn pick_from_pin(&self, id: &Value, item: &str) {
        let s = self.state();
        let pin = s["sidebar"]["pins"].as_array().unwrap().iter().find(|p| &p["id"] == id).unwrap();
        let (x, y, _, h) = rect(&pin["rect"]);
        self.input(json!([{"type": "pointer", "action": "click", "button": "right", "x": x + 24.0, "y": y + h / 2.0}]));
        self.until("the pin's menu open", |s| s["sidebar"]["menu"]["on"] == "pin");
        self.click(item);
        self.until("the menu closed", |s| s["sidebar"]["menu"].is_null());
    }
}

/// Viewer: a source file
/// highlighted and read-only; a Dockerfile highlighted, and an ignore file
/// beside it not; a 9 MiB file whole, plain; a binary file
/// said so with nothing drawn; Latin-1 bytes as UTF-8 with U+FFFD, said so;
/// UTF-16 with a byte-order mark read as such; a 20 000 character line cut at
/// 10 000; control characters shown escaped; find;
/// Reload and showing the tab again read it again, an unchanged one
/// keeping its stamp; the wheel scrolls it; at most 32 viewer tabs, the
/// least recently shown closing.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn viewer() {
    let app = Smoke::with_settings("viewer", Some("cursor_blink = false\n"), (960.0, 640.0), &[]);
    app.until_ready();
    let me = app.local_name();
    let v = app.h().join("v");
    std::fs::create_dir_all(&v).unwrap();
    std::fs::write(v.join("main.rs"), "fn main() {\n    println!(\"hi\");\n}\n").unwrap();
    // 9 MiB of short lines.
    let line = "a line of the nine mebibyte file, for the viewer\n";
    let nine: String = line.repeat((9 << 20) / line.len() + 1);
    std::fs::write(v.join("nine.log"), &nine).unwrap();
    std::fs::write(v.join("logo.bin"), [0u8, 159, 146, 150, 0, 1, 2]).unwrap();
    std::fs::write(v.join("latin1.txt"), b"caf\xe9 cr\xe8me\n").unwrap();
    let utf16: Vec<u8> =
        [0xFF, 0xFE].into_iter().chain("h\u{e9}llo\nw\u{f6}rld\n".encode_utf16().flat_map(u16::to_le_bytes)).collect();
    std::fs::write(v.join("utf16.txt"), utf16).unwrap();
    std::fs::write(v.join("long.txt"), format!("{}\nshort\n", "x".repeat(20_000))).unwrap();
    std::fs::write(v.join("ctrl.txt"), b"a\x01b\x1b[31mc\n").unwrap();
    let open = |app: &Smoke, file: &str| app.run_with("file.open", &[&me, &format!("v/{file}")]);
    let viewing =
        |s: &Value, file: &str| s["viewer"]["path"] == format!("v/{file}").as_str() && s["viewer"]["state"] == "shown";

    open(&app, "main.rs");
    let s = app.until("main.rs shown, highlighted", |s| viewing(s, "main.rs") && s["viewer"]["highlighted"] == true);
    let viewer = &s["viewer"];
    assert_eq!(viewer["read_only"], false);
    assert_eq!(viewer["dirty"], false);
    assert_eq!(viewer["language"], "rust", "{viewer}");
    assert_eq!(strs(&viewer["rows"])[..3], ["fn main() {", "    println!(\"hi\");", "}"]);
    assert_eq!(viewer["encoding"], "utf-8");
    assert!(strs(&viewer["notes"]).is_empty(), "{viewer}");
    let tab = s["tabs"].as_array().unwrap().iter().find(|t| t["kind"] == "viewer").unwrap().clone();
    assert_eq!(tab["title"], "main.rs", "{tab}");
    // Find.
    app.run_with("viewer.find", &["println"]);
    app.until("println found", |s| s["viewer"]["find"]["matches"] == 1);

    // Reload: an unchanged file keeps its stamp; a changed one is read again.
    let (stamp, reads) = {
        let s = app.state();
        (s["viewer"]["stamp"].clone(), s["viewer"]["reads"].as_u64().unwrap())
    };
    app.run("viewer.reload");
    let s = app.until("read again, unchanged", |s| s["viewer"]["reads"].as_u64().is_some_and(|n| n > reads));
    assert_eq!(s["viewer"]["stamp"], stamp, "an unchanged file keeps its stamp");
    std::fs::write(v.join("main.rs"), "fn main() {\n    println!(\"hi\");\n}\n// changed\n").unwrap();
    app.run("viewer.reload");
    app.until("main.rs read again on Reload", |s| strs(&s["viewer"]["rows"]).contains(&"// changed"));
    // Showing its tab again reads it again.
    std::fs::write(v.join("main.rs"), "fn main() {}\n// again\n").unwrap();
    app.run("tab.select-1");
    app.until("the terminal shown", |s| s["viewer"].is_null());
    app.run("tab.select-2");
    app.until("main.rs read again when shown", |s| strs(&s["viewer"]["rows"]).contains(&"// again"));

    // Inline multi-cursor edit and atomic save through the daemon.
    std::fs::write(v.join("edit.rs"), "let foo = 1;\nlet foo = 2;\n").unwrap();
    open(&app, "edit.rs");
    app.until("edit.rs shown and editable", |s| {
        viewing(s, "edit.rs") && s["viewer"]["read_only"] == false && s["viewer"]["dirty"] == false
    });
    app.input(json!([
        {"type": "key", "key": "right"},
        {"type": "key", "key": "right"},
        {"type": "key", "key": "right"},
        {"type": "key", "key": "right"},
        {"type": "key", "key": "ctrl-d"},
        {"type": "key", "key": "ctrl-d"},
    ]));
    app.until("two cursors selected", |s| s["viewer"]["cursors"] == 2);
    app.input(json!([{"type": "text", "text": "bar"}]));
    app.until("both occurrences edited", |s| {
        s["viewer"]["dirty"] == true && strs(&s["viewer"]["rows"]) == ["let bar = 1;", "let bar = 2;"]
    });
    app.run("viewer.save");
    app.until("saved and clean", |s| s["viewer"]["dirty"] == false && s["viewer"]["saving"] == false);
    assert_eq!(std::fs::read_to_string(v.join("edit.rs")).unwrap(), "let bar = 1;\nlet bar = 2;\n");

    // A Dockerfile, highlighted as one, and one named
    // for its stage.
    for file in ["Dockerfile", "Dockerfile.dev"] {
        std::fs::write(v.join(file), "# build\nFROM rust:1.89 AS build\nRUN cargo build\nEXPOSE 8080\n").unwrap();
        open(&app, file);
        let s = app
            .until(&format!("{file} shown, highlighted"), |s| viewing(s, file) && s["viewer"]["highlighted"] == true);
        assert_eq!(s["viewer"]["language"], "dockerfile", "{}", s["viewer"]);
        assert_eq!(strs(&s["viewer"]["rows"])[1], "FROM rust:1.89 AS build");
    }
    // Its ignore file isn't one: shown plain.
    std::fs::write(
        v.join("Dockerfile.dockerignore"),
        "# not the build
target
",
    )
    .unwrap();
    open(&app, "Dockerfile.dockerignore");
    let s = app.until("Dockerfile.dockerignore shown", |s| viewing(s, "Dockerfile.dockerignore"));
    assert_eq!(s["viewer"]["highlighted"], false, "{}", s["viewer"]);
    assert!(s["viewer"]["language"].is_null(), "{}", s["viewer"]);
    assert_eq!(strs(&s["viewer"]["rows"])[..2], ["# not the build", "target"]);

    // 9 MiB: full file read on a file-ops daemon (unbounded read, plain since > 1 MiB); the wheel scrolls it.
    open(&app, "nine.log");
    let s = app.until_within(3 * WAIT, "nine.log shown", |s| viewing(s, "nine.log"));
    let size = nine.len() as u64;
    assert_eq!(s["viewer"]["cut"], false, "{}", s["viewer"]);
    assert_eq!(s["viewer"]["size"], size);
    assert_eq!(s["viewer"]["highlighted"], false);
    let lines = s["viewer"]["lines"].as_u64().unwrap();
    assert_eq!(lines, nine.lines().count() as u64, "{lines} lines: expected full 9 MiB file");
    // The wheel over the middle of the pane area, where the viewer is.
    let side = s["window"]["sidebar"]["width"].as_f64().unwrap();
    let (w, h) = (s["window"]["width"].as_f64().unwrap(), s["window"]["height"].as_f64().unwrap());
    app.input(json!([{"type": "scroll", "x": side + (w - side) / 2.0, "y": h / 2.0, "rows": 40}]));
    app.until("scrolled 40 lines", |s| s["viewer"]["top"] == 40);

    // Binary: said so, nothing drawn.
    open(&app, "logo.bin");
    let s = app.until("logo.bin shown", |s| viewing(s, "logo.bin"));
    assert_eq!(s["viewer"]["binary"], true);
    assert_eq!(strs(&s["viewer"]["notes"]), ["binary file, 7 bytes: not shown"]);
    assert!(strs(&s["viewer"]["rows"]).is_empty(), "a binary file draws nothing: {}", s["viewer"]["rows"]);
    // Latin-1: U+FFFD for each bad byte, said so.
    open(&app, "latin1.txt");
    let s = app.until("latin1.txt shown", |s| viewing(s, "latin1.txt"));
    assert_eq!(s["viewer"]["encoding"], "not-utf-8");
    assert!(strs(&s["viewer"]["notes"]).contains(&"not valid UTF-8"), "{}", s["viewer"]["notes"]);
    assert_eq!(strs(&s["viewer"]["rows"])[0], "caf\u{FFFD} cr\u{FFFD}me");
    // UTF-16 with a byte-order mark.
    open(&app, "utf16.txt");
    let s = app.until("utf16.txt shown", |s| viewing(s, "utf16.txt"));
    assert_eq!(s["viewer"]["encoding"], "utf-16le");
    assert_eq!(strs(&s["viewer"]["rows"])[..2], ["h\u{e9}llo", "w\u{f6}rld"]);
    // A 20 000-character line, cut at 10 000.
    open(&app, "long.txt");
    let s = app.until("long.txt shown", |s| viewing(s, "long.txt"));
    assert_eq!(strs(&s["viewer"]["notes"]), ["1 line over 10000 characters cut"]);
    let first = strs(&s["viewer"]["rows"])[0].to_string();
    assert!(first.chars().count() <= 10_001 && first.starts_with("xxxx"), "{} characters", first.chars().count());
    assert_eq!(strs(&s["viewer"]["rows"])[1], "short");
    // Control characters shown escaped, never interpreted.
    open(&app, "ctrl.txt");
    let s = app.until("ctrl.txt shown", |s| viewing(s, "ctrl.txt"));
    let row = strs(&s["viewer"]["rows"])[0].to_string();
    assert!(row.contains("\\x01") && row.contains("\\x1b[31m") && !row.contains('\x1b'), "{row:?}");

    // At most 32 viewer tabs: the least recently shown closes.
    let viewers =
        |s: &Value| s["tabs"].as_array().map(|t| t.iter().filter(|t| t["kind"] == "viewer").count()).unwrap_or(0);
    let open_now = viewers(&app.state());
    for i in 0..(33 - open_now) {
        std::fs::write(v.join(format!("n{i:02}.txt")), format!("{i}\n")).unwrap();
        open(&app, &format!("n{i:02}.txt"));
        let name = format!("n{i:02}.txt");
        app.until("the next one shown", |s| viewing(s, &name));
    }
    let s = app.state();
    assert_eq!(viewers(&s), 32, "at most 32 viewer tabs");
    let titles: Vec<&str> = s["tabs"].as_array().unwrap().iter().filter_map(|t| t["title"].as_str()).collect();
    assert!(!titles.contains(&"main.rs"), "main.rs, the least recently shown, closed: {titles:?}");
    eprintln!("{}", json!({"check": "viewer", "nine_mib_lines": lines, "viewer_tabs": viewers(&s)}));
}

impl Smoke {
    /// Fill the window's record of its last 256 frame times with cheap
    /// frames (the tab strip scrolled by the wheel, one frame each), so the
    /// next frames' times are what `perf.frame_ms` reports. Bounded: 260
    /// frames, each waited for.
    fn cheap_frames(&self) {
        let s = self.state();
        let strip = rect(&s["strip"]["rect"]);
        let (x, y) = (strip.0 + strip.2 / 2.0, strip.1 + strip.3 / 2.0);
        for i in 0..260 {
            let before = self.state()["perf"]["frames"].as_u64().unwrap_or(0);
            let rows = if i % 2 == 0 { 1 } else { -1 };
            self.input(json!([{"type": "scroll", "x": x, "y": y, "rows": rows}]));
            let started = Instant::now();
            while self.state()["perf"]["frames"].as_u64().unwrap_or(0) == before {
                assert!(started.elapsed() < WAIT, "no frame for the strip's scroll");
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }
}

/// Move the changes view on, file by file, until `path` is shown.
fn select_file(app: &Smoke, path: &str) -> Value {
    for _ in 0..10 {
        let s = app.state();
        if s["changes"]["selected"] == path {
            return s;
        }
        app.run("changes.next-file");
    }
    panic!("{path} never shown in the changes view: {}", app.state()["changes"]);
}

/// The changes view's notes.
fn notes(s: &Value) -> Vec<&str> {
    strs(&s["changes"]["notes"])
}

/// Changes: a
/// tab of its own titled with the repository, listing a modified file, a
/// rename (staged), a binary file and a new one; the modified file's hunk
/// far down with the lines above it folded, its changed word marked and
/// its lines coloured as Rust;
/// side by side and back; the binary said so with its sizes, never drawn;
/// a 5 000-line new file folded until opened; a hunk whose file changed
/// since it was read refused, staging nothing; then, read again, one hunk
/// staged and committed, git agreeing. Then a 3 MiB diff, cut at 1 MiB and
/// said so, its first frame timed (within 100 ms of the diff arriving;
/// reported, not judged, on Linux).
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn changes() {
    let mut app = Smoke::with_settings("changes", Some("cursor_blink = false\n"), (1280.0, 800.0), &[]);
    app.until_ready();
    app.sh(
        "api",
        "git init -q -b main && git config user.name alice && git config user.email alice@example.invalid && \
         i=1; while [ $i -le 30 ]; do echo \"let line_$i = value($i);\" >> notes.rs; \
         i=$((i+1)); done && printf '\\000\\001\\002' > logo.bin && printf 'old\\n' > old.txt && git add -A && \
         git commit -qm first && sed 's/value(28)/value(28 * 2)/' notes.rs > n && mv n notes.rs && \
         printf '\\000\\003\\004\\005' > logo.bin && git mv old.txt renamed.txt && \
         seq 1 5000 | sed 's/^/row /' > big.txt",
    );
    app.open_in("api");
    app.run("changes.open");
    let s = app.until("the changes tab, every file listed", |s| {
        let files = s["changes"]["files"].as_array().cloned().unwrap_or_default();
        let has = |p: &str, c: &str, staged: bool| {
            files.iter().any(|f| f["path"] == p && f["change"] == c && f["staged"] == staged)
        };
        s["changes"]["reading"] == false
            && has("notes.rs", "modified", false)
            && has("big.txt", "new", false)
            && has("renamed.txt", "renamed", true)
            && files.iter().any(|f| f["path"] == "logo.bin" && f["binary"] == true)
    });
    let tab = s["tabs"].as_array().unwrap().iter().find(|t| t["kind"] == "changes").unwrap().clone();
    assert_eq!(tab["title"], "api · changes");
    assert_eq!(tab["shown"], true);
    assert_eq!(s["changes"]["branch"], "main");
    let files = s["changes"]["files"].as_array().unwrap();
    let renamed = files.iter().find(|f| f["path"] == "renamed.txt").unwrap();
    assert_eq!(renamed["from"], "old.txt", "a rename shown as one: {renamed}");
    // notes.rs: one hunk far down, the lines above it folded, its word marked.
    let s = select_file(&app, "notes.rs");
    assert_eq!(files.iter().find(|f| f["path"] == "notes.rs").unwrap()["hunks"], 1);
    assert!(s["changes"]["folds"].as_u64().is_some_and(|f| f >= 1), "{}", s["changes"]);
    assert_eq!(s["changes"]["words"], true, "its changed word marked");
    // Coloured as the viewer colours the file, once both its sides are read.
    app.until("notes.rs highlighted", |s| {
        let lines = s["changes"]["lines"].as_array().cloned().unwrap_or_default();
        let keyword = |l: &Value| l["roles"].as_array().is_some_and(|r| r.contains(&json!(["let", "keyword"])));
        s["changes"]["highlight"]["state"] == "highlighted" && lines.iter().filter(|l| keyword(l)).count() >= 2
    });
    app.keep_task_shot("smoke", "diff-highlight");
    app.run("changes.layout");
    app.until("side by side", |s| s["changes"]["layout"] == "side-by-side");
    app.run("changes.layout");
    app.until("unified again", |s| s["changes"]["layout"] == "unified");
    // The binary file: its sizes, nothing drawn.
    select_file(&app, "logo.bin");
    app.until("logo.bin's sizes, once read", |s| notes(s).contains(&"binary, 3 bytes → 4 bytes: not shown"));
    // 5 000 lines: folded until opened.
    let s = select_file(&app, "big.txt");
    assert!(notes(&s).iter().any(|note| note.starts_with("5000 changed lines")), "{:?}", notes(&s));

    // A hunk whose file changed since it was read: refused, nothing staged.
    app.sh("api", "sed 's/value(5)/value(5 + 1)/' notes.rs > n && mv n notes.rs");
    app.run_with("changes.stage-hunk", &["notes.rs", "1"]);
    let s = app.until("the stage refused", |s| s["changes"]["busy"] == false && s["changes"]["said"]["ok"] == false);
    let said = s["changes"]["said"]["text"].as_str().unwrap();
    assert!(said.contains("changed since it was read"), "{said}");
    assert_eq!(app.sh("api", "git diff --cached --name-only").trim(), "renamed.txt", "nothing more staged");
    // Read again (the window gains focus): two hunks; the first staged, then committed.
    app.input(json!([{"type": "focus", "focused": true}]));
    app.until("notes.rs read again with two hunks", |s| {
        s["changes"]["files"]
            .as_array()
            .is_some_and(|f| f.iter().any(|f| f["path"] == "notes.rs" && f["staged"] == false && f["hunks"] == 2))
    });
    app.run_with("changes.stage-hunk", &["notes.rs", "1"]);
    app.until("one hunk of notes.rs staged, one not", |s| {
        let f = s["changes"]["files"].as_array().cloned().unwrap_or_default();
        s["changes"]["busy"] == false
            && f.iter().any(|f| f["path"] == "notes.rs" && f["staged"] == true && f["hunks"] == 1)
            && f.iter().any(|f| f["path"] == "notes.rs" && f["staged"] == false && f["hunks"] == 1)
    });
    let cached = app.sh("api", "git diff --cached -- notes.rs");
    assert!(cached.contains("+let line_5 = value(5 + 1);") && !cached.contains("value(28 * 2)"), "{cached}");
    app.run_with("changes.commit", &["one hunk"]);
    let s =
        app.until_within(7 * WAIT, "committed", |s| s["changes"]["busy"] == false && !s["changes"]["said"].is_null());
    assert_eq!(s["changes"]["said"]["ok"], true, "{}", s["changes"]["said"]);
    assert_eq!(app.sh("api", "git log -1 --format=%s").trim(), "one hunk");

    // A 3 MiB diff: the read cut at 1 MiB, said so; its first frame timed.
    app.sh(
        "web",
        "git init -q -b main && echo web > README && git add -A && git commit -qm first && \
         yes 'a line of a three mebibyte new file in the changes view' | head -c 3145728 > huge.txt",
    );
    app.open_in("web");
    app.cheap_frames();
    let before = app.state();
    let (f0, t0) = (before["perf"]["frames"].as_u64().unwrap(), Instant::now());
    let max_before = before["perf"]["frame_ms"]["max"].as_f64().unwrap_or(0.0);
    app.run("changes.open");
    let mut arrived: Option<(Duration, u64)> = None;
    let drawn: Duration;
    let s = loop {
        let s = app.state();
        let frames = s["perf"]["frames"].as_u64().unwrap();
        let read = s["changes"]["root"].as_str().is_some_and(|r| r.ends_with("web"))
            && s["changes"]["reading"] == false
            && s["changes"]["files"].as_array().is_some_and(|f| !f.is_empty());
        if read && arrived.is_none() {
            arrived = Some((t0.elapsed(), frames));
        }
        if let Some((at, n)) = arrived {
            // Its frame: the next one, or one already drawn by the time it was seen.
            if frames > n || t0.elapsed() > at + Duration::from_secs(1) {
                drawn = if frames > n { t0.elapsed() } else { at };
                break s;
            }
        }
        assert!(t0.elapsed() < 3 * WAIT, "the 3 MiB diff never shown: {}", s["changes"]);
        std::thread::sleep(Duration::from_millis(25));
    };
    assert_eq!(s["changes"]["cut"], true, "the read cut at 1 MiB: {}", s["changes"]);
    let frame_ms = &s["perf"]["frame_ms"];
    let (arrived_at, _) = arrived.unwrap();
    let max_after = frame_ms["max"].as_f64().unwrap_or(0.0);
    let measured = json!({
        "check": "changes",
        "diff_bytes_read": 1 << 20,
        "open_to_read_seen_ms": arrived_at.as_secs_f64() * 1000.0,
        "open_to_frame_seen_ms": drawn.as_secs_f64() * 1000.0,
        // The slowest frame since the view opened (the record was full of
        // cheap frames before): its first frame with the diff, at most.
        "first_frame_ms": if max_after > max_before { max_after } else { max_before },
        "frames_since_open": s["perf"]["frames"].as_u64().unwrap() - f0,
        "refresh_ms": s["perf"]["refresh_ms"],
        "budget_ms": 100,
        "rows": s["changes"]["rows"],
    });
    eprintln!("{measured}");
    // Never stalling the window: it answers and draws a key's echo after it.
    app.run("tab.previous");
    app.type_text("echo after-$((6*7))\n");
    app.until("the shell answers after the big diff", |s| focused(s).is_some_and(|p| shows_line(p, "after-42")));
}

/// The branch switcher's rows' names and kinds.
fn switcher_items(s: &Value) -> Vec<(String, String)> {
    s["switcher"]["items"]
        .as_array()
        .map(|i| {
            i.iter()
                .map(|i| (i["name"].as_str().unwrap_or("").to_string(), i["kind"].as_str().unwrap_or("").to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// Branch: the pane bar's branch
/// opens the switcher, the current branch first, then the others; typing
/// filters it (and reaches no program), with "Create branch <typed>" last;
/// Escape closes it. A switch with a changed file says it comes along and
/// asks first; another terminal working in the checkout is said too; a
/// switch git refuses shows git's reason and changes nothing; a branch
/// created from the switcher is switched to.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn branch() {
    let mut app = Smoke::with_settings("branch", Some("cursor_blink = false\n"), (1280.0, 800.0), &[]);
    app.until_ready();
    app.sh(
        "web",
        &format!(
            "{REPO} && git branch feature && git switch -q -c clash && echo clash > notes.txt && \
             git commit -qam clash && git switch -q main"
        ),
    );
    let t = app.open_in("web");
    let bar = |s: &Value| pane_of(s, &t).map(|p| p["bar"].clone()).unwrap_or(Value::Null);
    app.until("main on the bar", |s| bar(s)["branch"] == "main");
    // The bar's branch: the switcher, listed.
    app.click("Switch branch from main");
    let s = app.until("the switcher, listed", |s| s["switcher"]["listed"] == true);
    let items = switcher_items(&s);
    assert_eq!(items[0], ("main".to_string(), "current".to_string()), "{items:?}");
    let mut others: Vec<&str> = items[1..].iter().map(|(n, _)| n.as_str()).collect();
    others.sort();
    assert_eq!(others, ["clash", "feature"], "{items:?}");
    assert!(items[1..].iter().all(|(_, k)| k == "local"), "{items:?}");
    // Typing filters; "Create branch" last; nothing reaches the shell.
    for key in ["f", "e", "a"] {
        app.key(key);
    }
    let s = app.until("filtered by fea", |s| s["switcher"]["filter"] == "fea");
    assert_eq!(switcher_items(&s), [("feature".into(), "local".into()), ("fea".into(), "create".into())]);
    app.key("escape");
    app.until("the switcher closed", |s| s["switcher"].is_null());
    app.type_text("echo typed-$((1+1))\n");
    let s = app.until("the shell's answer", |s| focused(s).is_some_and(|p| shows_line(p, "typed-2")));
    assert!(!focused(&s).unwrap()["rows"].to_string().contains("fea"), "the filter's keys reached the shell");

    // A changed file comes along: said first, then switched.
    app.sh("web", "echo changed >> notes.txt");
    app.input(json!([{"type": "focus", "focused": true}]));
    app.until("+1 on the bar", |s| bar(s)["diff"]["added"] == 1);
    app.run_with("git.switch-branch", &["feature"]);
    let s = app.until("asked first", |s| s["prompt"]["confirm"] == "Switch branch");
    assert_eq!(s["prompt"]["text"], "Switch to feature? 1 uncommitted file comes with you.");
    app.click("Switch branch");
    app.until("on feature, the change with it", |s| bar(s)["branch"] == "feature" && bar(s)["diff"]["added"] == 1);
    assert_eq!(app.sh("web", "git branch --show-current").trim(), "feature");
    // Another terminal in the checkout is said too.
    let other = app.start_in("web", None);
    app.input(json!([{"type": "focus", "focused": true}]));
    app.until("the other terminal listed", |s| {
        s["sidebar"]["sessions"].as_array().is_some_and(|r| r.iter().any(|r| r["id"] == other.session.as_str()))
    });
    // Once its daemon names its program (its shell: no agent, so "a
    // terminal"), and the app has heard where it works.
    let client = app.client();
    wait_until(WAIT, "the daemon to name the other terminal's program", || {
        let listed = app.runtime.block_on(async { client.sessions().await.expect("the list").now() });
        let program =
            listed.iter().flat_map(|s| &s.terminals).find(|t| t.id == other.terminal).map(|t| t.program.clone());
        program.flatten().map(|_| ()).ok_or(())
    });
    app.until("the app hearing where the other terminal works", |s| {
        s["sidebar"]["sessions"].as_array().is_some_and(|rows| {
            rows.iter().flat_map(|r| r["terminals"].as_array().cloned().unwrap_or_default()).any(|t| {
                t["id"] == other.terminal.as_str()
                    && t["folder"].as_str().is_some_and(|f| f.trim_end_matches('/').ends_with("/web"))
            })
        })
    });
    // A switch git refuses (notes.txt differs on clash): git's reason, nothing changes.
    app.run_with("git.switch-branch", &["clash"]);
    let s = app.until("asked first", |s| s["prompt"]["confirm"] == "Switch branch");
    let asked = s["prompt"]["text"].as_str().unwrap();
    assert!(asked.starts_with("Switch to clash? 1 uncommitted file comes with you."), "{asked}");
    // (Its session is named after its folder: `web-2`, the first being `web`.)
    assert!(asked.contains(" A terminal in web-2 · ") && asked.ends_with(" works here."), "{asked}");
    app.click("Switch branch");
    let s = app.until("git's reason", |s| s["message"].as_str().is_some_and(|m| m.contains("overwritten")));
    assert_eq!(bar(&s)["branch"], "feature");
    assert_eq!(app.sh("web", "git branch --show-current").trim(), "feature", "nothing changed");
    // A branch created from the switcher: typed, then Enter on its row.
    app.run("git.switch-branch");
    app.until("the switcher, listed", |s| s["switcher"]["listed"] == true);
    for key in ["f", "i", "x"] {
        app.key(key);
    }
    let s = app.until("Create branch fix", |s| s["switcher"]["filter"] == "fix");
    let at = switcher_items(&s).iter().position(|(_, k)| k == "create").expect("Create branch fix");
    for _ in 0..at {
        app.key("down");
    }
    app.until("Create branch fix picked", |s| s["switcher"]["selected"] == at);
    app.key("enter");
    let s = app.until("asked first", |s| s["prompt"]["confirm"] == "Switch branch");
    assert!(s["prompt"]["text"].as_str().unwrap().starts_with("Create fix and switch to it?"), "{}", s["prompt"]);
    app.click("Switch branch");
    app.until("on fix", |s| bar(s)["branch"] == "fix");
    assert_eq!(app.sh("web", "git branch --show-current").trim(), "fix");
}

/// The test catalog (`YORI_TEST_CATALOG`): the stand-in
/// agent, after the shipped entries, with its own mark; and a second
/// stand-in whose `icon` is our own SVG mark, drawn in
/// place of its letters.
const TEST_CATALOG: &str = r##"[[program]]
id = "yori-fake-agent"
name = "yori-fake-agent"
kind = "agent"
match = ["yori-fake-agent"]
detect = "yori-fake-agent"
start = ["yori-fake-agent"]
mark = { letters = "Y", background = "#4CC38A", foreground = "#072116" }

[[program]]
id = "yori-svg-agent"
name = "yori-svg-agent"
kind = "agent"
match = ["yori-svg-agent"]
detect = "yori-svg-agent"
start = ["yori-svg-agent"]
mark = { letters = "S", background = "#5AA9FF", foreground = "#0B1A2B" }
icon = "yori.svg"
"##;

/// The stand-in agent's mark's colour (its square).
const FAKE_MARK: [u8; 3] = [0x4C, 0xC3, 0x8A];
/// The SVG stand-in's own mark's square, which its SVG mark replaces.
const FAKE_SVG_OWN: [u8; 3] = [0x5A, 0xA9, 0xFF];
/// Our own SVG mark's square (`assets/icons/yori.svg`: Yori Dark's accent).
const YORI_MARK: [u8; 3] = [0xF2, 0xA9, 0x3B];

/// The stand-in for a catalog agent: it says it's
/// ready and echoes what it's told, until Ctrl-C or the end of its input.
/// Nothing runs a real agent.
const FAKE_AGENT: &str = "#!/bin/sh\n\
trap 'echo \"fake agent ended\"; exit 130' INT\n\
echo \"fake agent ready in $(pwd)\"\n\
while read -r line; do echo \"fake agent heard: $line\"; done\n";

/// The logical rectangle of a pane's program icon in its bar: 12 px,
/// centred on its chip.
fn icon_rect(p: &Value) -> (f64, f64, f64, f64) {
    let c = bar_chip(p);
    (c.0 + 6.0, c.1 + 6.0, 12.0, 12.0)
}

/// How many pixels in `r` differ from the colour at `(x, y)` (the bar's
/// own, beside them) by more than a little: something is drawn there.
fn drawn_in(shot: &(u32, u32, Vec<u8>), scale: f64, r: (f64, f64, f64, f64), x: f64, y: f64) -> usize {
    let bg = pixel(shot, scale, x, y);
    let all = (r.2 * scale) as usize * (r.3 * scale) as usize;
    all - pixels_near(shot, scale, r, bg, 12)
}

/// Catalog: with the
/// stand-in agent installed, the look finds it; a plain shell's pane shows
/// the neutral terminal icon and its tab no mark (the fallback); the
/// new-tab menu lists a terminal first and the installed agent, Escape
/// closing it starting nothing; the agent picked starts in a new tab of
/// the session, its mark drawn in its pane bar (dulled), its tab and the
/// agents section (full: tab icons not faded, the owner, 2026-11-12),
/// checked in a shot's pixels; Ctrl-C ends it, and its row says exited.
/// Then the second stand-in, whose entry names our own SVG mark: its pixels,
/// not its letters' square, in the new-tab menu (full), its bar (dulled), its
/// tab and its agents row (full). With `YORI_SMOKE_SHOTS` it keeps both agents'
/// shots.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn catalog() {
    let mut app = Smoke::build("catalog", Some("cursor_blink = false\n"), (960.0, 640.0), &[], false, false);
    let bin = app.h().join(".bin");
    std::fs::create_dir_all(&bin).unwrap();
    use std::os::unix::fs::PermissionsExt as _;
    for name in ["yori-fake-agent", "yori-svg-agent"] {
        std::fs::write(bin.join(name), FAKE_AGENT).unwrap();
        std::fs::set_permissions(bin.join(name), std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    app.set_env("PATH", &format!("{}:/usr/bin:/bin", bin.display()));
    std::fs::write(app.root.join("catalog.toml"), TEST_CATALOG).unwrap();
    let catalog = app.root.join("catalog.toml").display().to_string();
    app.set_env("YORI_TEST_CATALOG", &catalog);
    app.launch();
    let s = app.until_ready();
    let shell = focused(&s).unwrap()["id"].as_str().unwrap().to_string();
    let shell_tab = s["active_tab"].as_str().unwrap().to_string();
    // The look finds the stand-in installed here (through the login shell).
    app.until("the stand-ins found here", |s| {
        let found = strs(&s["sidebar"]["machines"][0]["installed"]);
        found.contains(&"yori-fake-agent") && found.contains(&"yori-svg-agent")
    });
    // The fallback: a plain shell has the terminal icon.
    let s = app.until("the shell's bar: the terminal icon", |s| {
        pane(s, &shell).is_some_and(|p| p["bar"]["icon"]["kind"] == "terminal" && p["program"].is_null())
    });
    assert!(s["sidebar"]["agents"].as_array().is_some_and(|a| a.is_empty()), "{}", s["sidebar"]["agents"]);

    // The new-tab menu: a terminal first, then the installed agent.
    app.run("tab.new-menu");
    let s = app.until("the menu, looked", |s| s["new_tab_menu"]["looking"] == false);
    let items = strs(&s["new_tab_menu"]["items"]);
    assert_eq!(items.first().copied(), Some("New terminal tab"), "{items:?}");
    assert!(items.contains(&"Agent yori-fake-agent"), "{items:?}");
    let tabs = s["tabs"].as_array().unwrap().len();
    app.key("escape");
    let s = app.until("the menu closed", |s| s["new_tab_menu"].is_null());
    assert_eq!(s["tabs"].as_array().unwrap().len(), tabs, "Escape started nothing");
    // Picked: a new tab of the session, running the agent.
    app.run("tab.new-menu");
    app.until("the menu again", |s| s["new_tab_menu"]["looking"] == false);
    app.click("Agent yori-fake-agent");
    let s = app.until("the agent in a new tab, its mark on its bar, in the agents section", |s| {
        let agent = s["panes"].as_array().and_then(|p| p.iter().find(|p| p["program"] == "yori-fake-agent"));
        agent.is_some_and(|p| {
            p["shown"] == true
                && p["bar"]["icon"]["kind"] == "mark"
                && p["bar"]["icon"]["letters"] == "Y"
                && strs(&p["rows"]).iter().any(|r| r.starts_with("fake agent ready"))
        }) && s["sidebar"]["agents"].as_array().is_some_and(|a| {
            a.len() == 1 && a[0]["mark"] == "Y" && a[0]["state"] == "running" && a[0]["rect"].is_object()
        })
    });
    let agent = s["panes"].as_array().unwrap().iter().find(|p| p["program"] == "yori-fake-agent").unwrap().clone();
    assert_eq!(agent["session"], pane(&s, &shell).unwrap()["session"], "in the focused pane's session");
    let agent_tab = s["tabs"].as_array().unwrap().iter().find(|t| t["id"] == agent["tab"]).unwrap().clone();

    // Drawn: the mark, dulled, in its bar; full in its tab (the owner,
    // 2026-11-12: tab icons not faded) and in the agents section.
    app.keep_shot("own-mark");
    let (shot, scale) = app.pixels_now("marks");
    let dull = dulled(FAKE_MARK);
    let icon = icon_rect(&agent);
    let in_bar = pixels_near(&shot, scale, icon, dull, 6);
    let in_tab = pixels_near(&shot, scale, rect(&agent_tab["rect"]), FAKE_MARK, 6);
    let row = rect(&s["sidebar"]["agents"][0]["rect"]);
    let in_row = pixels_near(&shot, scale, row, FAKE_MARK, 6);
    let in_shell_tab = pixels_near(
        &shot,
        scale,
        rect(&s["tabs"].as_array().unwrap().iter().find(|t| t["id"] == shell_tab.as_str()).unwrap()["rect"]),
        FAKE_MARK,
        6,
    );
    eprintln!(
        "{}",
        json!({"check": "catalog", "mark_pixels": {"bar": in_bar, "tab": in_tab, "agents": in_row, "shell_tab": in_shell_tab}, "scale": scale})
    );
    let k = scale * scale;
    // Our own mark is a stroked spark, not a filled square,
    // and its stroke thin: its outline's pixels (8, 16 and 12
    // at 1× on Xvfb, 2026-11-10).
    assert!(in_bar as f64 >= 5.0 * k, "the mark's spark in the pane bar: {in_bar} pixels of {dull:?}");
    assert!(in_tab as f64 >= 5.0 * k, "the mark in its tab, full: {in_tab} pixels of {FAKE_MARK:?}");
    assert!(in_row as f64 >= 5.0 * k, "the mark in the agents section: {in_row} pixels of {FAKE_MARK:?}");
    assert_eq!(in_shell_tab, 0, "a plain shell's tab has no mark");
    // The shell's bar, shown: the neutral terminal icon drawn, no mark.
    app.run(&format!(
        "tab.select-{}",
        s["tabs"].as_array().unwrap().iter().position(|t| t["id"] == shell_tab.as_str()).unwrap() + 1
    ));
    let s = app.until("the shell's tab shown", |s| s["active_tab"] == shell_tab.as_str());
    let p = pane(&s, &shell).unwrap().clone();
    let (shot, scale) = app.pixels_now("fallback");
    let icon = icon_rect(&p);
    assert_eq!(pixels_near(&shot, scale, icon, dull, 6), 0, "no mark on a plain shell's bar");
    // Against the chip's own fill, beside the icon.
    let chip = bar_chip(&p);
    let lines = drawn_in(&shot, scale, icon, chip.0 + 3.0, chip.1 + chip.3 / 2.0);
    assert!(lines as f64 >= 15.0 * k, "the terminal icon drawn in the shell's bar: {lines} pixels");

    // Ctrl-C ends the agent, its terminal's own program: its row says exited.
    app.run(&format!(
        "tab.select-{}",
        s["tabs"].as_array().unwrap().iter().position(|t| t["id"] == agent["tab"]).unwrap() + 1
    ));
    app.until("the agent's tab shown", |s| s["active_tab"] == agent["tab"]);
    app.key("ctrl-c");
    app.until("the agent exited, its row saying so", |s| {
        s["sidebar"]["agents"].as_array().is_some_and(|a| a.len() == 1 && a[0]["state"] == "exited")
            && s["panes"].as_array().is_some_and(|p| {
                p.iter()
                    .any(|p| p["id"] == agent["id"] && p["state"] == "exited" && p["bar"]["icon"]["kind"] == "terminal")
            })
    });

    // The SVG mark: in the new-tab menu, full.
    app.run("tab.new-menu");
    let s = app.until("the menu, with the SVG stand-in", |s| {
        s["new_tab_menu"]["looking"] == false && strs(&s["new_tab_menu"]["items"]).contains(&"Agent yori-svg-agent")
    });
    let item = s["buttons"].as_array().unwrap().iter().find(|b| b["label"] == "Agent yori-svg-agent").unwrap();
    let item = rect(&item["rect"]);
    let (shot, scale) = app.pixels_now("svg-menu");
    let k = scale * scale;
    let in_menu = pixels_near(&shot, scale, item, YORI_MARK, 6);
    let own_in_menu = pixels_near(&shot, scale, item, FAKE_SVG_OWN, 6);
    app.click("Agent yori-svg-agent");
    let s = app.until("the SVG stand-in in a new tab, its SVG mark on its bar and its row", |s| {
        let agent = s["panes"].as_array().and_then(|p| p.iter().find(|p| p["program"] == "yori-svg-agent"));
        agent.is_some_and(|p| {
            p["shown"] == true
                && p["bar"]["icon"]["kind"] == "mark"
                && p["bar"]["icon"]["svg"] == "yori.svg"
                && strs(&p["rows"]).iter().any(|r| r.starts_with("fake agent ready"))
        }) && s["sidebar"]["agents"].as_array().is_some_and(|a| {
            a.iter().any(|a| {
                a["program"] == "yori-svg-agent"
                    && a["mark_svg"] == "yori.svg"
                    && a["state"] == "running"
                    && a["rect"].is_object()
            })
        })
    });
    let svg_agent = s["panes"].as_array().unwrap().iter().find(|p| p["program"] == "yori-svg-agent").unwrap();
    let svg_tab = s["tabs"].as_array().unwrap().iter().find(|t| t["id"] == svg_agent["tab"]).unwrap();
    let svg_row = s["sidebar"]["agents"].as_array().unwrap().iter().find(|a| a["program"] == "yori-svg-agent");
    let svg_row = rect(&svg_row.unwrap()["rect"]);
    app.keep_shot("svg-mark");
    let (shot, scale) = app.pixels_now("svg-marks");
    let dull = dulled(YORI_MARK);
    let icon = icon_rect(svg_agent);
    let in_bar = pixels_near(&shot, scale, icon, dull, 6);
    let in_tab = pixels_near(&shot, scale, rect(&svg_tab["rect"]), YORI_MARK, 6);
    let in_row = pixels_near(&shot, scale, svg_row, YORI_MARK, 6);
    let own: usize = [icon, rect(&svg_tab["rect"]), svg_row]
        .iter()
        .map(|r| {
            pixels_near(&shot, scale, *r, FAKE_SVG_OWN, 6) + pixels_near(&shot, scale, *r, dulled(FAKE_SVG_OWN), 6)
        })
        .sum();
    eprintln!(
        "{}",
        json!({"check": "catalog", "svg_mark_pixels": {"menu": in_menu, "bar": in_bar, "tab": in_tab, "agents": in_row, "own_square": own + own_in_menu}, "scale": scale})
    );
    assert!(in_menu as f64 >= 120.0 * k, "the SVG mark in the new-tab menu: {in_menu} pixels of {YORI_MARK:?}");
    assert!(in_bar as f64 >= 60.0 * k, "the SVG mark in the pane bar, dulled: {in_bar} pixels of {dull:?}");
    assert!(in_tab as f64 >= 60.0 * k, "the SVG mark in its tab, full: {in_tab} pixels of {YORI_MARK:?}");
    assert!(in_row as f64 >= 120.0 * k, "the SVG mark in the agents section: {in_row} pixels of {YORI_MARK:?}");
    assert_eq!(own + own_in_menu, 0, "the SVG mark is drawn in place of its letters' square");
}

/// The `connect` check's stand-in for ssh (`YORI_SSH`, which `yori
/// connect` runs instead of `ssh`): it says where the address goes, then,
/// asked to log in, asks for a password on the terminal as ssh would, and
/// refuses whatever is typed. Nothing leaves this machine, and no ssh
/// setting of this host is read.
const FAKE_SSH: &str = "#!/bin/sh\n\
for a in \"$@\"; do\n\
  if [ \"$a\" = -G ]; then printf 'hostname 127.0.0.1\\nuser deploy\\nport 22\\n'; exit 0; fi\n\
done\n\
case \" $* \" in *\" -M \"*)\n\
  printf \"deploy@127.0.0.1's password: \" >/dev/tty\n\
  read -r answer </dev/tty\n\
  echo 'deploy@127.0.0.1: Permission denied (publickey,password).' >&2\n\
  exit 255;;\n\
esac\n\
exit 255\n";

/// A program run in a terminal of a scratch machine's own (one that asks
/// on a terminal, as `yori pair` does), its screen read and its keys
/// typed through that machine's daemon: an attachment that drives it.
struct OnTerminal {
    runtime: tokio::runtime::Runtime,
    attachment: yori_client::Attachment,
    screen: yori_vt::Screen,
    exited: Option<Option<u32>>,
}

impl Peer {
    /// Run `argv` in a new terminal there, attached and driving.
    fn on_terminal(&mut self, argv: &[&str]) -> OnTerminal {
        let started = self.start_terminal(Some(argv), false);
        let client = self.client();
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let size = Size::new(160, 40);
        let attachment = runtime
            .block_on(async { tokio::time::timeout(WAIT, client.attach(&started.terminal, size)).await })
            .expect("attached in time")
            .expect("attached");
        attachment.take().expect("taking it");
        OnTerminal { runtime, attachment, screen: yori_vt::Screen::new(160, 40).unwrap(), exited: None }
    }
}

impl OnTerminal {
    /// Its screen's rows, joined.
    fn shown(&self) -> String {
        self.screen.rows().join("\n")
    }

    /// Take in what the terminal said, for at most `within` or until
    /// `done` holds of the screen.
    fn read(&mut self, within: Duration, done: impl Fn(&OnTerminal) -> bool) {
        let started = Instant::now();
        while !done(self) && self.exited.is_none() && started.elapsed() < within {
            let left = within.saturating_sub(started.elapsed());
            let next = self.runtime.block_on(async { tokio::time::timeout(left, self.attachment.next()).await });
            match next {
                Ok(Some(yori_client::Event::Size { cols, rows })) => self.screen.resize(cols, rows).unwrap(),
                Ok(Some(yori_client::Event::Redraw(b) | yori_client::Event::Output(b))) => self.screen.feed(&b),
                Ok(Some(yori_client::Event::Exited(code))) => self.exited = Some(code),
                Ok(Some(_)) => {}
                Ok(None) | Err(_) => break,
            }
        }
    }

    /// Wait until its screen shows `text`; the screen then.
    fn until(&mut self, text: &str) -> String {
        self.read(WAIT, |t| t.shown().contains(text));
        let shown = self.shown();
        assert!(shown.contains(text), "it didn't show {text:?} within {WAIT:?} (exited: {:?}): {shown}", self.exited);
        shown
    }

    /// Type `line` and Enter.
    fn answer(&mut self, line: &str) {
        self.attachment.input(format!("{line}\r").into_bytes()).expect("typing");
    }
}

/// The six digits of the last code `said` shows (`482 · 913`), if any.
fn last_code(said: &str) -> Option<String> {
    let chars: Vec<char> = said.chars().collect();
    (0..chars.len()).rev().find_map(|i| {
        let window: String = chars.get(i..i + 9)?.iter().collect();
        let (a, b) = window.split_once(" · ")?;
        (a.len() == 3 && b.len() == 3 && a.chars().chain(b.chars()).all(|c| c.is_ascii_digit()))
            .then(|| format!("{a}{b}"))
    })
}

/// A stand-in for `yori connect <dest> [--name <name>] --events <file>`
/// (client.md, `--events FILE`), run by the card in place of `yori`
/// while it's there (`YORI_TEST_CONNECT`, harness builds only): it writes
/// each event and asks its questions on its terminal, as `yori connect`
/// does, and waits at copying until a file `go` is beside it. An address
/// `refused@…` fails as ssh refusing the key would.
pub(crate) const STAND_IN_CONNECT: &str = r#"#!/bin/sh
dest=$2
file=
yes=
while [ $# -gt 0 ]; do
  if [ "$1" = --events ]; then file=$2; fi
  if [ "$1" = --yes ]; then yes=1; fi
  shift
done
here=${0%/*}
ev() { printf '%s\n' "$1" >> "$file"; }
yn() { if [ "$1" = y ]; then echo true; else echo false; fi; }
ev '{"event":"reaching","dest":"'"$dest"'","host":"127.0.0.1","port":22}'
echo "reaching $dest by ssh"
printf "%s's password: " "$dest"
read -r pw
case "$dest" in
refused@*)
  echo "Permission denied (publickey)."
  ev '{"event":"failed","why":"ssh couldn'"'"'t log in to '"$dest"': Permission denied (publickey).","undone":"nothing of Yori was left there"}'
  exit 1;;
esac
ev '{"event":"looked","summary":"Linux x86_64, home /home/deploy; no yori there yet","system":"linux","yori":null,"running":false,"terminals":0}'
ev '{"event":"plan","kind":"install","items":["1. copy yori to ~/.local/bin/yori","2. start its daemon as a user service","3. let this machine in as its owner"],"note":"Nothing else there is changed."}'
ev '{"event":"question","id":"go-on","text":"Go on?"}'
printf 'Go on? [y/N] '
if [ -n "$yes" ]; then a=y; echo "yes (--yes)"; else read -r a; fi
ev '{"event":"answer","id":"go-on","yes":'"$(yn "$a")"'}'
if [ "$a" != y ]; then
  ev '{"event":"failed","why":"nothing was changed on '"$dest"'","undone":null}'
  exit 1
fi
ev '{"event":"step","step":"copy","state":"begin","text":null}'
while [ ! -e "$here/go" ]; do sleep 0.1; done
ev '{"event":"step","step":"copy","state":"done","text":"copied"}'
ev '{"event":"step","step":"start","state":"begin","text":null}'
ev '{"event":"question","id":"linger","text":"Keep its terminals running after you log out?"}'
printf 'Keep its terminals running after you log out? [y/N] '
if [ -n "$yes" ]; then l=y; echo "yes (--yes)"; else read -r l; fi
ev '{"event":"answer","id":"linger","yes":'"$(yn "$l")"'}'
ev '{"event":"step","step":"start","state":"done","text":null}'
ev '{"event":"step","step":"trust","state":"begin","text":null}'
ev '{"event":"step","step":"trust","state":"done","text":null}'
ev '{"event":"step","step":"dial","state":"begin","text":null}'
ev '{"event":"done","result":"installed","name":"'"${dest#*@}"'","fingerprint":"ab12 cd34","rtt_ms":2,"warning":null}'
echo "installed and connected"
"#;

/// Add a machine: "+ Add machine"
/// opens the card over the window, no tab: one list, "Waiting nearby"
/// (this check's machines are never on a LAN: `lan` is off, said with the
/// line to add, copyable), "Your SSH hosts" (`~/.ssh/config`'s), "Or an
/// address" (typing goes there, with suggestions), and at the foot
/// "Advanced" (the device key) and "Let another device add this one",
/// which opens this machine's pairing window in the card: a scratch
/// machine dials it on loopback (`yori pair <address> --both`), both show
/// the same code, both say yes, and it's paired and in the sidebar; a
/// pasted device key adds another. An SSH run is followed in the card,
/// its tab behind it: with this build's `yori connect` (and a stand-in
/// ssh, `YORI_SSH`) it ends failed, said in the card, "Show details"
/// going to its tab; with a stand-in `yori connect` (`YORI_TEST_CONNECT`)
/// every step: reaching ("Answer in a terminal", the card back once it
/// moves on), the plan and Install, copying, lingering, done (the card
/// closes itself, the footer says so, the tab closes), and ssh refusing
/// the key (the step red, one plain line, Try again and Show details).
/// Local pairing only: nothing leaves loopback, and no real ssh runs.
/// With `YORI_SMOKE_SHOTS` it keeps shots of each.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn connect() {
    let mut app = Smoke::build("connect", Some("cursor_blink = false\n"), (1280.0, 800.0), &[], false, false);
    // This machine listens on loopback only (a pairing window needs it),
    // never on a LAN, on a port the OS picks: as every check's machine
    // (`Smoke::build`).
    std::fs::create_dir_all(app.h().join(".ssh")).unwrap();
    std::fs::write(app.h().join(".ssh/config"), "Host build-box studio\n  HostName 127.0.0.1\nHost *.lab\n").unwrap();
    use std::os::unix::fs::PermissionsExt as _;
    let ssh = app.root.join("ssh");
    std::fs::write(&ssh, FAKE_SSH).unwrap();
    std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o700)).unwrap();
    app.set_env("YORI_SSH", &ssh.display().to_string());
    // The stand-in `yori connect`: there only once this check puts it there.
    let stand_in_dir = app.root.join("stand-in");
    std::fs::create_dir_all(&stand_in_dir).unwrap();
    let stand_in = stand_in_dir.join("yori");
    app.set_env("YORI_TEST_CONNECT", &stand_in.display().to_string());
    app.launch();
    app.until_ready();
    let ours: Value = serde_json::from_str(&app.yori(&["key", "--json"])).unwrap();
    let our_key = ours["key"].as_str().unwrap().to_string();

    // "+ Add machine": the card, no tab: one list.
    let tabs = app.state()["tabs"].as_array().map(Vec::len);
    let focus = app.state()["focus"].clone();
    app.click("Add a machine");
    let s = app.until("Add a machine's card", |s| s["connect"]["card"] == true);
    assert_eq!(s["connect"]["shows"], "list");
    assert_eq!(s["tabs"].as_array().map(Vec::len), tabs, "a card over the window, not a tab");
    // Looking is off here: said, with the line to add.
    let s = app.until_within(WAIT, "done looking nearby", |s| s["connect"]["nearby"]["state"] == "failed");
    assert_eq!(s["connect"]["nearby"]["lan_off"], true, "{}", s["connect"]["nearby"]);
    assert_eq!(s["connect"]["hosts"], json!(["build-box", "studio"]), "the ssh config's hosts, no wildcards");
    let labels = yori_automation::state::labels(&s);
    for want in [
        "Close the card",
        "Copy lan = true",
        "Add build-box over SSH",
        "Add studio over SSH",
        "SSH address",
        "Add address",
        "Let another device add this one",
        "Advanced",
    ] {
        assert!(labels.contains(&want), "no {want:?}: {labels:?}");
    }
    app.keep_task_shot("M5f", "add-machine");
    // Typing goes into the address, with suggestions.
    app.type_text("bu");
    let s = app.until("typed into the card, not a terminal", |s| s["connect"]["fields"]["address"] == "bu");
    assert!(yori_automation::state::labels(&s).contains(&"Use build-box"));
    app.keep_task_shot("M5f", "add-machine-address");
    for _ in 0..2 {
        app.key("backspace");
    }
    // Escape closes it; it opens again as it was left.
    app.key("escape");
    app.until("the card closed", |s| s["connect"]["card"] == false);
    app.run("machine.connect");
    app.until("the card again", |s| s["connect"]["card"] == true && s["connect"]["shows"] == "list");
    // It looks nearby anew, and what that comes to moves the buttons below.
    app.until_within(WAIT, "done looking nearby again", |s| s["connect"]["nearby"]["state"] == "failed");
    // Advanced: the device key.
    app.click("Advanced");
    let s = app.until("Advanced", |s| s["connect"]["shows"] == "advanced" && s["connect"]["editing"] == "key");
    let labels = yori_automation::state::labels(&s);
    for want in ["Device key", "Address", "Call it", "Add device", "Back"] {
        assert!(labels.contains(&want), "no {want:?}: {labels:?}");
    }
    app.keep_task_shot("M5f", "add-machine-advanced");
    app.click("Back");
    app.until("the list again", |s| s["connect"]["shows"] == "list");

    // This machine's pairing window, in the card; a scratch machine dials it.
    // Its home is left at the default relay, which has no name yet, so it
    // has no relay: the window is for its
    // networks, and a machine anywhere can't be added from here, it says.
    let mut desk = app.new_peer("desk");
    let s = app.state();
    let why = s["connect_anywhere_unavailable"].as_str().unwrap_or_default();
    assert!(why.starts_with("This machine has no relay yet"), "{why}");
    assert!(!yori_automation::state::labels(&s).contains(&"From anywhere, through its relay"));
    app.click("Let another device add this one");
    app.until("the window open, waiting", |s| {
        s["connect"]["pairing"]["kind"] == "window" && s["connect"]["pairing"]["stage"] == "waiting"
    });
    assert!(yori_automation::state::labels(&app.state()).contains(&"Stop"));
    app.keep_task_shot("M5f", "add-machine-waiting");
    let at = listening(&app.env, "this machine");
    let yori_path = yori().display().to_string();
    let mut pair = desk.on_terminal(&[&yori_path, "pair", &at, "--key", &our_key, "--both"]);
    let said = pair.until("[y/N]");
    let theirs = last_code(&said.replace('\n', "")).unwrap_or_else(|| panic!("no code in {said}"));
    let s = wait_until(WAIT, "a code here", || {
        let s = app.state();
        if s["connect"]["pairing"]["stage"] == "code" {
            Ok(s)
        } else {
            Err(Seen(format!("{}; `yori pair` said: {}", s["connect"], pair.shown())))
        }
    });
    let code = s["connect"]["code"].as_str().unwrap().to_string();
    assert_eq!(code.replace(" · ", ""), theirs, "both screens show the same code");
    let lets_in = s["connect"]["pairing"]["lets_in"].as_str().unwrap();
    assert_eq!(lets_in, "desk will be able to run anything on this machine as you, and this machine on desk.");
    app.keep_task_shot("M5f", "add-machine-code");
    app.click("They match");
    app.until("this side's yes", |s| s["connect"]["pairing"]["answered"] == true);
    pair.answer("y");
    let said = pair.until("paired with ");
    assert!(said.contains(&format!("paired with {} (", app.local_name())), "{said}");
    // Paired, the card closes itself and the footer says so.
    let s = app.until("paired", |s| {
        s["connect"]["card"] == false && s["message"].as_str().is_some_and(|m| m.starts_with("Paired with desk"))
    });
    assert!(s["connect"]["pairing"].is_null(), "{}", s["connect"]);
    let s = app.until("desk in the sidebar", |s| Smoke::machine_row(s, "desk").is_some());
    let row = Smoke::machine_row(&s, "desk").unwrap();
    assert_eq!(row["id"], desk.fingerprint.as_str(), "{row}");
    let trusted = desk.yori(&["trust", "ls", "--json"]);
    let print = ours["fingerprint"].as_str().unwrap();
    assert!(
        trusted.contains(print) || trusted.contains(&print.replace(' ', "")),
        "desk lets this machine ({print}) in: {trusted}"
    );

    // A pasted device key and its loopback address.
    let lab = app.new_peer("lab");
    lab.yori(&["trust", "add", "--device", &our_key, "--name", "laptop"]);
    let lab_at = lab.listening();
    app.run_with("connect.add-key", &[&lab.key, &lab_at, "lab"]);
    let s = app.until("lab added", |s| s["connect"]["added"]["state"] != "adding" && !s["connect"]["added"].is_null());
    assert_eq!(s["connect"]["added"]["state"], "done", "{}", s["connect"]["added"]);
    app.until_machine("lab", "direct", 2 * WAIT);

    // An SSH run with this build's `yori connect`, behind the card.
    app.run("machine.connect");
    app.until("the card again", |s| s["connect"]["card"] == true);
    app.run_with("connect.install", &["deploy@127.0.0.1", "vps"]);
    let s = app.until("the run in the card", |s| s["connect"]["shows"] == "run");
    assert_eq!(s["focus"], focus, "its tab is behind the card");
    let run = s["connect"]["run"].clone();
    let install = run["pane"].as_str().unwrap().to_string();
    assert_eq!((&run["dest"], &run["steps"][0]["label"]), (&json!("deploy@127.0.0.1"), &json!("Reaching vps")));
    // `yori connect --events` reaches the stand-in ssh, which asks for a
    // password in its terminal: the card asks for it, never
    // showing it, and types it in; wrong, it fails, saying why.
    app.until("reaching, the card asking for ssh's password", |s| {
        s["connect"]["run"]["events"] == true
            && s["connect"]["run"]["asks"].as_str().is_some_and(|a| a.contains("password:"))
            && s["connect"]["editing"] == "password"
    });
    app.type_text("not-the-password");
    let s = app.state();
    assert!(!s.to_string().contains("not-the-password"), "the password is never in state");
    app.keep_task_shot("M5f", "add-machine-password");
    app.click("Send");
    let s = app.until("the run failed, the card saying why", |s| {
        s["connect"]["card"] == true && s["connect"]["run"]["state"] == "failed"
    });
    assert!(!s["connect"]["run"]["failed"]["said"].as_str().unwrap_or_default().is_empty(), "{}", s["connect"]["run"]);
    assert_ne!(s["connect"]["run"]["exit_code"], 0);
    app.click("Show details");
    app.until("its tab shown, the card closed", |s| {
        s["connect"]["card"] == false
            && s["panes"]
                .as_array()
                .is_some_and(|p| p.iter().any(|p| p["id"] == install.as_str() && p["shown"] == true))
    });
    app.run("machine.connect");
    app.until("the card says it again", |s| s["connect"]["shows"] == "run");
    app.click("Back");
    app.until("the list again", |s| s["connect"]["shows"] == "list" && s["connect"]["run"].is_null());

    // Every step, with the stand-in `yori connect`.
    std::fs::write(&stand_in, STAND_IN_CONNECT).unwrap();
    std::fs::set_permissions(&stand_in, std::fs::Permissions::from_mode(0o700)).unwrap();
    app.key("escape");
    app.until("the card closed", |s| s["connect"]["card"] == false);
    app.run("machine.connect");
    let program = stand_in.display().to_string();
    app.until("the stand-in found", |s| s["connect"]["program"] == program.as_str());
    app.click("Add build-box over SSH");
    let s = app.until("reaching build-box", |s| {
        s["connect"]["run"]["reaching"] == true
            && s["connect"]["run"]["steps"][0]["state"] == "current"
            && s["connect"]["run"]["events"] == true
    });
    let run_pane = s["connect"]["run"]["pane"].as_str().unwrap().to_string();
    app.until("the stand-in asking for a password", |s| {
        pane(s, &run_pane).is_some_and(|p| strs(&p["rows"]).iter().any(|r| r.contains("password:")))
    });
    let s = app.state();
    let tab = s["tabs"]
        .as_array()
        .and_then(|t| {
            t.iter().find(|t| t["panes"].as_array().is_some_and(|p| p.iter().any(|p| p == run_pane.as_str())))
        })
        .unwrap_or_else(|| panic!("no tab has {run_pane}: {}", s["tabs"]));
    assert_eq!(tab["title"], "Adding build-box", "{tab}");
    app.keep_task_shot("M5f", "add-machine-reaching");
    // ssh asks for its password: in the card.
    app.until("the card asking for the password", |s| s["connect"]["editing"] == "password");
    app.type_text("password\n");
    // Add was the go-ahead: no Install / Cancel, it goes on by itself.
    let s = app.until("copying", |s| s["connect"]["run"]["steps"][3]["state"] == "current");
    assert!(s["connect"]["run"]["question"].is_null(), "{}", s["connect"]["run"]);
    assert_eq!(s["connect"]["run"]["plan"]["items"].as_array().map(Vec::len), Some(3));
    assert_eq!(s["connect"]["run"]["steps"][1]["detail"], "Linux x86_64, home /home/deploy; no yori there yet");
    assert_eq!(s["connect"]["run"]["steps"][3]["label"], "Copying Yori");
    app.keep_task_shot("M5f", "add-machine-copying");
    std::fs::write(stand_in_dir.join("go"), "").unwrap();
    // Lingering turned on without asking.
    // Done: the card closes itself, the footer says so, its tab closes.
    let s = app.until("build-box added", |s| {
        s["connect"]["card"] == false && s["message"] == "build-box is connected" && s["connect"]["run"].is_null()
    });
    assert!(pane(&s, &run_pane).is_none(), "its tab closed");
    app.keep_task_shot("M5f", "add-machine-done");

    // SSH refusing the key: the step red, one plain line, what was undone.
    app.run("machine.connect");
    app.until("the card again", |s| s["connect"]["shows"] == "list");
    app.type_text("refused@127.0.0.1\n");
    app.until("reaching", |s| s["connect"]["run"]["reaching"] == true);
    app.until("asking for a password", |s| s["connect"]["editing"] == "password");
    app.type_text("wrong\n");
    let s = app
        .until("failed, the card back", |s| s["connect"]["card"] == true && s["connect"]["run"]["state"] == "failed");
    let run = &s["connect"]["run"];
    assert_eq!(run["steps"][0]["state"], "failed", "{run}");
    assert_eq!(run["failed"]["said"], "SSH refused the key for refused@127.0.0.1");
    assert_eq!(run["failed"]["undone"], "nothing of Yori was left there");
    let labels = yori_automation::state::labels(&s);
    for want in ["Try again", "Show details", "Back"] {
        assert!(labels.contains(&want), "no {want:?}: {labels:?}");
    }
    app.keep_task_shot("M5f", "add-machine-failed");
    eprintln!("{}", json!({"check": "connect", "paired": "desk", "added": ["lab", "build-box"]}));
    drop(desk);
    drop(lab);
}

/// How many sessions `many` starts on its machine.
const MANY_SESSIONS: usize = 200;
/// How many tabs `many` has open.
const MANY_TABS: usize = 40;

/// The app's resident memory, in MiB (Linux; `None` elsewhere).
fn rss_mib(pid: u32) -> Option<f64> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let kb: f64 =
        status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?.trim().trim_end_matches(" kB").trim().parse().ok()?;
    Some(kb / 1024.0)
}

/// Many: 200 sessions on this check's machine, each a
/// shell-less `cat` in a folder of its own, and two folders of 600 and 400
/// files expanded: over 1000 sidebar rows, of which only those on screen
/// are drawn; a folder past 500 rows says "N more"; 40 tabs open; then the
/// sidebar scrolled by the wheel, end to end, each scroll a frame, its
/// frame times against the budget (a scroll frame within one refresh;
/// the Mac's budget, Linux's reported). With `YORI_SMOKE_MEASURE` it
/// scrolls 1000 times rather than 300. Bounded: 200 terminals of `cat`, at
/// most a minute to start them, and the scrolls each waited for.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn many() {
    let measure = std::env::var_os("YORI_SMOKE_MEASURE").is_some();
    let mut app = Smoke::with_settings("many", Some("cursor_blink = false\n"), (960.0, 640.0), &[]);
    app.until_ready();
    let me = app.local_name();
    let started = Instant::now();
    let mut sessions = Vec::new();
    for i in 0..MANY_SESSIONS {
        sessions.push(app.start_in(&format!("w/s{i:03}"), Some(&["/bin/cat"])).session);
        assert!(started.elapsed() < 6 * WAIT, "{i} sessions started in a minute");
    }
    let start_ms = started.elapsed().as_secs_f64() * 1000.0;
    for (dir, n) in [("fa", 600), ("fb", 400)] {
        std::fs::create_dir_all(app.h().join(dir)).unwrap();
        for i in 0..n {
            std::fs::write(app.h().join(format!("{dir}/f{i:04}")), "").unwrap();
        }
    }
    app.input(json!([{"type": "focus", "focused": true}]));
    app.until("every session listed", |s| s["sidebar"]["sessions"].as_array().is_some_and(|r| r.len() > MANY_SESSIONS));
    let id = app.state()["sidebar"]["machines"][0]["id"].as_str().unwrap().to_string();
    app.run_with("folder.toggle", &[&me, "fa"]);
    app.run_with("folder.toggle", &[&me, "fb"]);
    let s = app.until("fa and fb listed", |s| {
        tree_rows(s, &id, "fa").len() > 500 && entry_names(&tree_rows(s, &id, "fb")).len() == 400
    });
    // 500 rows of a folder, then "N more".
    let fa = tree_rows(&s, &id, "fa");
    assert_eq!(entry_names(&fa).len(), 500);
    assert!(fa.iter().any(|r| r["kind"] == "more" && r["more"] == 100), "fa's \"100 more\"");
    let count = |s: &Value, key: &str| s["sidebar"][key].as_array().map(|a| a.len()).unwrap_or(0);
    let rows =
        count(&s, "machines") + count(&s, "sessions") + count(&s, "files") + count(&s, "pins") + count(&s, "agents");
    assert!(rows >= 1000, "{rows} sidebar rows");
    let drawn = |s: &Value| {
        ["machines", "sessions", "files"]
            .iter()
            .flat_map(|k| s["sidebar"][*k].as_array().cloned().unwrap_or_default())
            .filter(|r| r["rect"].is_object())
            .count()
    };
    let on_screen = drawn(&s);
    assert!(on_screen <= 40, "only the rows on screen are drawn: {on_screen} of {rows}");

    // 40 tabs: the first launch's, and 39 of the sessions.
    for session in sessions.iter().take(MANY_TABS - 1) {
        app.run_with("session.open", &[session.as_str()]);
    }
    let s = app.until_within(3 * WAIT, "40 tabs, every pane running", |s| {
        s["tabs"].as_array().is_some_and(|t| t.len() == MANY_TABS)
            && s["panes"].as_array().is_some_and(|p| p.len() == MANY_TABS && p.iter().all(|p| p["state"] == "running"))
    });
    let refresh = s["perf"]["refresh_ms"].as_f64().unwrap();

    // The sidebar scrolled end to end: each scroll waited for its frame.
    let x = s["window"]["sidebar"]["width"].as_f64().unwrap() / 2.0;
    let scrolls = if measure { 1000 } else { 300 };
    let mut rows_by = 20;
    let mut trips = Vec::new();
    let mut ends = 0;
    let mut scrolled = 0;
    while scrolled < scrolls {
        let before = app.state();
        let (frames, at) = (before["perf"]["frames"].as_u64().unwrap(), before["sidebar"]["scroll"].as_f64().unwrap());
        let sent = Instant::now();
        app.input(json!([{"type": "scroll", "x": x, "y": 300.0, "rows": rows_by}]));
        // The scroll is taken as `input` is answered: unmoved now, it is at
        // an end, however busy the machine; back the other way.
        if app.state()["sidebar"]["scroll"].as_f64().unwrap() == at {
            rows_by = -rows_by;
            ends += 1;
            assert!(ends <= 2 * scrolls / 10 + 4, "stuck at an end of the sidebar");
            continue;
        }
        loop {
            let s = app.state();
            if s["perf"]["frames"].as_u64().unwrap() > frames {
                trips.push(sent.elapsed().as_secs_f64() * 1000.0);
                scrolled += 1;
                break;
            }
            assert!(sent.elapsed() < WAIT, "the sidebar moved, but no frame was drawn");
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    let s = app.state();
    assert!(ends >= 1, "scrolled end to end ({ends} ends reached)");
    assert!(drawn(&s) <= 40, "still only the rows on screen drawn: {}", drawn(&s));
    let frame_ms = &s["perf"]["frame_ms"];
    let measured = json!({
        "check": "many",
        "sessions": count(&s, "sessions"),
        "tabs": MANY_TABS,
        "sidebar_rows": rows,
        "rows_drawn": drawn(&s),
        "sessions_started_ms": start_ms,
        "scroll_frames": scrolled,
        "ends_reached": ends,
        // The last 256 frames: every one a scroll's (within one refresh).
        "scroll_frame_ms": {"p50": frame_ms["p50"], "p95": frame_ms["p95"], "max": frame_ms["max"]},
        "refresh_ms": refresh,
        "budget": "a scroll frame within one refresh",
        "scroll_to_frame_seen_ms": {"p50": quantile(&trips, 0.5), "p95": quantile(&trips, 0.95), "max": quantile(&trips, 1.0)},
        "app_rss_mib": app.app.as_ref().and_then(|c| rss_mib(c.id())),
    });
    eprintln!("{measured}");
}

/// The test catalog of the `editor` check: the stand-in editor, whose
/// remote form, as the shipped editor's, takes no port.
pub(super) const EDITOR_CATALOG: &str = r##"[[program]]
id = "yori-fake-editor"
name = "yori-fake-editor"
kind = "editor"
match = ["yori-fake-editor"]
detect = "yori-fake-editor"
start = ["yori-fake-editor", "{folder}"]
remote = ["yori-fake-editor", "--remote", "{ssh}", "{folder}"]
mark = { letters = "E", background = "#5AA9FF", foreground = "#0B1A2B" }
"##;

/// The stand-in for the catalog's editor: it notes what it
/// was asked to open, a line each, in `editor.opened` in the home folder,
/// and ends. Nothing runs a real editor.
/// Each argument bracketed, so one split or merged shows.
const FAKE_EDITOR: &str =
    "#!/bin/sh\nfor a; do printf '[%s]' \"$a\"; done >> \"$HOME/editor.opened\"\necho >> \"$HOME/editor.opened\"\n";

/// The editor on another machine's pins: build,
/// with no SSH address, draws its pin's editor button asking for one; it
/// opens the SSH address card, with this home's `~/.ssh/config` hosts as
/// suggestions; an address with a space is refused, saying so; a
/// suggestion picked and Enter record it, and the stand-in editor opens the
/// folder there with the remote form's argv; given a port at the command
/// line (`yori machines ssh … --port`), the button is drawn disabled with
/// the reason, and runs nothing; `machine.set-ssh` (Jump anywhere's "SSH
/// address for build…") opens the card with the address it has, Escape
/// closing it. With `YORI_SMOKE_SHOTS` it keeps a shot of each (the card has no
/// board).
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn editor() {
    let settings = "cursor_blink = false\neditor = \"yori-fake-editor\"\n";
    let mut app = Smoke::build("editor", Some(settings), (1100.0, 700.0), &[], false, false);
    let bin = app.h().join(".bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("yori-fake-editor"), FAKE_EDITOR).unwrap();
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(bin.join("yori-fake-editor"), std::fs::Permissions::from_mode(0o700)).unwrap();
    app.set_env("PATH", &format!("{}:/usr/bin:/bin", bin.display()));
    std::fs::write(app.root.join("catalog.toml"), EDITOR_CATALOG).unwrap();
    let catalog = app.root.join("catalog.toml").display().to_string();
    app.set_env("YORI_TEST_CATALOG", &catalog);
    // This check's own ssh config (its HOME is scratch): suggestions only.
    std::fs::create_dir_all(app.h().join(".ssh")).unwrap();
    std::fs::write(
        app.h().join(".ssh/config"),
        "Host build-box\n  HostName 127.0.0.1\n  User alice\nHost *.internal\n  User ops\nHost ci-box\n",
    )
    .unwrap();
    // A folder with a space: one argument still.
    std::fs::create_dir_all(app.h().join("my ci")).unwrap();
    app.add_peer("build");
    app.launch();
    app.until_ready();
    app.until_machine("build", "direct", WAIT);
    app.until("the stand-in editor found here", |s| {
        strs(&s["sidebar"]["machines"][0]["installed"]).contains(&"yori-fake-editor")
    });
    app.run_with("pin.add", &["build", "my ci"]);
    let s = app.until("build keeps the pin ci", |s| {
        s["sidebar"]["pins"].as_array().is_some_and(|p| {
            p.iter().any(|p| p["folder"] == "my ci" && p["path"].as_str().is_some_and(|f| f.starts_with('/')))
        })
    });
    let ci = s["sidebar"]["pins"].as_array().unwrap().iter().find(|p| p["folder"] == "my ci").unwrap()["path"]
        .as_str()
        .unwrap()
        .to_string();
    let opened = |n: usize| -> String {
        let path = app.h().join("editor.opened");
        wait_until(WAIT, &format!("the stand-in editor to note {n} lines"), || {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            text.lines().nth(n - 1).map(str::to_string).ok_or(text)
        })
    };
    let hover = |label: &str| {
        let s = app.state();
        let b = yori_automation::state::button(&s, label).unwrap_or_else(|| panic!("no {label:?}")).clone();
        let (x, y, w, h) = rect(&b["rect"]);
        app.input(json!([{"type": "pointer", "action": "move", "x": x + w / 2.0, "y": y + h / 2.0}]));
        app.until_drawn();
    };
    // The pointer away from everything (on the card's scrim, no tooltip).
    let away = || {
        let s = app.state();
        let (w, h) = (s["window"]["width"].as_f64().unwrap(), s["window"]["height"].as_f64().unwrap());
        app.input(json!([{"type": "pointer", "action": "move", "x": w - 4.0, "y": h - 4.0}]));
        app.until_drawn();
    };

    // No address: the button asks for one (its tooltip says so).
    let asks = "Open my ci in yori-fake-editor: needs an SSH address for build";
    let s =
        app.until("ci's editor button asking for an address", |s| yori_automation::state::button(s, asks).is_some());
    assert_eq!(Smoke::machine_row(&s, "build").unwrap()["ssh"], Value::Null);
    hover(asks);
    app.keep_task_shot("smoke", "needs-address");
    app.click(asks);
    let s = app.until("the card, with the ssh config's hosts", |s| {
        s["ssh_card"]["machine_name"] == "build" && strs(&s["ssh_card"]["suggestions"]) == ["build-box", "ci-box"]
    });
    assert_eq!(s["ssh_card"]["text"], "", "{}", s["ssh_card"]);
    assert_eq!(strs(&s["ssh_card"]["opens"]), [ci.as_str()]);
    away();
    app.keep_task_shot("smoke", "card");

    // Refused here as the daemon would, saying why: nothing recorded.
    app.input(json!([{"type": "ime", "commit": "alice@build box"}]));
    app.key("enter");
    let s = app.until("refused: no spaces", |s| {
        s["ssh_card"]["error"].as_str().is_some_and(|e| e.contains("no spaces")) && s["ssh_card"]["saving"] == false
    });
    assert_eq!(s["ssh_card"]["text"], "alice@build box");
    away();
    app.keep_task_shot("smoke", "card-refused");
    assert!(app.yori(&["machines", "--json", "--no-check"]).contains("\"ssh\":null"));

    // A suggestion picked, then Enter: recorded, and the folder opens there.
    app.click("Use build-box");
    let s = app
        .until("build-box in the field", |s| s["ssh_card"]["text"] == "build-box" && s["ssh_card"]["error"].is_null());
    assert!(s["ssh_card"]["error"].is_null());
    away();
    app.keep_task_shot("smoke", "card-typed");
    app.key("enter");
    app.until("the card closed, build's address shown", |s| {
        s["ssh_card"].is_null() && Smoke::machine_row(s, "build").is_some_and(|m| m["ssh"] == "build-box")
    });
    assert_eq!(opened(1), format!("[--remote][build-box][{ci}]"));
    let listed: Value = serde_json::from_str(&app.yori(&["machines", "--json", "--no-check"])).unwrap();
    assert_eq!(listed[0]["ssh"], json!({"address": "build-box", "port": null}));

    // A port given at the command line: the editor can't take one, so the
    // button is drawn disabled with the reason, and runs nothing.
    app.yori(&["machines", "ssh", "build", "alice@127.0.0.1", "--port", "2222"]);
    let port = "Open my ci in yori-fake-editor: yori-fake-editor can't take a port: give build a Host in \
                ~/.ssh/config and use that";
    app.until("the button disabled, saying why", |s| yori_automation::state::button(s, port).is_some());
    hover(port);
    app.keep_task_shot("smoke", "cant-take-port");
    let opens = app.state()["editor_opens"].as_u64().unwrap();
    app.click(port);
    let s = app.until("said why", |s| s["message"].as_str().is_some_and(|m| m.contains("can't take a port")));
    // Said in the click's own handling, where an editor would have been
    // asked for: none was.
    assert_eq!(s["editor_opens"].as_u64(), Some(opens), "an editor was asked for");
    let text = std::fs::read_to_string(app.h().join("editor.opened")).unwrap();
    assert_eq!(text.lines().count(), 1, "nothing more opened: {text:?}");

    // From Jump anywhere: the card with the address it has; Escape closes it.
    app.run("jump");
    app.type_text("ssh address");
    let s = app.until("Jump anywhere lists build's card", |s| {
        s["jump"]["items"]
            .as_array()
            .is_some_and(|i| i.iter().any(|i| i["kind"] == "ssh" && i["title"] == "SSH address for build…"))
    });
    let item = s["jump"]["items"].as_array().unwrap().iter().find(|i| i["kind"] == "ssh").unwrap().clone();
    assert_eq!(item["detail"], "machine · ssh alice@127.0.0.1, port 2222");
    app.key("escape");
    app.run_with("machine.set-ssh", &["build"]);
    let s = app.until("the card, its address in the field", |s| s["ssh_card"]["text"] == "alice@127.0.0.1");
    assert!(strs(&s["ssh_card"]["opens"]).is_empty());
    away();
    app.keep_task_shot("smoke", "card-from-jump");
    app.key("escape");
    app.until("closed", |s| s["ssh_card"].is_null());
    let listed: Value = serde_json::from_str(&app.yori(&["machines", "--json", "--no-check"])).unwrap();
    assert_eq!(listed[0]["ssh"], json!({"address": "alice@127.0.0.1", "port": 2222}), "Escape recorded nothing");
}
