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
    password_no_echo(alice, t, link, far, looked_for).await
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
    alice.types(t, "stty -echo; printf 'pw-ready: '; read pw; stty sane; echo pw-done\r").await?;
    alice.sees(t, "pw-ready:").await?;
    link.latency(looked_for)?;
    alice.types(t, "supersecret").await?;
    alice.sees_nothing_predicted(t).within(Duration::ZERO).await?;
    link.latency(far)?;
    alice.types(t, "\r").await?;
    alice.sees(t, "pw-done").await?;
    Ok(())
}
