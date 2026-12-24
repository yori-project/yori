//! `test_language_machines`: the machines' cards in Settings and Add a
//! machine's card, in the language made for tests.

use super::*;
use crate::part2::STAND_IN_CONNECT;
use std::os::unix::fs::PermissionsExt as _;

/// Where the stand-in for `yori connect` lets nobody in.
const REFUSED: &str = "refused@far";

/// What the cards draw as it is in every language: commands, settings and
/// examples to copy, with the wrapped pieces of the longer ones.
const AS_WRITTEN: [&str; 20] = [
    "user@host",
    "far",
    REFUSED,
    "refused@far's password:",
    "lan",
    "lan = true",
    "[network]",
    "config.toml",
    "name",
    "y1:",
    "yori",
    "yori key",
    "yori trust add",
    "yori pair --nearby",
    "build.example.com:4710",
    "network.relay",
    "off",
    "host[:port]",
    "Yori",
    "4710",
];

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_machines() {
    let settings = Some("language = \"qps-Ploc\"\n");
    let mut app = Smoke::build("test_language_machines", settings, (1280.0, 900.0), &[], false, false);
    let stand_in = app.root.join("yori");
    std::fs::write(&stand_in, STAND_IN_CONNECT).unwrap();
    std::fs::set_permissions(&stand_in, std::fs::Permissions::from_mode(0o700)).unwrap();
    app.set_env("YORI_TEST_CONNECT", &stand_in.display().to_string());
    app.launch();
    app.until_ready();
    let ours: Value = serde_json::from_str(&app.yori(&["key", "--json"])).unwrap();
    let lab = app.new_peer("lab");
    lab.yori(&["trust", "add", "--device", ours["key"].as_str().unwrap(), "--name", "laptop"]);
    app.run_with("connect.add-key", &[&lab.key, &lab.listening(), "lab"]);
    app.until_machine("lab", "direct", 2 * WAIT);

    app.run("settings.machines");
    let s = app.until("lab's card, its version known", |s| {
        let cards = s["settings"]["machines"]["cards"].as_array();
        cards.is_some_and(|all| all.iter().any(|c| c["name"] == "lab" && c["version"]["shown"].is_string()))
    });
    let title = s["buttons"].as_array().unwrap().iter().find(|b| b["message"] == "settings.section");
    let (left, ..) = rect(&title.expect("the settings' sections")["rect"]);
    let planted = planted_on(&s);
    assert_words_from_packs(&page_texts(&app, left), &borrowed(&planted));
    assert_dialogs_of_lab(&app);

    app.run("machine.connect");
    app.until("Advanced, as adding lab left it", |s| s["connect"]["shows"] == "advanced");
    assert_card(&app);
    click_message(&app, "connect.back");
    app.until("the list", |s| s["connect"]["shows"] == "list");
    assert_card(&app);
    app.type_text("-x\n");
    app.until("refused", |s| s["connect"]["refused"].as_str().is_some_and(|why| why.starts_with('⟦')));
    assert_card(&app);
    assert_failed_run(&app);
    click_message(&app, "connect.back");
    app.run("pairing.open");
    app.until("the window open", |s| s["connect"]["pairing"]["stage"] == "waiting");
    assert_card(&app);
}

/// The dialogs lab's card opens: its SSH address, and the question before it
/// is removed.
fn assert_dialogs_of_lab(app: &Smoke) {
    app.run_with("machine.set-ssh", &["lab"]);
    app.until("the SSH address asked", |s| s["ssh_card"]["machine_name"] == "lab");
    assert_from(app, "machines.ssh_address_for");
    app.key("escape");
    app.until("the SSH address left", |s| s["ssh_card"].is_null());
    app.run_with("machine.remove", &["lab"]);
    app.until("removing asked first", |s| s["prompt"]["text"].is_string());
    assert_from(app, "machines.remove_question");
    app.key("escape");
    app.until("lab kept", |s| s["prompt"].is_null());
}

/// A machine added over SSH that lets nobody in: ssh's question, then why it
/// failed.
fn assert_failed_run(app: &Smoke) {
    app.run_with("connect.install", &[REFUSED]);
    app.until("the password asked", |s| s["connect"]["editing"] == "password");
    assert_card(app);
    app.type_text("password\n");
    app.until("refused there", |s| s["connect"]["run"]["failed"].is_object());
    assert_card(app);
}

/// Every word of Add a machine's card, from its title on, is a pack's.
fn assert_card(app: &Smoke) {
    assert_from(app, "commands.connect_machine");
}

/// Every word drawn from the message `first` on is a pack's.
fn assert_from(app: &Smoke, first: &str) {
    let planted = planted_on(&app.state());
    assert_words_from_packs(&texts_from(app, first), &borrowed(&planted));
}

/// The names, addresses, keys and versions of the machines in `state`, the
/// settings file and what is typed.
fn planted_on(state: &Value) -> Vec<String> {
    let machines = &state["settings"]["machines"];
    let mut planted = names_in(state);
    planted.extend(AS_WRITTEN.map(str::to_string));
    // How long the machine on this one's loopback takes to answer.
    planted.push("<1 ms".into());
    planted.extend((1..100).map(|ms| format!("{ms} ms")));
    planted.extend(values_of(machines, &["name", "shown", "address", "fingerprint"]));
    planted.extend(values_of(&state["connect"]["fields"], &["address"]));
    planted.extend(fingerprints_drawn(machines));
    planted.extend(state["settings"]["file"].as_str().map(str::to_string));
    let addresses = machines["cards"].as_array().into_iter().flatten().flat_map(|card| card["addresses"].as_array());
    for at in addresses.flatten().filter_map(Value::as_str) {
        // Reached directly, its host is said without the port.
        planted.extend([at.to_string(), at.rsplit_once(':').map_or(at, |(host, _)| host).to_string()]);
    }
    planted
}
