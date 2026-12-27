//! Microphone pass-through app scenarios (M10i: S-226..S-230).

mod helpers;

use super::app::{cd, has_a_repository};
use crate::prelude::*;
use helpers::{
    find_pane, mic_toggle_key, paired_studio, pcm_s16le_peak, pcm_s16le_peak_after, sees_mic_paused, sees_mic_state,
    sees_pane_mic, start_parecord, wait_audible,
};

/// S-226: global mic toggle streams to the focused remote Linux terminal, follows focus across panes, pauses on non-terminal or local panes, and closes capture when off.
#[scenario(id = "S-226", tags = ["app", "network"])]
async fn global_mic_toggle_follows_focus_and_streams_real_audio(w: &mut World) -> Result<()> {
    let (laptop, studio, bob, alice) = paired_studio(w).await?;
    let a = bob.start(&studio, "agent-a", Program::Shell).await?;
    let b = bob.start(&studio, "agent-b", Program::Shell).await?;
    bob.attach(&a).await?;
    bob.attach(&b).await?;

    let lou = w.person("lou").owner_on(&laptop).await?;
    let local = lou.start(&laptop, "local", Program::Shell).await?;
    lou.attach(&local).await?;

    let raw_a = studio.home().join("s226-a.raw");
    let raw_b = studio.home().join("s226-b.raw");
    start_parecord(&bob, &a, &raw_a, "reca").await?;
    start_parecord(&bob, &b, &raw_b, "recb").await?;

    alice.opens_session(&a).await?;
    alice.opens_session(&b).await?;
    alice.opens_session(&local).await?;
    alice.goes_to_the_pane_of(&a).await?;

    // Toggle global mic ON: real Opus audio reaches agent-a while agent-b stays silent.
    alice.does("mic.toggle", &[]).await?;
    sees_mic_state(&alice, "live").await?;
    sees_pane_mic(&alice, &a, "live").await?;
    let (len_a_after_live, _) = wait_audible(&raw_a, 0, Duration::from_secs(5)).await?;
    let (_, peak_b_early) = pcm_s16le_peak(&raw_b);
    anyhow::ensure!(peak_b_early < 400, "agent-b must stay silent while agent-a is focused (peak={peak_b_early})");

    // Switching focus to agent-b routes audio there immediately and flushes agent-a.
    let len_b_before = pcm_s16le_peak(&raw_b).0;
    alice.goes_to_the_pane_of(&b).await?;
    sees_pane_mic(&alice, &b, "live").await?;
    alice.sees_that("counted the live switch", |s| s["mic"]["switched_count"].as_u64() >= Some(1)).await?;
    wait_audible(&raw_b, len_b_before, Duration::from_secs(5)).await?;
    tokio::time::sleep(Duration::from_millis(160)).await;
    let (_, peak_a_after_switch) = pcm_s16le_peak_after(&raw_a, len_a_after_live + 6400);
    anyhow::ensure!(
        peak_a_after_switch < 500,
        "agent-a must stop receiving audio after switch (peak={peak_a_after_switch})"
    );

    // Focusing Settings pauses remote pass-through; focusing local terminal pauses too.
    alice.does("settings.open", &[]).await?;
    sees_mic_paused(&alice, "non_terminal").await?;
    alice.goes_to_the_pane_of(&local).await?;
    sees_mic_paused(&alice, "local_terminal").await?;
    let local_t = local.clone();
    alice
        .sees_that("local terminal draws no pass-through mic button", move |s| {
            find_pane(s, &local_t).is_some_and(|p| p["bar"]["mic"].is_null())
        })
        .await?;

    // Returning to a remote terminal resumes automatically; toggling OFF closes capture.
    alice.goes_to_the_pane_of(&a).await?;
    sees_mic_state(&alice, "live").await?;
    alice.does("mic.toggle", &[]).await?;
    alice
        .sees_that("mic is off and toggled_on is false", |s| {
            s["mic"]["toggled_on"] == false && s["mic"]["state"] != "live"
        })
        .await?;

    bob.types(&a, "pkill -f 'parecord.*s226-' || true; echo done_a\r").await?;
    bob.sees(&a, "done_a").await?;
    Ok(())
}

