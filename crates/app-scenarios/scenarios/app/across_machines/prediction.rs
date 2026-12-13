//! Extended S-051 prediction steps: 1-echo burst after Enter, Backspace over
//! confirmed characters, and `InputMode::NoEcho` password suppression.

use crate::prelude::*;

pub(super) async fn burst_backspace_and_no_echo(
    alice: &Person,
    t: &Terminal,
    link: &yori_scenario::Link,
    far: Duration,
    looked_for: Duration,
) -> Result<()> {
    burst_and_confirmed_backspace(alice, t, link, far, looked_for).await?;
    password_no_echo(alice, t, link, far, looked_for).await?;
    osc_133_zero_rtt_and_word_delete(alice, t, link, far, looked_for).await
}

async fn burst_and_confirmed_backspace(
    alice: &Person,
    t: &Terminal,
    link: &yori_scenario::Link,
    far: Duration,
    looked_for: Duration,
) -> Result<()> {
    // 1 echoed key unlocks prediction for the rest of the line, and Backspace
    // over already-confirmed characters keeps the burst alive.
    alice.types(t, "e").await?;
    alice.sees(t, "$ e").await?;
    link.latency(looked_for)?;
    alice.types(t, "cho hello").await?;
    alice.sees_predicted(t, "cho hello").await?;
    link.latency(far)?;
    alice.sees(t, "$ echo hello").await?;
    alice.sees_nothing_predicted(t).await?;
    link.latency(looked_for)?;
    alice.presses("Backspace").await?;
    alice.presses("Backspace").await?;
    alice.types(t, "p").await?;
    alice.sees_predicted(t, "p").await?;
    link.latency(far)?;
    alice.sees(t, "$ echo help").await?;
    alice.sees_nothing_predicted(t).await?;
    alice.types(t, "\r").await?;
    alice.sees(t, "help").await?;
    Ok(())
}

async fn password_no_echo(
    alice: &Person,
    t: &Terminal,
    link: &yori_scenario::Link,
    far: Duration,
    looked_for: Duration,
) -> Result<()> {
    // `stty -echo` -> daemon reports `InputMode::NoEcho`: nothing predicted.
    alice.types(t, "stty -echo; printf 'pw-r''eady: '; read pw; stty sane; echo pw-d''one\r").await?;
    alice.sees(t, "pw-ready:").await?;
    link.latency(looked_for)?;
    alice.types(t, "supersecret").await?;
    alice.sees_nothing_predicted(t).within(Duration::ZERO).await?;
    link.latency(far)?;
    alice.types(t, "\r").await?;
    alice.sees(t, "pw-done").await?;
    Ok(())
}

async fn osc_133_zero_rtt_and_word_delete(
    alice: &Person,
    t: &Terminal,
    link: &yori_scenario::Link,
    far: Duration,
    looked_for: Duration,
) -> Result<()> {
    osc_133_zero_rtt_first_key(alice, t, link, looked_for).await?;
    word_delete_before_echo(alice, t, link, far).await
}

async fn osc_133_zero_rtt_first_key(
    alice: &Person,
    t: &Terminal,
    link: &yori_scenario::Link,
    looked_for: Duration,
) -> Result<()> {
    // Emit OSC 133;B before reading a line: the very first character draws in
    // 0 ms without waiting 1 RTT.
    alice.types(t, "printf '\\033]133;A\\007o''sc> \\033]133;B\\007'; read line; echo \"got:$line\"\r").await?;
    alice.sees(t, "osc>").await?;
    link.latency(looked_for)?;
    alice.types(t, "hello world").await?;
    alice.sees_predicted(t, "hello world").await
}

async fn word_delete_before_echo(
    alice: &Person,
    t: &Terminal,
    link: &yori_scenario::Link,
    far: Duration,
) -> Result<()> {
    // Ctrl+W deletes the previous word before echo and settles cleanly on Enter.
    alice.presses("ctrl-w").await?;
    alice.types(t, "yori").await?;
    alice.sees_predicted(t, "hello yori").await?;
    link.latency(far)?;
    alice.sees(t, "osc> hello yori").await?;
    alice.sees_nothing_predicted(t).await?;
    alice.types(t, "\r").await?;
    alice.sees(t, "got:hello yori").await
}
