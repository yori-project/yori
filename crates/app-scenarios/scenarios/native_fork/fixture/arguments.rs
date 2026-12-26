pub const CODEX_ID: &str = "1861f22d-58c4-465e-b17d-9a721d29fb03";
pub const CLAUDE_ID: &str = "26b13d84-5ca9-44a2-a82b-d9f50f79ab61";
pub const CAPTURE: &str = "/usr/bin/env -0 >&3 && printf '\\000' >&3";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Source,
    Child,
}

pub fn agent(name: &str, arguments: &[&str]) -> Option<Role> {
    match (name, arguments) {
        ("codex", ["resume", CODEX_ID]) | ("claude", ["--resume", CLAUDE_ID]) => Some(Role::Source),
        ("codex", ["fork", CODEX_ID]) | ("claude", ["--resume", CLAUDE_ID, "--fork-session"]) => Some(Role::Child),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
    Interactive,
    Capture,
}

pub fn is_shell(name: &str) -> bool {
    matches!(name, "bash" | "-bash")
}

pub fn shell(arguments: &[&str], home: &std::path::Path) -> Option<Shell> {
    match arguments {
        [] | ["-l"] => Some(Shell::Interactive),
        ["--rcfile", path, "-i"] if std::path::Path::new(path) == home.join("shell/bash/init.bash") => {
            Some(Shell::Interactive)
        }
        ["-l", "-c", "exec \"$@\"", "bash", "/bin/sh", "-c", CAPTURE] => Some(Shell::Capture),
        _ => None,
    }
}

pub fn source(line: &str) -> Option<(&'static str, [&'static str; 2])> {
    match line {
        "source codex" => Some(("codex", ["resume", CODEX_ID])),
        "source claude" => Some(("claude", ["--resume", CLAUDE_ID])),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_native_forms_are_distinct_from_resumes() {
        for (name, form) in [("codex", "resume"), ("claude", "--resume")] {
            let (_, arguments) = source(&format!("source {name}")).unwrap();
            assert_eq!(arguments[0], form);
            assert_eq!(agent(name, &arguments), Some(Role::Source));
        }
        assert_eq!(agent("codex", &["fork", CODEX_ID]), Some(Role::Child));
        assert_eq!(agent("claude", &["--resume", CLAUDE_ID, "--fork-session"]), Some(Role::Child));
    }

    #[test]
    fn missing_wrong_and_picker_ids_never_pass() {
        for arguments in
            [vec!["fork"], vec!["fork", "latest"], vec!["fork", CLAUDE_ID], vec!["fork", CODEX_ID, "--last"]]
        {
            assert_eq!(agent("codex", &arguments), None);
        }
        assert_eq!(agent("claude", &["--resume", CODEX_ID, "--fork-session"]), None);
        assert_eq!(agent("claude", &["--resume", CLAUDE_ID, "--fork-session", "extra"]), None);
        assert_eq!(agent("other", &["resume", CODEX_ID]), None);
        assert_eq!(source("source codex; other"), None);
    }

    #[test]
    fn only_the_exact_login_payload_is_capture() {
        assert!(is_shell("bash"));
        assert!(is_shell("-bash"));
        assert!(!is_shell("--bash"));
        assert!(!is_shell("sh"));
        let home = std::path::Path::new("/scratch/yori");
        assert_eq!(shell(&[], home), Some(Shell::Interactive));
        assert_eq!(shell(&["-l"], home), Some(Shell::Interactive));
        assert_eq!(shell(&["--rcfile", "/scratch/yori/shell/bash/init.bash", "-i"], home), Some(Shell::Interactive));
        assert_eq!(shell(&["--rcfile", "/unrelated/init.bash", "-i"], home), None);
        let capture = ["-l", "-c", "exec \"$@\"", "bash", "/bin/sh", "-c", CAPTURE];
        assert_eq!(shell(&capture, home), Some(Shell::Capture));
        for index in 0..capture.len() {
            let mut changed = capture;
            changed[index] = "unknown";
            assert_eq!(shell(&changed, home), None);
        }
        assert_eq!(shell(&["-c", CAPTURE], home), None);
        assert_eq!(shell(&["-l", "-c", "exec provider"], home), None);
    }
}
