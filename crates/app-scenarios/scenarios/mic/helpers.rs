//! Shared helpers for M10i microphone pass-through app scenarios (S-226..S-230).

use crate::prelude::*;
use std::path::Path;

/// Laptop paired with remote Linux `studio`, with Bob owning `studio` and Alice
/// running the real `yori-app` on `laptop`.
pub(super) async fn paired_studio(w: &mut World) -> Result<(Machine, Machine, Person, Person)> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    w.pairs(&laptop, &studio).await?;
    let bob = w.person("bob").owner_on(&studio).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    Ok((laptop, studio, bob, alice))
}

/// Start `parecord` inside `term` writing raw 16 kHz mono s16le PCM to `path`.
pub(super) async fn start_parecord(owner: &Person, term: &Terminal, path: &Path, tag: &str) -> Result<()> {
    let cmd =
        format!("parecord --raw --format=s16le --rate=16000 --channels=1 {} & echo {tag}_pid=$!\r", path.display());
    owner.types(term, &cmd).await?;
    owner.sees(term, &format!("{tag}_pid=")).await?;
    Ok(())
}

/// Read raw s16le PCM file `path` and return `(byte_len, max_abs_sample)`.
pub(super) fn pcm_s16le_peak(path: &Path) -> (usize, i32) {
    pcm_s16le_peak_after(path, 0)
}

/// Peak amplitude of newly appended samples in `path` after `offset` bytes.
pub(super) fn pcm_s16le_peak_after(path: &Path, offset: usize) -> (usize, i32) {
    let Ok(bytes) = std::fs::read(path) else {
        return (0, 0);
    };
    let start = offset.min(bytes.len()) & !1;
    let peak =
        bytes[start..].as_chunks::<2>().0.iter().map(|&c| i32::from(i16::from_le_bytes(c)).abs()).max().unwrap_or(0);
    (bytes.len(), peak)
}

/// Wait until `path` records audible PCM (`peak > 2000`) within `timeout`.
pub(super) async fn wait_audible(path: &Path, offset: usize, timeout: Duration) -> Result<(usize, i32)> {
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        let (len, peak) = pcm_s16le_peak_after(path, offset);
        if peak > 2000 {
            return Ok((len, peak));
        }
        if tokio::time::Instant::now() >= deadline {
            anyhow::bail!("timed out waiting for audible PCM in {} (len={len}, peak={peak})", path.display());
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
}

/// Wait until the app's global `state["mic"]["state"]` equals `expected`.
pub(super) async fn sees_mic_state(person: &Person, expected: &str) -> Result<()> {
    let want = expected.to_string();
    person.sees_that(&format!("sees global mic state {want:?}"), move |s| s["mic"]["state"] == want.as_str()).await
}

/// Wait until `state["mic"]` is paused with `reason`.
pub(super) async fn sees_mic_paused(person: &Person, reason: &str) -> Result<()> {
    let want = reason.to_string();
    person
        .sees_that(&format!("sees global mic paused ({want})"), move |s| {
            s["mic"]["state"] == "paused" && s["mic"]["pause_reason"] == want.as_str()
        })
        .await
}

/// Find the pane JSON showing `term` in `s["panes"]`.
pub(super) fn find_pane<'a>(s: &'a serde_json::Value, term: &Terminal) -> Option<&'a serde_json::Value> {
    let name = term.address().rsplit_once('/').map_or(term.address(), |(_, n)| n);
    s["panes"].as_array()?.iter().find(|p| p["session_name"] == term.session() && p["name"] == name)
}

/// Wait until `term`'s pane bar shows `bar.mic.state == expected`.
pub(super) async fn sees_pane_mic(person: &Person, term: &Terminal, expected: &str) -> Result<()> {
    let t = term.clone();
    let want = expected.to_string();
    person
        .sees_that(&format!("sees pane {} mic state {want:?}", term.address()), move |s| {
            find_pane(s, &t).is_some_and(|p| p["bar"]["mic"]["state"] == want.as_str())
        })
        .await
}

/// Platform key chord for `mic.toggle` (`⌘⇧M` on macOS, `Ctrl+Shift+M` / `cmd-m` elsewhere).
pub(super) fn mic_toggle_key() -> &'static str {
    if cfg!(target_os = "macos") { "cmd-shift-m" } else { "cmd-m" }
}
