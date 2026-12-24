//! SSH bootstrap command for remote-only mode (Gate M9e): when this device
//! runs without a local PTY daemon (such as Windows v1), adding a Linux server
//! by SSH target shows a copyable and externally-launchable OpenSSH command
//! that trusts this device's key on the server and prints the server's key.

use super::address::{refuse_address, refuse_name};
use super::{Connect, Page};
use crate::language::messages::connect;
use crate::language::{Said, Theirs};

/// An SSH bootstrap step shown in remote-only mode in place of a local
/// `yori connect` terminal run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshBootstrap {
    /// The validated SSH destination (`user@host` or `~/.ssh/config` alias).
    pub dest: String,
    /// Optional friendly name the user provided.
    pub name: Option<String>,
    /// The one-line OpenSSH command safe to paste into PowerShell, cmd, or sh.
    pub command: String,
    /// Remote shell command passed as the single remote argument to `ssh -t`.
    pub remote_script: String,
}

impl SshBootstrap {
    /// Build the argv to launch `ssh` in an external terminal window without
    /// invoking a shell string parser on the destination.
    pub fn launch_argv(&self) -> Vec<String> {
        #[cfg(windows)]
        {
            vec![
                "powershell.exe".into(),
                "-NoExit".into(),
                "-Command".into(),
                format!("& ssh -t -- {} {}", ps_single(&self.dest), ps_single(&self.remote_script)),
            ]
        }
        #[cfg(not(windows))]
        {
            vec!["ssh".into(), "-t".into(), "--".into(), self.dest.clone(), self.remote_script.clone()]
        }
    }
}

/// PowerShell single-quoted string literal (`'` doubled to `''`).
#[cfg(any(windows, test))]
fn ps_single(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// Validate `dest` and `device_key`, then construct a cross-shell safe one-line
/// SSH command (no `$` expansion, no shell metacharacters in interpolated
/// values) that trusts this device on the Linux server and prints its key.
pub fn build_bootstrap(
    dest: &str,
    name: Option<&str>,
    device_key: &str,
    device_name: &str,
) -> Result<SshBootstrap, Said> {
    let dest = dest.trim();
    let name = name.map(str::trim).filter(|n| !n.is_empty());
    if let Some(why) = refuse_address(dest).or_else(|| name.and_then(refuse_name)) {
        return Err(why);
    }
    if !is_safe_ssh_dest(dest) {
        return Err(connect::address_characters(Theirs::typed(dest)).into());
    }
    let key = device_key.trim();
    if !is_safe_device_key(key) {
        return Err(connect::key_not_ready().into());
    }
    let trust_name = sanitize_device_name(device_name);
    // Uses `sh -lc '...'` with no `$` characters so PowerShell, cmd.exe, and
    // POSIX shells all pass the double-quoted remote script verbatim to ssh.
    let remote_script = format!("sh -lc 'yori trust add --device {key} --name {trust_name} && yori key'");
    let command = format!("ssh -t -- {dest} \"{remote_script}\"");
    Ok(SshBootstrap { dest: dest.to_string(), name: name.map(str::to_string), command, remote_script })
}

/// Allow only hostname/user/IPv6/port characters that cannot be interpreted as
/// shell syntax by PowerShell, cmd.exe, or POSIX `sh`.
fn is_safe_ssh_dest(dest: &str) -> bool {
    !dest.is_empty()
        && !dest.starts_with('-')
        && dest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'@' | b':' | b'[' | b']'))
}

/// Base32 device public key (`yori key`): 52 ASCII alphanumerics.
fn is_safe_device_key(key: &str) -> bool {
    key.len() == 52 && key.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Keep only shell-safe ASCII characters for `--name` on the remote server.
fn sanitize_device_name(raw: &str) -> String {
    let cleaned: String =
        raw.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')).take(48).collect();
    if cleaned.is_empty() || cleaned.starts_with('-') { "windows-device".into() } else { cleaned }
}

impl Connect {
    /// Prepare the remote-only SSH bootstrap card for `dest`.
    pub fn start_bootstrap(&mut self, dest: &str, name: Option<&str>, device_name: &str) -> Result<(), Said> {
        let key = self.device_key.as_deref().unwrap_or_default();
        let boot = match build_bootstrap(dest, name, key, device_name) {
            Ok(boot) => boot,
            Err(why) => {
                self.refused = Some(why.clone());
                return Err(why);
            }
        };
        self.refused = None;
        self.bootstrap = Some(boot);
        self.editing = None;
        self.page = Page::List;
        Ok(())
    }

    /// Close the SSH bootstrap step and return to the Add a machine list.
    pub fn dismiss_bootstrap(&mut self) {
        self.bootstrap = None;
        self.refused = None;
        self.page = Page::List;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_KEY: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    #[test]
    fn builds_safe_cross_shell_bootstrap_command() {
        let boot = build_bootstrap("deploy@build.example.com", None, SAMPLE_KEY, "my-laptop").unwrap();
        assert_eq!(boot.dest, "deploy@build.example.com");
        assert!(boot.command.starts_with("ssh -t -- deploy@build.example.com \"sh -lc 'yori trust add --device "));
        assert!(boot.command.contains(&format!("--device {SAMPLE_KEY} --name my-laptop")));
        assert!(!boot.command.contains('$'), "must contain no $ so PowerShell never interpolates");
        assert_eq!(ps_single("a'b"), "'a''b'");
    }

    #[test]
    fn rejects_shell_metacharacters_and_options_in_ssh_dest() {
        for bad in [
            "-oProxyCommand=evil",
            "host;rm -rf /",
            "host|cat /etc/passwd",
            "host$(whoami)",
            "host`id`",
            "host&calc",
            "host\"quote",
            "host'quote",
            "host with spaces",
            "",
        ] {
            assert!(build_bootstrap(bad, None, SAMPLE_KEY, "pc").is_err(), "expected rejection for {bad:?}");
        }
    }

    #[test]
    fn sanitizes_device_name_and_validates_device_key() {
        assert!(build_bootstrap("user@host", None, "too-short", "pc").is_err());
        assert!(build_bootstrap("user@host", None, &format!("{};id", "a".repeat(49)), "pc").is_err());
        let boot = build_bootstrap("user@host", None, SAMPLE_KEY, "Alice's PC; rm -rf /").unwrap();
        assert!(boot.command.contains("--name AlicesPCrm-rf"));
        let fallback = build_bootstrap("user@host", None, SAMPLE_KEY, "---").unwrap();
        assert!(fallback.command.contains("--name windows-device"));
    }
}
