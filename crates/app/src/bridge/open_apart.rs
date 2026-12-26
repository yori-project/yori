//! Starting a program on this machine that is the person's, not the app's.

use std::io;
use std::process::{Child, Command, ExitStatus, Stdio};
use tokio::sync::oneshot;

/// Start `argv` on this machine apart from the app (an editor opening a
/// folder; a link's opener): no input or output, a process group of its own
/// so the app's signals never reach it, reaped by a thread of its own so it
/// never lingers as a zombie. Fails if it couldn't be started; how it ended
/// comes to what is returned, for whoever listens.
pub(crate) fn open_apart(argv: &[String]) -> io::Result<oneshot::Receiver<ExitStatus>> {
    let mut child = start(argv)?;
    let (ended, hears) = oneshot::channel();
    std::thread::Builder::new().name("opened".into()).spawn(move || {
        if let Ok(status) = child.wait() {
            let _ = ended.send(status);
        }
    })?;
    Ok(hears)
}

fn start(argv: &[String]) -> io::Result<Child> {
    let (program, args) = argv.split_first().ok_or_else(|| io::Error::other("nothing to run"))?;
    let mut cmd = Command::new(program);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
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
    cmd.spawn()
}
