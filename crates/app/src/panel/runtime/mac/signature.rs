//! Only Yori's pinned portable helpers may request a missing Apple ticket.
use super::{Requests, Result, trust};
use crate::language::messages::extensions as says;
use std::{
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[cfg(test)]
mod tests;

const REQUIREMENT_MISMATCH: i32 = 3;

pub(super) enum TicketPolicy {
    CachedOnly,
    PortableHelper,
}

pub(super) fn check(path: &Path, team: &str, policy: TicketPolicy, requests: &Requests) -> Result<()> {
    let path = path.canonicalize().map_err(|_| says::not_notarised())?;
    let deadline = Instant::now() + Duration::from_secs(15);
    verify_ticket(&path, team, policy, |command| run_check(command, requests, deadline))
}

fn verify_ticket(
    path: &Path,
    team: &str,
    policy: TicketPolicy,
    mut run: impl FnMut(&mut Command) -> Result<i32>,
) -> Result<()> {
    let full = trust::requirement(team);
    match run(codesign().arg(&full).arg(path))? {
        0 => return Ok(()),
        REQUIREMENT_MISMATCH if matches!(policy, TicketPolicy::PortableHelper) => {}
        _ => return Err(says::not_notarised()),
    }
    // A missing ticket and the wrong signer both fail the full requirement.
    if run(codesign().arg(trust::developer_id(team)).arg(path))? != 0 {
        return Err(says::not_notarised());
    }
    let status = run(codesign().arg("--check-notarization").arg(full).arg(path))?;
    (status == 0).then_some(()).ok_or_else(says::not_notarised)
}

fn codesign() -> Command {
    let mut command = Command::new("/usr/bin/codesign");
    command
        .args(["--verify", "--strict", "--all-architectures"])
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

fn run_check(command: &mut Command, requests: &Requests, deadline: Instant) -> Result<i32> {
    super::super::opening(requests)?;
    if Instant::now() >= deadline {
        return Err(says::not_notarised());
    }
    let mut child = command.spawn().map_err(|_| says::not_notarised())?;
    while Instant::now() < deadline && super::super::opening(requests).is_ok() {
        match child.try_wait() {
            Ok(Some(status)) => return status.code().ok_or_else(says::not_notarised),
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => break,
        }
    }
    super::super::terminate(&mut child);
    Err(says::not_notarised())
}
