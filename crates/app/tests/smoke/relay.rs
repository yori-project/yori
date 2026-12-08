//! The `relay` smoke check: a machine reached through its relay, and
//! going direct, in the real app, with a scratch `yori-relay` of the
//! check's own on loopback (never a real one), and scratch homes only.

use super::*;

/// `YORI_TEST_ADDRESSES`: the addresses a process tells, read from the
/// file it names (`yori_net::relay::TEST_ADDRESSES_VAR`).
const TEST_ADDRESSES: &str = "YORI_TEST_ADDRESSES";

/// How long a machine may take to come back on another path: its
/// connection's end noticed, and a dial through the relay.
const REDIAL: Duration = Duration::from_secs(90);

/// The `yori-relay` the check runs: `YORI_RELAY_BIN`, or this
/// workspace's, built now, as [`yori`] is.
fn yori_relay() -> PathBuf {
    static YORI_RELAY: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    YORI_RELAY
        .get_or_init(|| match std::env::var_os("YORI_RELAY_BIN") {
            Some(bin) => Ok(PathBuf::from(bin)),
            None => build_binary("yori-relay"),
        })
        .clone()
        .unwrap_or_else(|e| panic!("{e}"))
}

/// A `yori-relay` of this check's own, on 127.0.0.1 at a port the OS
/// picks, keeping its key in a scratch home and known by its pin; killed
/// when dropped.
struct ScratchRelay {
    child: Child,
    /// As `network.relay` writes it: `127.0.0.1:<port>#sha256:…`.
    written: String,
    /// As a person reads it: `127.0.0.1:<port>`.
    shown: String,
}

impl Drop for ScratchRelay {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl ScratchRelay {
    /// Start one, its home under `root`, and wait for the line it starts
    /// with: `yori-relay: listening on <address> (UDP and TCP); its pin is
    /// sha256:…`.
    fn start(root: &Path) -> ScratchRelay {
        let home = root.join("relay-home");
        std::fs::create_dir_all(&home).unwrap();
        let mut child = Command::new(yori_relay())
            .args(["--listen", "127.0.0.1:0"])
            .env_clear()
            .env("YORI_HOME", &home)
            .env("PATH", "/usr/bin:/bin")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("starting yori-relay");
        let stderr = std::io::BufReader::new(child.stderr.take().unwrap());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            use std::io::BufRead as _;
            for line in stderr.lines().map_while(Result::ok) {
                if line.contains("listening on") {
                    let _ = tx.send(line);
                }
            }
        });
        let line = rx.recv_timeout(DAEMON_START).expect("the relay never said where it listens");
        let words: Vec<&str> = line.split_whitespace().collect();
        let at = words[words.iter().position(|w| *w == "on").unwrap() + 1];
        let pin = words.last().unwrap();
        ScratchRelay { child, written: format!("{at}#{pin}"), shown: at.to_string() }
    }
}

/// Give the home whose `config.toml` is `config` the relay `written`.
fn at_relay(config: &Path, written: &str) {
    let was = std::fs::read_to_string(config).unwrap();
    let now = was.replacen("[network]\n", &format!("[network]\nrelay = \"{written}\"\n"), 1);
    assert_ne!(now, was, "{} has its [network] table", config.display());
    std::fs::write(config, now).unwrap();
}

/// Studio's card in Settings › Machines.
fn card(s: &Value) -> Option<&Value> {
    s["settings"]["machines"]["cards"].as_array()?.iter().find(|c| c["name"] == "studio")
}

/// The bar of a pane of studio's, among the panes shown.
fn studio_bar(s: &Value, session: &str) -> Option<Value> {
    s["panes"].as_array()?.iter().find(|p| p["session"] == session).map(|p| p["bar"].clone())
}

/// A machine reached through its relay, going direct, its card's relay,
/// and an invite for anywhere. Studio, a scratch peer at the check's
/// relay, is first dialed at its address: direct, as its row says; its
/// pane's bar says nothing of the path.
/// Its card turns its relay on (studio is asked, from this device). Studio
/// then moves off that address (its daemon on another port): only its
/// relay reaches it, the row says "relay". It tells where it
/// is now inside that connection: the app's connection moves to the direct
/// path. Turning its relay off is refused (this device reaches it through
/// its relay), in the machine's words. Share makes a code for anywhere,
/// joined at studio's `y1:` address. With `YORI_SMOKE_SHOTS`, shots of each:
/// `smoke-relay-*.png`.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn relay() {
    let mut app = Smoke::build("relay", None, (1440.0, 900.0), &[], false, false);
    let relay = ScratchRelay::start(&app.root);
    at_relay(&app.home.join("config.toml"), &relay.written);
    // This machine tells no address of its own: a run's machines are all
    // on loopback, where it would otherwise reach studio around the relay.
    app.set_env(TEST_ADDRESSES, &app.root.join("tells-nothing").display().to_string());
    let studio = app.add_peer("studio");
    let told = {
        let peer = &mut app.peers[studio];
        peer.stop();
        at_relay(&peer.home.join("config.toml"), &relay.written);
        let told = peer.home.join("reachable-at");
        peer.env.retain(|(k, _)| k != TEST_ADDRESSES);
        peer.env.push((TEST_ADDRESSES.into(), told.display().to_string()));
        peer.start();
        told
    };
    let term = app.peers[studio].start_terminal(Some(&["/bin/cat"]), false);
    let session = term.session.as_str().to_string();
    app.launch();
    app.input(json!([{"type": "focus", "focused": true}]));
    app.until_machine("studio", "direct", DAEMON_START);
    let r = app.try_run("session.open", &[session.as_str(), "studio"]);
    assert_eq!(r["ok"], true, "{r}");
    let s = app.until("studio's pane", |s| studio_bar(s, &session).is_some());
    let bar = studio_bar(&s, &session).unwrap();
    assert!(bar.get("path").is_none(), "a pane's bar says nothing of the path: {bar}");
    app.keep_task_shot("smoke", "relay-direct");

    turns_studio_s_relay_on(&app);
    studio_moves_off_its_address(&mut app, studio);
    let s = app.until_machine("studio", "relay", REDIAL);
    let tip = s["tooltip"].as_str().unwrap_or_default().to_string();
    assert!(tip.starts_with(&format!("through {} · ", relay.shown)), "{tip}");
    app.keep_task_shot("smoke", "relay-relayed");

    // Studio tells where it is now: the connection goes direct.
    let at = app.peers[studio].listening();
    std::fs::write(&told, at).unwrap();
    app.until_machine("studio", "direct", REDIAL);
    app.keep_task_shot("smoke", "relay-gone-direct");

    turning_it_off_is_refused(&app);
    makes_a_code_for_anywhere(&app, &session, &relay.written);
}

