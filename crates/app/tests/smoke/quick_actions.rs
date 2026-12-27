//! Quick actions in the real app: Settings → Quick actions form, live preview,
//! icon/tint picker, and Jump anywhere in wide and narrow windows.

use super::*;
use yori_automation::state::button;

fn opens_quick_actions_section(app: &Smoke) {
    app.key("cmd-,");
    if button(&app.state(), "Settings: Quick actions").is_none() {
        app.click_button("Settings section: ");
    }
    app.until("the Quick actions section to pick", |s| button(s, "Settings: Quick actions").is_some());
    app.click_button("Settings: Quick actions");
    app.until("the Quick actions section", |s| button(s, "New group").is_some());
}

fn scroll_and_click(app: &Smoke, label: &str) {
    let b = wait_until(WAIT, &format!("{label} in view"), || {
        let s = app.state();
        let (w, h) = (s["window"]["width"].as_f64().unwrap(), s["window"]["height"].as_f64().unwrap());
        let Some(b) = button(&s, label).cloned() else {
            app.input(json!([{"type": "scroll", "x": w - 100.0, "y": h / 2.0, "rows": 4}]));
            return Err(s);
        };
        let (_, y, _, bh) = rect(&b["rect"]);
        if bh >= 20.0 && y >= 272.0 && y + bh <= h - 20.0 {
            return Ok(b);
        }
        let rows = if y < h / 2.0 { -4 } else { 4 };
        app.input(json!([{"type": "scroll", "x": w - 100.0, "y": h / 2.0, "rows": rows}]));
        Err(s)
    });
    app.click_rect(&b["rect"]);
}

/// Settings → Quick actions form in wide (1440×900) and narrow (700×640)
/// windows: surface tabs, live preview, snippet icon/tint picker, create, and
/// Jump anywhere discovery.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn quick_actions_form() {
    for (label, window) in [("wide", (1440.0, 900.0)), ("narrow", (700.0, 640.0))] {
        let app = Smoke::with_settings("quick-actions-form", None, window, &[]);
        app.until_ready();
        std::fs::write(
            app.config.join("snippets.toml"),
            "[[snippet]]\nid = \"check\"\nname = \"Check\"\ncommand = \"echo ok\"\n",
        )
        .unwrap();
        app.until("snippet loaded", |s| s["snippets"]["items"].as_array().is_some_and(|i| i.len() == 1));

        opens_quick_actions_section(&app);
        if button(&app.state(), "Make your own quick action").is_none() {
            // Narrow, what can be added is behind its button.
            scroll_and_click(&app, "Add an action");
        }
        scroll_and_click(&app, "Make your own quick action");
        app.until("quick action form open", |s| s["quick_actions"]["form"].is_object());
        app.type_text("Deploy check");
        scroll_and_click(&app, "Target: Check · snippet");
        app.until("target dropdown open", |s| button(s, "Target option: Check · snippet").is_some());
        app.click_button("Target option: Check · snippet");
        scroll_and_click(&app, "Icon: rocket");
        scroll_and_click(&app, "Tint: blue");
        app.until("live preview reflects draft", |s| {
            s["quick_actions"]["preview"].as_array().is_some_and(|p| p.iter().any(|b| b["name"] == "Deploy check"))
        });
        app.keep_shot(label);
        scroll_and_click(&app, "Create quick action");
        app.until("quick action created", |s| {
            s["quick_actions"]["status"] == "saved" && s["quick_actions"]["form"]["new"] == false
        });
        app.key("cmd-k");
        app.type_text("Deploy check");
        app.until("Jump anywhere lists saved quick action", |s| {
            s["jump"]["items"]
                .as_array()
                .is_some_and(|i| i.iter().any(|x| x["kind"] == "quick_action" && x["title"] == "Deploy check"))
        });
    }
}
