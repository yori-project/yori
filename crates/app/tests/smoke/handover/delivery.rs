use super::*;

#[test]
#[ignore = "needs a display server and checked handover daemon"]
fn handover_checked_delivery() {
    let _clipboard = clipboard_turn();
    let app = fixture::application("handover_checked_delivery");
    let initial = app.state();
    let source = focused(&initial).unwrap()["id"].as_str().unwrap().to_string();
    open(&app, &source);
    app.key(if cfg!(target_os = "macos") { "cmd-a" } else { "ctrl-a" });
    let brief = "Task\nreviewed stand-in task 日本\nNext steps\nverify without submission";
    app.type_text(brief);
    app.click("Choose an agent");
    app.click("Start chosen agent");
    let ready = app.until("checked destination prompt", |state| {
        state["handover"]["phase"] == "review-destination"
            && focused(state).is_some_and(|pane| shows_line(pane, "handover stand-in prompt ready"))
    });
    let destination = focused(&ready).unwrap()["id"].as_str().unwrap().to_string();
    assert_ne!(destination, source);
    assert_eq!(ready["tabs"].as_array().unwrap().len(), initial["tabs"].as_array().unwrap().len() + 1);
    assert_eq!(pane(&ready, &source).unwrap()["machine"], pane(&ready, &destination).unwrap()["machine"]);
    let actual_folder = std::fs::read_to_string(app.root.join("handover-fixture/cwd")).unwrap();
    assert_eq!(actual_folder, app.h().to_str().unwrap());
    let argv = std::fs::read(app.root.join("handover-fixture/argv")).unwrap();
    assert_eq!(serde_json::from_slice::<Vec<String>>(&argv).unwrap(), fixture::expected_argv(&app));
    assert!(!app.yori(&["ls"]).contains("reviewed stand-in task"));
    assert!(fixture::received(&app).is_empty());
    app.click("Handover: review brief after checking the intended agent prompt");
    app.click("Show destination prompt");
    app.click("Handover: review brief after checking the intended agent prompt");
    app.input(json!([{"type":"ime", "target":"handover", "preedit":"private pending composition"}]));
    app.click("Show destination prompt");
    app.click("Handover: review brief after checking the intended agent prompt");
    app.input(json!([{"type":"ime", "target":"handover", "preedit":""}]));
    app.click("Copy reviewed brief");
    assert_eq!(clipboard_text(&app), brief);
    assert!(fixture::received(&app).is_empty(), "raising destination cannot retarget pending IME commit");
    app.keep_shot("review-before-explicit-paste");
    app.click("Prompt ready: paste without Enter");
    let sent = app.until("checked bytes receipt", |state| state["handover"]["phase"] == "bytes-sent");
    let expected = format!("\x1b[200~{brief}\x1b[201~").into_bytes();
    wait_until(WAIT, "stand-in receives exact bracketed brief without Enter", || {
        let actual = fixture::received(&app);
        if actual == expected {
            Ok(())
        } else {
            Err(Seen(format!("received {} of {} bytes", actual.len(), expected.len())))
        }
    });
    assert_eq!(pane(&sent, &source).unwrap()["state"], "running");
    assert!(!sent.to_string().contains("reviewed stand-in task"));
    app.click("Close brief");
    app.run("tab.select-1");
    app.type_text("printf 'original-still-running\\n'\n");
    app.until("original remains usable", |state| {
        pane(state, &source).is_some_and(|pane| shows_line(pane, "original-still-running"))
    });
    assert_eq!(fixture::received(&app), expected);
}