/// S-227: shared session microphone authority shows other_live and live_elsewhere, allows takeover across devices, stops immediately on hand-over, and pauses Viewers.
#[scenario(id = "S-227", tags = ["app", "network"])]
async fn shared_session_mic_authority_presence_and_takeover(w: &mut World) -> Result<()> {
    let studio = w.machine("studio").await?;
    let laptop = w.machine("laptop").await?;
    let desktop = w.machine("desktop").await?;
    let kai_box = w.machine("kai-box").await?;
    w.pairs(&laptop, &studio).await?;
    w.pairs(&desktop, &studio).await?;

    let at_laptop = w.person("alice").on(&laptop).connects_to(&studio).await?;
    let api = at_laptop.start(&studio, "api", Program::Shell).await?;
    let invite = at_laptop.invites(&api, Role::Editor).await?;
    let kai_cli = w.person("kai").cli().on(&kai_box).joins_with(&invite, &api).await?;
    kai_cli.drives(&api).await?;
    kai_cli.detach(&api).await?;

    let alice = w.person("alice").on(&laptop).app().await?;
    let alice_desk = w.person("alice").on(&desktop).app().await?;
    let kai = w.person("kai").on(&kai_box).app().await?;
    alice.opens_app().await?;
    alice_desk.opens_app().await?;
    kai.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice_desk.sees_machine(&studio, MachineState::Direct).await?;
    kai.sees_machine(&studio, MachineState::Direct).await?;

    alice.opens_session(&api).await?;
    alice.drives(&api).await?;
    alice_desk.opens_session(&api).await?;
    kai.opens_session(&api).await?;
    kai.is_watching(&api).await?;

    // Alice passes mic on laptop: Kai sees other_live; Alice's second device sees live_elsewhere.
    alice.does("mic.toggle", &[]).await?;
    sees_mic_state(&alice, "live").await?;
    sees_pane_mic(&kai, &api, "other_live").await?;
    sees_pane_mic(&alice_desk, &api, "live_elsewhere").await?;

    // Alice's desktop takes over the mic: laptop turns off cleanly (TakenOver).
    alice_desk.does("mic.toggle", &[]).await?;
    sees_mic_state(&alice_desk, "live").await?;
    alice.sees_that("laptop stopped when desktop took over", |s| s["mic"]["toggled_on"] == false).await?;

    // Handing control to Kai stops desktop's stream immediately; Kai can now pass mic.
    alice_desk.does("drive.hand-over", &["kai"]).await?;
    kai.drives(&api).await?;
    sees_mic_paused(&alice_desk, "watching").await?;
    kai.does("mic.toggle", &[]).await?;
    sees_mic_state(&kai, "live").await?;
    sees_pane_mic(&alice, &api, "other_live").await?;

    // Downgrading Kai to Viewer stops Kai's mic and puts Kai into paused (viewer_role).
    alice.goes_to_the_pane_of(&api).await?;
    alice.presses("cmd-s").await?;
    alice.sees_the_share_dialog("api").await?;
    alice.scrolls_to("Role of kai: Watch only").await?;
    alice.clicks("Role of kai: Watch only").await?;
    sees_mic_paused(&kai, "viewer_role").await?;
    Ok(())
}

/// S-228: OS window unfocus keeps the mic live, machine disconnect shuts off without silent resume, and closing a pane pauses cleanly.
#[scenario(id = "S-228", tags = ["app", "network"])]
async fn lifecycle_safety_unfocus_disconnect_and_pane_close(w: &mut World) -> Result<()> {
    let (_laptop, studio, bob, alice) = paired_studio(w).await?;
    let dev = bob.start(&studio, "dev", Program::Shell).await?;
    bob.attach(&dev).await?;

    alice.opens_session(&dev).await?;
    alice.does("mic.toggle", &[]).await?;
    sees_mic_state(&alice, "live").await?;

    // Switching OS focus away to a browser/docs keeps the mic live.
    alice.focuses_window(false).await?;
    tokio::time::sleep(Duration::from_millis(120)).await;
    sees_mic_state(&alice, "live").await?;
    alice.focuses_window(true).await?;

    // System sleep / screen lock immediately shuts off the mic completely.
    alice.system_sleeps_or_locks().await?;
    alice
        .sees_that("auto-offs mic on sleep or screen lock", |s| {
            s["mic"]["toggled_on"] == false && s["mic"]["state"] == "off"
        })
        .await?;

    // Re-arm for the remote disconnect check.
    alice.does("mic.toggle", &[]).await?;
    sees_mic_state(&alice, "live").await?;

    // Remote machine disconnect auto-offs the mic and never silently resumes on reconnect.
    studio.daemon_crashes().await?;
    let timers = yori_proto::timers::get();
    let within = if cfg!(target_os = "linux") {
        timers.idle_timeout + Duration::from_secs(2)
    } else {
        timers.idle_timeout + timers.handshake_time + Duration::from_secs(10)
    };
    alice.sees_machine(&studio, MachineState::Offline).within(within).await?;
    alice
        .sees_that("auto-offs mic on remote disconnect", |s| {
            s["mic"]["toggled_on"] == false && s["mic"]["state"] == "off"
        })
        .await?;

    studio.daemon_starts_again().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    tokio::time::sleep(Duration::from_millis(200)).await;
    alice
        .sees_that("never silently resumes mic when machine returns", |s| {
            s["mic"]["toggled_on"] == false && s["mic"]["state"] == "off"
        })
        .await?;

    // Closing the focused remote pane while live returns focus to the local `home` tab and pauses cleanly.
    alice.opens_session(&dev).await?;
    alice.does("mic.toggle", &[]).await?;
    sees_mic_state(&alice, "live").await?;
    alice.does("pane.close", &[]).await?;
    sees_mic_paused(&alice, "local_terminal").await?;
    Ok(())
}

