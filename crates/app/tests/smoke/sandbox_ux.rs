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
    let sb = app.add_peer("Mac Sandbox");
    let fp = app.peers[sb].fingerprint.clone();

    let project = app.root.join("h/projects/demo");
    std::fs::create_dir_all(&project).unwrap();
    let cfg_dir = app.root.join("config");
    std::fs::create_dir_all(&cfg_dir).unwrap();
    let toml = format!(
        "enabled = true\nname = \"Mac Sandbox\"\nvisibility = \"both\"\nnetwork = \"internet\"\nrosetta = true\n\n[[mounts]]\nhost_path = \"{}\"\nguest_name = \"demo\"\n",
        project.display()
    );
    std::fs::write(cfg_dir.join("sandbox.toml"), toml).unwrap();

    let state_dir = app.root.join("app/sandbox/default");
    std::fs::create_dir_all(&state_dir).unwrap();
    let state_json = json!({ "fingerprint": fp, "public_key": "a".repeat(52) });
    std::fs::write(state_dir.join("state.json"), serde_json::to_vec_pretty(&state_json).unwrap()).unwrap();

    app.launch();
    app.until_ready();
    app.until_machine("Mac Sandbox", "direct", WAIT);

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
