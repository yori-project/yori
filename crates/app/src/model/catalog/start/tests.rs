use super::*;
use crate::model::catalog::Catalog;
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::process::{Command, Stdio};

#[test]
fn handover_uses_the_detected_absolute_command_without_a_login_shell() {
    let catalog = Catalog::shipped();
    let entry = catalog.agents().next().unwrap();
    let detect = entry.detect.clone().unwrap();
    let mut installed = Installed {
        shell: Some("/bin/zsh".into()),
        paths: [(detect.clone(), "/opt/tools/fixture-agent".into())].into(),
    };
    let command = command_argv(entry, &installed, None).unwrap();
    assert_eq!(command[0], "/opt/tools/fixture-agent");
    assert_eq!(command[1..], entry.start[1..]);
    assert_eq!(start_argv(entry, &installed, None).unwrap()[5..], command);
    installed.paths.insert(detect, "fixture-agent".into());
    assert!(command_argv(entry, &installed, None).is_none());
}

fn with_shell(shell: &str) -> Installed {
    Installed { shell: Some(shell.into()), ..Default::default() }
}

#[test]
fn a_command_and_the_shell_after_it_are_arguments_of_their_own() {
    let argv = shell_command_argv(&with_shell("/usr/bin/zsh"), "-x 'y'");
    assert_eq!(argv[..4], ["/usr/bin/zsh", "-l", "-i", "-c"]);
    assert_eq!(argv[4], POSIX_THEN_SHELL);
    assert_eq!(argv[5..], ["/usr/bin/zsh", "-x 'y'"]);
    let argv = shell_command_argv(&with_shell("/opt/bin/fish"), "ls");
    assert_eq!(argv, ["/opt/bin/fish", "-l", "-i", "-c", FISH_THEN_SHELL, "ls", "/opt/bin/fish"]);
    for unknown in [with_shell("/usr/bin/nu"), Installed::default()] {
        let argv = shell_command_argv(&unknown, "ls");
        assert_eq!((argv[0].as_str(), argv[5].as_str(), argv[6].as_str()), ("/bin/sh", "/bin/sh", "ls"));
    }
}

/// Every way of starting something through a login shell, with a profile that
/// rebuilds `PATH` as a person's may.
#[cfg(unix)]
#[test]
fn each_start_finds_yoris_programs_after_a_profile_that_rebuilds_the_path() {
    let home = std::env::temp_dir().join(format!("yori-start-path-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    for profile in [".profile", ".bash_profile", ".zprofile"] {
        std::fs::write(home.join(profile), "PATH=/usr/bin:/bin\n").unwrap();
    }
    let say = r#"echo "P=[$PATH]""#;
    for shell in ["/bin/sh", "/bin/bash", "/bin/zsh", "/bin/dash"].into_iter().filter(|s| PathBuf::from(s).exists()) {
        let run = through_login_shell(&with_shell(shell), ["/bin/sh", "-c", say].map(String::from).to_vec());
        for argv in [run, quick_command_argv(shell, say)] {
            let printed = |programs: Option<&str>| {
                let mut cmd = Command::new(&argv[0]);
                cmd.args(&argv[1..]).env_clear().env("HOME", &home).env("TERM", "dumb").stdin(Stdio::null());
                cmd.envs(programs.map(|folder| ("YORI_PROGRAMS", folder)));
                String::from_utf8_lossy(&cmd.output().unwrap().stdout).into_owned()
            };
            assert!(printed(Some("/h/bin")).contains("P=[/h/bin:"), "{argv:?}: {}", printed(Some("/h/bin")));
            assert!(printed(None).contains("P=[/"), "{argv:?}: unchanged with none named: {}", printed(None));
        }
    }
    std::fs::remove_dir_all(&home).unwrap();
}

#[cfg(unix)]
#[test]
fn a_quick_command_runs_as_typed_even_when_it_starts_with_a_dash() {
    for shell in ["/bin/sh", "/bin/bash", "/bin/zsh", "/bin/dash"].into_iter().filter(|s| PathBuf::from(s).exists()) {
        let argv = quick_command_argv(shell, "-no-such-command || echo \"it's $((1 + 1))\"");
        let out = Command::new(&argv[0]).args(&argv[1..]).stdin(Stdio::null()).output().unwrap();
        assert!(String::from_utf8_lossy(&out.stdout).contains("it's 2"), "{shell}: {out:?}");
    }
}

/// What `command` prints in a tab of its own of `shell`, whose home is `home`,
/// the shell after it given `then` to read. Runs in a new session so an
/// interactive shell never opens the test runner's controlling terminal.
#[cfg(unix)]
fn printed(shell: &str, home: &std::path::Path, command: &str, then: &str) -> String {
    use std::io::Write as _;
    use std::os::unix::process::CommandExt as _;
    let argv = shell_command_argv(&with_shell(shell), command);
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..])
        .env_clear()
        .envs([("PATH", "/usr/bin:/bin"), ("TERM", "dumb")])
        .env("HOME", home)
        .current_dir(home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // SAFETY: setsid is async-signal-safe with no allocation or locks.
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = cmd.spawn().unwrap();
    child.stdin.take().unwrap().write_all(then.as_bytes()).unwrap();
    String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).into_owned()
}

#[cfg(unix)]
#[test]
fn a_command_runs_as_typed_with_the_persons_aliases_and_a_shell_goes_on_after_it() {
    let home = std::env::temp_dir().join(format!("yori-shell-tab-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    for rc in [".bashrc", ".zshrc"] {
        std::fs::write(home.join(rc), "alias greet='echo hello'\n").unwrap();
    }
    std::fs::write(home.join(".bash_profile"), ". ~/.bashrc\n").unwrap();
    let shells = ["/bin/bash", "/bin/zsh"].into_iter().filter(|shell| PathBuf::from(shell).exists());
    for shell in shells {
        let out = printed(shell, &home, "greet \"it's  $((1 + 1))\"\nx=kept\nfalse", "echo \"then:$-\"\ngreet again\n");
        assert!(out.contains("hello it's  2"), "{shell}: {out}");
        let then = out.lines().find(|line| line.contains("then:")).unwrap_or_else(|| panic!("{shell}: {out}"));
        assert!(then.contains('i'), "{shell}: interactive: {out}");
        assert!(out.contains("hello again"), "{shell}: its aliases too: {out}");
    }
    for shell in
        ["/bin/sh", "/bin/bash", "/bin/zsh", "/usr/bin/zsh"].into_iter().filter(|shell| PathBuf::from(shell).exists())
    {
        let out = printed(shell, &home, "-not-a-command || echo ran", "echo after\n");
        assert!(out.contains("ran") && out.contains("after"), "{shell}: {out}");
    }
    std::fs::remove_dir_all(&home).unwrap();
}
