//! Starting a program on this machine that is the person's, not the app's.

use crate::paths::LAUNCH_TOKENS;
use std::io;
use std::process::{Command, ExitStatus, Stdio};
use tokio::sync::oneshot;

/// Start `argv` on this machine apart from the app (an editor opening a
/// folder; a link's opener): no input or output, a process group of its own
/// so the app's signals never reach it, without the tokens of the app's own
/// launch, reaped by a thread of its own so it
/// never lingers as a zombie. Fails if it couldn't be started; how it ended
/// comes to what is returned, for whoever listens.
pub(crate) fn open_apart(argv: &[String]) -> io::Result<oneshot::Receiver<ExitStatus>> {
    let mut child = command(argv)?.spawn()?;
    let (ended, hears) = oneshot::channel();
    std::thread::Builder::new().name("opened".into()).spawn(move || {
        if let Ok(status) = child.wait() {
            let _ = ended.send(status);
        }
    })?;
    Ok(hears)
}

fn command(argv: &[String]) -> io::Result<Command> {
    let (program, args) = argv.split_first().ok_or_else(|| io::Error::other("nothing to run"))?;
    let mut cmd = Command::new(program);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    for token in LAUNCH_TOKENS {
        cmd.env_remove(token);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        cmd.creation_flags(CREATE_NEW_PROCESS_GROUP);
    }
    Ok(cmd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_app_opens_isnt_given_its_own_launchs_tokens() {
        let cmd = command(&["editor".to_string()]).unwrap();
        let taken_out: Vec<_> = cmd.get_envs().filter(|(_, value)| value.is_none()).map(|(name, _)| name).collect();
        for token in LAUNCH_TOKENS {
            assert!(taken_out.contains(&token.as_ref()), "{token}");
        }
    }
}
