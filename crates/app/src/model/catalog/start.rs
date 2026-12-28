//! Starting an entry: its argv on a machine, or an editor's for a folder on another machine, through the login shell.

use super::{Entry, Installed};
use std::path::Path;

#[cfg(test)]
mod tests;

/// A script that first puts the folder with Yori's own `yori`, which its
/// daemon names in `YORI_PROGRAMS`, back at the front of `PATH`: a login
/// shell's startup files have run by then, and may have moved it or dropped it.
macro_rules! posix_with_yori {
    ($script:literal) => {
        concat!(r#"export PATH="${YORI_PROGRAMS:+$YORI_PROGRAMS:}$PATH"; "#, $script)
    };
}

/// [`posix_with_yori`], for fish.
macro_rules! fish_with_yori {
    ($script:literal) => {
        concat!("set -q YORI_PROGRAMS; and set -gx PATH $YORI_PROGRAMS $PATH; ", $script)
    };
}

/// Become the program the arguments are.
pub(crate) const POSIX_RUN: &str = posix_with_yori!(r#"exec "$@""#);
pub(crate) const FISH_RUN: &str = fish_with_yori!("exec $argv");

/// Run the first argument as if typed. The space keeps one that starts with
/// `-` from being an option of `eval`: not every `sh` takes `eval --`.
const POSIX_EVAL: &str = posix_with_yori!(r#"eval " $1""#);
const FISH_EVAL: &str = fish_with_yori!("eval $argv[1]");

/// Shells whose `-l -c` takes POSIX `"$@"` (as the daemon's execs).
pub(super) const POSIX_SHELLS: &[&str] =
    &["sh", "bash", "dash", "zsh", "ksh", "ksh93", "mksh", "oksh", "loksh", "ash", "yash", "posh"];

/// Whether the program called `name` is a shell.
pub fn is_shell(name: &str) -> bool {
    let name = name.trim_start_matches('-');
    POSIX_SHELLS.contains(&name) || matches!(name, "fish" | "nu" | "pwsh" | "csh" | "tcsh" | "elvish" | "xonsh")
}

/// `entry`'s argv on a machine where `installed` was found, `{folder}`
/// replaced by `folder`, run through that machine's login shell so its
/// `PATH` applies (as detection's look did): `$SHELL -l -c 'exec "$@"'
/// <name> <path> args…` for a POSIX shell, fish's own form, else
/// `/bin/sh -l -c …`. The program then replaces the shell, so it is the
/// terminal's foreground program. `None` while it isn't installed there.
pub fn start_argv(entry: &Entry, installed: &Installed, folder: Option<&str>) -> Option<Vec<String>> {
    Some(through_login_shell(installed, command_argv(entry, installed, folder)?))
}

/// The detected absolute executable and catalog arguments, without a shell wrapper.
pub fn command_argv(entry: &Entry, installed: &Installed, folder: Option<&str>) -> Option<Vec<String>> {
    if entry.start.is_empty() {
        return None;
    }
    let path = installed.paths.get(entry.detect.as_deref()?)?;
    if !path.starts_with('/') {
        return None;
    }
    let mut argv = vec![path.clone()];
    for a in &entry.start[1..] {
        if a == "{folder}" {
            argv.push(folder?.to_string());
        } else {
            argv.push(a.clone());
        }
    }
    Some(argv)
}

/// `command` run in the login shell `installed` found, as if typed at its
/// prompt: interactive, so the person's rc files and aliases apply, and
/// followed by a login shell to go on in, after Ctrl+C too. The command is an
/// argument of its own, so one that starts with `-` is no option of the
/// shell's. A shell of neither kind below: `/bin/sh`.
pub fn shell_command_argv(installed: &Installed, command: &str) -> Vec<String> {
    let shell = installed.shell.clone().unwrap_or_else(|| "/bin/sh".into());
    let kind = shell_kind(&shell);
    let words = |words: [&str; 7]| words.map(String::from).to_vec();
    if kind == "fish" {
        return words([&shell, "-l", "-i", "-c", FISH_THEN_SHELL, command, &shell]);
    }
    let shell = if POSIX_SHELLS.contains(&kind.as_str()) { shell.as_str() } else { "/bin/sh" };
    words([shell, "-l", "-i", "-c", POSIX_THEN_SHELL, shell, command])
}

/// Run `$1`, then the shell `$0`. Turning off job control during `eval` keeps
/// foreground commands in this shell's process group so Ctrl+C reaches both,
/// aborts the rest of `$1`, resets `INT`, and replaces it with a fresh
/// interactive login shell.
const POSIX_THEN_SHELL: &str = posix_with_yori!(
    r#"set +m 2>/dev/null; trap 'trap - INT; exec "$0" -l -i' INT; eval -- "$1"; trap - INT; exec "$0" -l -i"#
);

/// Run the first argument, then the shell the second names.
const FISH_THEN_SHELL: &str = fish_with_yori!("eval $argv[1]; exec $argv[2] -l -i");

/// Which shell the program at `path` is, by its name.
fn shell_kind(path: &str) -> String {
    let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    name.trim_start_matches('-').to_string()
}

/// `command` run through `shell` in a new terminal of its own (M5v Q9 and
/// open questions 1 and 2): `<shell> -l -i -c <command>` for a POSIX shell,
/// `fish -l -c <command>`, and `/bin/sh -l -c <command>` for `/bin/sh` (a
/// shared machine, or an unknown shell) and any other shell, each with
/// Yori's programs put first. The command is an argument of its own, never
/// quoted or interpolated by the app.
pub fn quick_command_argv(shell: &str, command: &str) -> Vec<String> {
    let name = Path::new(shell).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let kind = name.trim_start_matches('-');
    if kind == "fish" {
        return vec![shell.into(), "-l".into(), "-c".into(), FISH_EVAL.into(), command.into()];
    }
    if shell != "/bin/sh" && POSIX_SHELLS.contains(&kind) {
        vec![shell.into(), "-l".into(), "-i".into(), "-c".into(), POSIX_EVAL.into(), kind.into(), command.into()]
    } else {
        vec!["/bin/sh".into(), "-l".into(), "-c".into(), POSIX_EVAL.into(), "sh".into(), command.into()]
    }
}

/// `argv` run through the login shell `installed` found: `$SHELL -l -c
/// '… exec "$@"' <name> argv…` for a POSIX shell, fish's own form, else
/// `/bin/sh -l -c …`, so its `PATH` applies, after Yori's programs, and the
/// program replaces it.
fn through_login_shell(installed: &Installed, argv: Vec<String>) -> Vec<String> {
    let shell = installed.shell.clone().unwrap_or_else(|| "/bin/sh".into());
    let kind = shell_kind(&shell);
    let mut out = if kind == "fish" {
        vec![shell, "-l".into(), "-c".into(), FISH_RUN.into()]
    } else if POSIX_SHELLS.contains(&kind.as_str()) {
        vec![shell, "-l".into(), "-c".into(), POSIX_RUN.into(), kind]
    } else {
        vec!["/bin/sh".into(), "-l".into(), "-c".into(), POSIX_RUN.into(), "sh".into()]
    };
    out.extend(argv);
    out
}

/// Why an editor can't open a folder on another machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoRemote {
    /// It isn't installed here (where it runs).
    NotInstalled,
    /// It has no `remote` form: it opens this machine's folders only.
    NoForm,
    /// The machine's SSH address has a port, which its form can't take.
    NoPort,
    /// The folder isn't an absolute path there, or the form (one the
    /// catalog check would refuse) can't be built without losing a part.
    Bad(String),
}

/// `entry`'s `remote` form on this machine, where `installed` was found,
/// for `folder` on the machine reached over SSH at `ssh`, through this
/// machine's login shell as [`start_argv`]: each placeholder replaced
/// within its own argument, an argument with `{port}` left out when `ssh`
/// has no port.
pub fn remote_argv(
    entry: &Entry,
    installed: &Installed,
    ssh: &yori_client::SshAddress,
    folder: &str,
) -> Result<Vec<String>, NoRemote> {
    let form = entry.remote.as_ref().ok_or(NoRemote::NoForm)?;
    let takes_port = form.iter().any(|a| a.contains("{port}"));
    if ssh.port.is_some() && !takes_port {
        return Err(NoRemote::NoPort);
    }
    if !folder.starts_with('/') {
        return Err(NoRemote::Bad(format!("{folder:?} isn't an absolute folder there")));
    }
    let path = entry.detect.as_deref().and_then(|d| installed.paths.get(d)).ok_or(NoRemote::NotInstalled)?;
    let port = ssh.port.map(|p| p.to_string());
    let places = [("{ssh}", Some(ssh.address.as_str())), ("{folder}", Some(folder)), ("{port}", port.as_deref())];
    let mut argv = vec![path.clone()];
    for a in &form[1..] {
        argv.extend(remote_arg(a, port.as_deref(), &places)?);
    }
    Ok(through_login_shell(installed, argv))
}

/// Argument `arg` of a `remote` form, `places` put in; none when it takes
/// a port and there is none.
fn remote_arg(arg: &str, port: Option<&str>, places: &[(&str, Option<&str>)]) -> Result<Option<String>, NoRemote> {
    if arg.contains("{port}") && port.is_none() {
        // Left out with no port; never with the address or the folder in it.
        if arg.contains("{ssh}") || arg.contains("{folder}") {
            return Err(NoRemote::Bad("its remote form needs a port where its address is".into()));
        }
        return Ok(None);
    }
    Ok(Some(filled(arg, places)))
}

/// `arg` with each placeholder of `places` put in (one with no value: left
/// out), every one in one pass, so nothing put in is read as one again.
fn filled(arg: &str, places: &[(&str, Option<&str>)]) -> String {
    let mut out = String::new();
    let mut rest = arg;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let after = &rest[at..];
        let put = places.iter().find_map(|(p, with)| after.strip_prefix(p).map(|r| (r, with.unwrap_or_default())));
        match put {
            Some((r, with)) => {
                out.push_str(with);
                rest = r;
            }
            None => {
                out.push('{');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    out
}