/// Studio's card turns its relay on: asked, then done, the switch on.
fn turns_studio_s_relay_on(app: &Smoke) {
    app.run("settings.machines");
    // Its relay, as studio told its owner's client and the home keeps it:
    // the switch off, and turned on from here.
    let off = |c: &Value| c["relay"]["switch"]["on"] == false && c["relay"]["switch"]["enabled"] == true;
    let s = app.until("studio's switch, off, its relay known", |s| card(s).is_some_and(off));
    let relay = card(&s).unwrap()["relay"].clone();
    assert!(relay["help"].as_str().is_some_and(|h| h.starts_with("Off: dialed only at 127.0.0.1:")), "{relay}");
    super::settings_machines::scroll_to_and_click(app, "Reach studio from anywhere, through its relay");
    let on = |c: &Value| c["relay"]["switch"]["on"] == true;
    let said = |c: &Value| {
        c["relay"]["note"]["text"].as_str().is_some_and(|t| t.starts_with("✓ studio is dialed through its relay"))
    };
    app.until("studio's relay on, and said", |s| card(s).is_some_and(|c| on(c) && said(c)));
    app.keep_task_shot("smoke", "relay-on");
}

/// Studio's daemon goes to another port: the address this home dials it
/// at reaches nothing, so only its relay does.
fn studio_moves_off_its_address(app: &mut Smoke, studio: usize) {
    let peer = &mut app.peers[studio];
    peer.stop();
    let config = peer.home.join("config.toml");
    let was = std::fs::read_to_string(&config).unwrap();
    let now: String = was.lines().filter(|l| !l.starts_with("port = ")).map(|l| format!("{l}\n")).collect();
    std::fs::write(&config, now).unwrap();
    peer.port = OnceLock::new();
    peer.start();
}

/// Off is refused while this device reaches studio through its relay:
/// the card says the machine's words, and the switch is on again. The
/// home is told off first and told back once studio refuses, and its
/// listing reaches the app apart from the refusal, so the switch may
/// show off for a moment beside the refusal before it is back on.
fn turning_it_off_is_refused(app: &Smoke) {
    app.run("settings.machines");
    app.until("studio's card", |s| card(s).is_some());
    super::settings_machines::scroll_to_and_click(app, "Reach studio from anywhere, through its relay");
    let refused_on = |c: &Value| c["relay"]["note"]["refused"] == true && c["relay"]["switch"]["on"] == true;
    let s = app.until("the refusal, the switch on again", |s| card(s).is_some_and(refused_on));
    let relay = card(&s).unwrap()["relay"].clone();
    assert!(relay["note"]["text"].as_str().is_some_and(|t| t.contains("through its relay now")), "{relay}");
    app.keep_task_shot("smoke", "relay-off-refused");
}

/// Share, on studio's session, makes a code for anywhere: joined at
/// studio's `y1:` address at the relay.
fn makes_a_code_for_anywhere(app: &Smoke, session: &str, written: &str) {
    let r = app.try_run("session.open", &[session, "studio"]);
    assert_eq!(r["ok"], true, "{r}");
    app.until("studio's pane focused", |s| focused(s).is_some_and(|p| p["session"] == session));
    app.key("cmd-s");
    let s = app.until("the Share dialog, read", |s| s["share"]["read"] == true);
    assert_eq!(s["share"]["from"], "networks", "this machine's networks by default");
    app.click_button("Anywhere, through its relay");
    app.until("anywhere chosen", |s| s["share"]["from"] == "anywhere");
    app.click_button("Make key code");
    let s = app.until("a code for anywhere", |s| s["share"]["code"]["anywhere"].is_string());
    let address = s["share"]["code"]["anywhere"].as_str().unwrap();
    assert!(address.starts_with("y1:") && address.ends_with(&format!("@{written}")), "{address}");
    let line = s["share"]["code"]["line"].as_str().unwrap_or_default();
    assert!(line.ends_with(&format!("--at {address}")), "{line}");
    app.keep_task_shot("smoke", "relay-anywhere-code");
}
