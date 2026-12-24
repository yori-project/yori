//! `test_language_machines`: the machines' cards in Settings and Add a
//! machine's card, in the language made for tests.

use super::*;

/// What the cards draw as it is in every language: commands, settings and
/// examples to copy, with the wrapped pieces of the longer ones.
const AS_WRITTEN: [&str; 17] = [
    "user@host",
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
    let app = Smoke::with_settings("test_language_machines", settings, (1280.0, 900.0), &[]);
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

    app.run("machine.connect");
    app.until("Advanced, as adding lab left it", |s| s["connect"]["shows"] == "advanced");
    assert_card(&app);
    click_message(&app, "connect.back");
    app.until("the list", |s| s["connect"]["shows"] == "list");
    assert_card(&app);
    app.type_text("-x\n");
    app.until("refused", |s| s["connect"]["refused"].as_str().is_some_and(|why| why.starts_with('⟦')));
    assert_card(&app);
    app.run("pairing.open");
    app.until("the window open", |s| s["connect"]["pairing"]["stage"] == "waiting");
    assert_card(&app);
}

/// Every word of Add a machine's card, from its title on, is a pack's.
fn assert_card(app: &Smoke) {
    let planted = planted_on(&app.state());
    assert_words_from_packs(&texts_from(app, "commands.connect_machine"), &borrowed(&planted));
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
