//! Mac Sandbox inline UX inside Settings → Machines and the secure computer
//! icon in the sidebar (M10j).

use super::*;

/// Renders the expanded inline Trust protection controls inside `This machine`
/// alongside a paired `Mac Sandbox` peer showing the secure computer icon in
/// the left-hand sidebar (dark and light themes).
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn sandbox_ux() {
    let mut app = Smoke::build("sandbox-ux", Some("cursor_blink = false\n"), (1100.0, 900.0), &[], false, false);
    let _sb = app.add_peer("Mac Sandbox");

    // Stop the local daemon so we can mark the paired peer as daemon-classified
    // sandbox in trust.json and write daemon-owned sandbox/config.toml before
    // the app launches and reconnects.
    app.yori(&["stop"]);
    let trust_path = app.root.join("home/trust.json");
    let mut trust: Value = serde_json::from_str(&std::fs::read_to_string(&trust_path).unwrap()).unwrap();
    let entry = trust["machines"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|m| m["name"] == "Mac Sandbox")
        .expect("Mac Sandbox entry in trust.json");
    entry["is_sandbox"] = json!(true);
    std::fs::write(&trust_path, serde_json::to_vec_pretty(&trust).unwrap()).unwrap();

    let project = app.root.join("h/projects/demo");
    std::fs::create_dir_all(&project).unwrap();
    let sandbox_dir = app.root.join("home/sandbox");
    std::fs::create_dir_all(&sandbox_dir).unwrap();
    let toml = format!(
        "enabled = true\nname = \"Mac Sandbox\"\nnetwork = \"internet\"\nrosetta = true\n\n[[mounts]]\nhost_path = \"{}\"\nguest_name = \"demo\"\n",
        project.display()
    );
    std::fs::write(sandbox_dir.join("config.toml"), toml).unwrap();

    app.launch();
    app.until_ready();
    app.until_machine("Mac Sandbox", "direct", WAIT);
    app.until("Mac Sandbox classified as sandbox in sidebar", |s| {
        s["sidebar"]["machines"]
            .as_array()
            .and_then(|arr| arr.iter().find(|m| m["name"] == "Mac Sandbox"))
            .is_some_and(|m| m["sandbox"] == true)
    });

    app.run("settings.machines");
    app.until("Machines section with expanded Trust protection", |s| {
        s["settings"]["section"] == "machines"
            && yori_automation::state::button(s, "Show both").is_some()
            && yori_automation::state::button(s, "Internet (LAN blocked)").is_some()
            && yori_automation::state::button(s, "Reset sandbox…").is_some()
    });
    let s = app.state();
    let (w, h) = (s["window"]["width"].as_f64().unwrap(), s["window"]["height"].as_f64().unwrap());
    app.input(json!([{"type": "pointer", "action": "move", "x": w - 4.0, "y": h - 4.0}]));
    app.until_drawn();
    app.keep_task_shot("smoke", "sandbox-ux-dark");

    let r = app.try_run("theme.switch", &["light"]);
    assert_eq!(r["ok"], true, "{r}");
    app.until("light", |s| s["theme"]["scheme"] == "light");
    app.until_drawn();
    app.keep_task_shot("smoke", "sandbox-ux-light");
}