/// S-229: Settings device selection persists across restart, the opt-in test meter runs locally, and the shortcut toggles mic pass-through.
#[scenario(id = "S-229", tags = ["app", "network"])]
async fn settings_device_persistence_test_meter_and_shortcut(w: &mut World) -> Result<()> {
    let (_laptop, studio, bob, alice) = paired_studio(w).await?;
    let dev = bob.start(&studio, "dev", Program::Shell).await?;
    bob.attach(&dev).await?;

    // Select a pinned mic device in settings.toml and verify it persists across restart.
    alice.sets_setting("mic_device", "harness-usb").await?;
    alice.sees_that("applies mic_device setting", |s| s["mic"]["device"] == "harness-usb").await?;
    alice.quits_app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.sees_that("mic_device persisted across restart", |s| s["mic"]["device"] == "harness-usb").await?;

    // Opt-in local test meter in Settings → Agents & sounds starts and stops without streaming.
    alice.does("settings.open", &[]).await?;
    alice.clicks("Settings: Agents & sounds").await?;
    alice.scrolls_to("Test microphone").await?;
    alice.clicks("Test microphone").await?;
    alice
        .sees_that("local test meter is running without streaming", |s| {
            s["mic"]["testing_meter"] == true && s["mic"]["toggled_on"] == false
        })
        .await?;
    alice.clicks("Stop test").await?;
    alice.sees_that("local test meter stopped", |s| s["mic"]["testing_meter"] == false).await?;

    // Keyboard shortcut toggles mic ON and OFF on the focused remote terminal.
    alice.opens_session(&dev).await?;
    alice.presses(mic_toggle_key()).await?;
    sees_mic_state(&alice, "live").await?;
    alice.presses(mic_toggle_key()).await?;
    sees_mic_state(&alice, "off").await?;
    Ok(())
}

/// S-230: a narrow pane bar drops an off mic button but pins a live mic, and shows listening_muted when a remote program records while muted.
#[scenario(id = "S-230", tags = ["app", "network"])]
async fn narrow_pane_bar_pins_live_mic_and_shows_listening_muted(w: &mut World) -> Result<()> {
    let (_laptop, studio, bob, alice) = paired_studio(w).await?;
    has_a_repository(&bob, &studio, "api").await?;
    let dev = bob.start(&studio, "api", Program::Shell).await?;
    bob.attach(&dev).await?;
    let deep = "api/services/the-folder-deep-enough-to-crowd-a-narrow-bar";
    bob.types(&dev, &format!("mkdir -p \"$HOME/{deep}\" && {}\r", cd(&format!("\"$HOME/{deep}\"")))).await?;

    alice.opens_session(&dev).await?;
    alice.sees_pane_bar(&dev, Some("main"), Some((0, 0))).await?;

    // Remote process opens PulseAudio recording while mic is muted -> listening_muted cue.
    bob.types(&dev, "parecord --raw --format=s16le --rate=16000 --channels=1 /dev/null & echo listen_pid=$!\r").await?;
    bob.sees(&dev, "listen_pid=").await?;
    sees_pane_mic(&alice, &dev, "listening_muted").await?;
    sees_mic_state(&alice, "listening_muted").await?;

    // Split to make the pane narrow, then toggle mic ON: live mic must stay pinned (never dropped).
    let _right = alice.splits(&dev).await?;
    alice.goes_to_the_pane_of(&dev).await?;
    alice.does("mic.toggle", &[]).await?;
    sees_mic_state(&alice, "live").await?;
    let dev_t = dev.clone();
    alice
        .sees_that("narrow pane bar drops folder while pinning live mic", move |s| {
            find_pane(s, &dev_t).is_some_and(|p| {
                p["bar"]["mic"]["state"] == "live"
                    && p["bar"]["mic"]["hot"] == true
                    && p["bar"]["dropped"]
                        .as_array()
                        .is_some_and(|d| d.contains(&"folder".into()) && !d.contains(&"mic".into()))
            })
        })
        .await?;

    bob.types(&dev, "pkill -f 'parecord.*dev/null' || true; echo done_listen\r").await?;
    bob.sees(&dev, "done_listen").await?;
    Ok(())
}
