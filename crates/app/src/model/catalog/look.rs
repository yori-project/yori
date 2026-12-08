//! A look at what's installed on a machine: the exec that looks, and what it found.

use super::parse::is_name;
use super::start::POSIX_SHELLS;
use super::{Catalog, Entry, LOOK_TIMEOUT};
use std::collections::BTreeMap;
use yori_client::{Exec, ExecOutput};

/// How long a look gives the interactive shell before
/// stopping it: within [`LOOK_TIMEOUT`], with room for the first pass.
const INTERACTIVE_SECS: u64 = 5;

/// The shell script of a look, run by `/bin/sh` inside the login shell
/// (the daemon's exec): the login shell's `$SHELL`, then, for each name
/// given, its path where `command -v` finds one.
///
/// A name not found as a path is looked for again along
/// the `PATH` of an interactive `$SHELL`, which a login shell run with
/// `-c` may not have: zsh reads `~/.zshrc` and bash `~/.bashrc` only
/// when interactive, and many put `~/.local/bin` on `PATH` there. Only
/// a POSIX shell is asked (fish reads its config either way); with
/// nothing on its input and its errors dropped; stopped after
/// [`INTERACTIVE_SECS`]; and of what it prints (rc files print things)
/// only the marked line is read, from a file, so that nothing its rc
/// files leave running holds the look open. That `PATH` is searched
/// here, by `/bin/sh`, so an rc file's alias or function never stands
/// in for the program.
fn look_script() -> String {
    format!(
        r#"printf 'shell\t%s\n' "$SHELL"
miss=
for c do
  p=$(command -v "$c" 2>/dev/null)
  case $p in
    /*) printf 'found\t%s\t%s\n' "$c" "$p" ;;
    *) miss="$miss $c" ;;
  esac
done
[ -n "$miss" ] && [ -x "$SHELL" ] || exit 0
case ${{SHELL##*/}} in
  {shells}) ;;
  *) exit 0 ;;
esac
t=$(mktemp 2>/dev/null) || exit 0
"$SHELL" -i -c 'printf "\nyori-look-path=%s\n" "$PATH"' </dev/null >"$t" 2>/dev/null &
i=$!
(sleep {secs} & s=$!; trap 'kill $s 2>/dev/null; exit 0' TERM; wait $s; kill -9 $i) </dev/null >/dev/null 2>&1 &
w=$!
wait $i 2>/dev/null
kill $w 2>/dev/null
ip=
while IFS= read -r l; do
  case $l in yori-look-path=*) ip=${{l#yori-look-path=}} ;; esac
done <"$t"
rm -f "$t"
[ -n "$ip" ] || exit 0
for c in $miss; do
  p=$(PATH=$ip; command -v "$c" 2>/dev/null)
  case $p in /*) printf 'found\t%s\t%s\n' "$c" "$p" ;; esac
done
exit 0"#,
        shells = POSIX_SHELLS.join("|"),
        secs = INTERACTIVE_SECS,
    )
}

/// The exec that looks for every entry's `detect` name on a machine, run
/// there through the user's login shell, and for what that doesn't
/// find, through an interactive one ([`look_script`]).
pub fn look_exec(catalog: &Catalog) -> Exec {
    let mut argv: Vec<String> = vec!["/bin/sh".into(), "-c".into(), look_script(), "sh".into()];
    for detect in catalog.entries().iter().filter_map(|e| e.detect.as_deref()) {
        if !argv[4..].iter().any(|a| a == detect) {
            argv.push(detect.to_string());
        }
    }
    Exec { argv, cwd: None, env: Vec::new(), stdin: None, timeout: Some(LOOK_TIMEOUT) }
}

/// What a look on one machine found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Installed {
    /// The user's login shell there (`$SHELL`), if it said.
    pub shell: Option<String>,
    /// Each `detect` name found, and its path (absolute).
    pub paths: BTreeMap<String, String>,
}

impl Installed {
    /// Whether `entry` is installed.
    pub fn has(&self, entry: &Entry) -> bool {
        entry.detect.as_deref().is_some_and(|d| self.paths.contains_key(d))
    }
}

/// What a look's exec found. A name `command -v` answered with something
/// other than an absolute path (an alias, a function, a builtin) isn't
/// counted as installed.
pub fn parse_look(out: &ExecOutput) -> Result<Installed, String> {
    if out.timed_out {
        return Err(format!("looking took longer than {} s", LOOK_TIMEOUT.as_secs()));
    }
    if out.code != Some(0) {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(why.lines().find(|l| !l.trim().is_empty()).unwrap_or("the look failed").trim().to_string());
    }
    let mut found = Installed::default();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let mut parts = line.splitn(3, '\t');
        match (parts.next(), parts.next(), parts.next()) {
            (Some("shell"), Some(shell), None) if shell.starts_with('/') => found.shell = Some(shell.to_string()),
            (Some("found"), Some(name), Some(path)) if is_name(name) && path.starts_with('/') => {
                found.paths.insert(name.to_string(), path.to_string());
            }
            _ => {}
        }
    }
    Ok(found)
}
