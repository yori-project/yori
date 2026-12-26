//! Tests of the agent catalog: the shipped file, matching programs, marks, looks and starting entries.

use super::*;
use crate::model::machines::MachineId;
use crate::model::theme::Rgba;
use bytes::Bytes;
use std::collections::BTreeMap;
use std::time::Instant;
use yori_client::{Exec, ExecOutput};

fn out(code: u32, stdout: &str) -> ExecOutput {
    ExecOutput {
        code: Some(code),
        signal: None,
        timed_out: false,
        stdout: Bytes::from(stdout.to_string()),
        stderr: Bytes::new(),
        stdout_cut: false,
        stderr_cut: false,
    }
}

fn program(name: &str, script: Option<&str>) -> Program {
    Program { name: name.into(), script: script.map(String::from) }
}

const STAND_IN: &str = r##"
[[program]]
id = "yori-fake-agent"
name = "yori-fake-agent"
kind = "agent"
match = ["yori-fake-agent", "fake.py"]
detect = "yori-fake-agent"
start = ["yori-fake-agent", "--quiet"]
mark = { letters = "Y", background = "#4CC38A", foreground = "#072116" }
"##;

#[test]
fn the_shipped_catalog_is_well_formed_with_a_dozen_agents_and_an_editor() {
    let entries = parse(SHIPPED).expect("the shipped catalog parses");
    let (catalog, problems) = Catalog::of(entries.clone());
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(catalog.entries().len(), entries.len());
    assert!(catalog.agents().count() >= 12, "a broad first set (requirement 18)");
    assert!(catalog.editors().count() >= 1, "the editor requirement 7 names");
    assert!(catalog.tools().count() >= 18, "the starter set of running tools");
    for e in catalog.entries() {
        // Every official mark shipped is drawn (D24 as changed
        // 2026-11-10): one refused would be a problem above.
        assert_eq!(e.mark.icon.is_some(), e.icon.is_some(), "{}: its icon is drawn", e.id);
        if e.kind == Kind::Tool {
            assert!(e.mark.icon.is_some(), "{}: every shipped tool has an official mark", e.id);
        }
        if e.kind == Kind::Editor {
            assert!(e.start.iter().any(|a| a == "{folder}"), "{}: an editor opens a folder", e.id);
            // Every editor's remote form well formed:
            // checked as parsed, and the first editor has one.
            if let Some(remote) = &e.remote {
                assert_eq!(check_remote(&e.id, e.kind, remote), Ok(()), "{}", e.id);
                assert_eq!(remote[0], e.start[0], "{}: the same command as its local form", e.id);
            }
        }
    }
}

#[test]
fn every_entry_has_its_sources_row_and_every_icon_is_there() {
    let sources = include_str!("../../../assets/icons/SOURCES.md");
    let icons = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icons");
    for e in Catalog::shipped().entries() {
        let row = sources.lines().find(|l| l.starts_with(&format!("| `{}` |", e.id)));
        let Some(row) = row else { panic!("{} has no row in assets/icons/SOURCES.md", e.id) };
        assert!(row.contains(&format!("| {} |", e.name)), "{}: its row names it: {row}", e.id);
        // Every entry's terms are checked: allowed,
        // not allowed or unclear, never "not checked".
        assert!(!row.contains("not checked"), "{}: its brand terms aren't checked: {row}", e.id);
        // An official mark's row says so and names its file and its
        // hash as downloaded (D24 as changed 2026-11-10).
        match &e.icon {
            Some(file) => {
                assert!(icons.join(file).is_file(), "{}: {file} isn't in assets/icons", e.id);
                assert!(row.contains("| official mark |"), "{}: its icon ships, so its official mark: {row}", e.id);
                assert!(row.contains(&format!("`{file}`")), "{}: its row names {file}: {row}", e.id);
                assert!(row.contains("SHA-256 `"), "{}: its row gives the file's hash: {row}", e.id);
            }
            None => assert!(row.contains("| own mark |"), "{}: no icon file, so its own mark: {row}", e.id),
        }
    }
    // Every SVG file in the folder is bundled, within the bounds, and has
    // its row in SOURCES.md; every bundled one is in the folder.
    let mut files: Vec<String> = std::fs::read_dir(&icons)
        .unwrap()
        .map(|f| f.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|f| f != "SOURCES.md")
        .collect();
    files.sort();
    let mut bundled: Vec<String> = super::super::icon::BUNDLED.iter().map(|(n, _)| n.to_string()).collect();
    bundled.sort();
    assert_eq!(files, bundled, "assets/icons and model/icon.rs's BUNDLED list the same files");
    for (name, bytes) in super::super::icon::BUNDLED {
        assert!(super::super::icon::is_supported_file(name), "{name}: a mark is an SVG or PNG file");
        assert_eq!(*bytes, std::fs::read(icons.join(name)).unwrap(), "{name}");
        let icon = match super::super::icon::Icon::parse(name, bytes) {
            Ok(icon) => icon,
            Err(why) => panic!("{name} isn't within the bounds: {why}"),
        };
        // At every size it can be drawn at (the quick actions' 14 px too),
        // at every scale, dulled and not: something drawn each time.
        for logical in [12.0f32, 14.0, 16.0] {
            for scale in [1.0f32, 1.25, 1.5, 2.0] {
                let side = (logical * scale).round() as u32;
                for dulled in [false, true] {
                    let image = icon.rasterise(side, side, dulled).expect("a size");
                    assert_eq!(image.len(), (side * side * 4) as usize);
                    assert!(image.chunks(4).any(|p| p[3] == 255), "{name} at {logical} px, {scale}×, {dulled}");
                }
            }
        }
        // A row of its own (our own files), or the official mark of an
        // entry, whose row is checked above.
        assert!(
            sources.lines().any(|l| l.starts_with(&format!("| `{name}` |")))
                || Catalog::shipped().entries().iter().any(|e| e.icon.as_deref() == Some(*name)),
            "{name} has no row in assets/icons/SOURCES.md"
        );
    }
}

/// Whether a program reports is its terminal's record's
/// to say, never the catalog's: `status` is no field of an entry.
#[test]
fn an_entry_says_nothing_of_the_status_protocol() {
    let with_status = STAND_IN.replace("kind = \"agent\"", "kind = \"agent\"\nstatus = true");
    let refused = parse(&with_status).unwrap_err();
    assert!(refused.contains("status"), "{refused}");
    assert!(parse(STAND_IN).is_ok());
}

#[test]
fn an_entry_draws_its_icon_when_it_is_within_the_bounds_else_its_own_mark() {
    let with_icon = |file: &str| STAND_IN.replace("kind = \"agent\"", &format!("kind = \"agent\"\nicon = \"{file}\""));
    // The bundled Yori mark: drawn, and dulled where the bar dulls marks.
    let (catalog, problems) = Catalog::of(parse(&with_icon("yori.svg")).unwrap());
    assert!(problems.is_empty(), "{problems:?}");
    let mark = &catalog.entries()[0].mark;
    assert_eq!(mark.icon.as_ref().map(|s| s.name()), Some("yori.svg"));
    assert_eq!(mark.letters, "Y", "its own mark is kept beside it");
    let dulled = mark.dulled();
    assert!(dulled.dulled && dulled.icon == mark.icon && !mark.dulled);
    // A file that isn't bundled, or breaks the bounds: our own mark, and why.
    let (catalog, problems) = Catalog::of(parse(&with_icon("missing.svg")).unwrap());
    assert_eq!(catalog.entries()[0].mark, Mark::own("Y", Rgba::rgb(0x4C, 0xC3, 0x8A), Rgba::rgb(0x07, 0x21, 0x16)));
    assert!(problems[0].to_string().contains("missing.svg isn't drawn, it isn't in the app"), "{problems:?}");
    let yori = super::super::icon::bundled("yori.svg").unwrap();
    let text = std::str::from_utf8(yori).unwrap();
    let end = text.rfind("</svg>").unwrap();
    let broken = |extra: &str| format!("{}{extra}{}", &text[..end], &text[end..]).into_bytes();
    let big = broken(&format!("<!--{}-->", "x".repeat(super::super::icon::MAX_BYTES)));
    let cases: [(&str, Vec<u8>, &str); 4] = [
        ("big.svg", big, "KiB"),
        ("text.svg", broken("<text>Y</text>"), "<text>"),
        ("image.svg", broken("<image href=\"y.png\" width=\"9\" height=\"9\"/>"), "<image>"),
        ("href.svg", broken("<linearGradient id=\"g\" href=\"https://example.com/g.svg#a\"/>"), "outside itself"),
    ];
    for (file, _, why) in &cases {
        let (catalog, problems) = Catalog::with_icons(parse(&with_icon(file)).unwrap(), |name| {
            cases.iter().find(|(f, _, _)| *f == name).map(|(_, b, _)| b.as_slice())
        });
        let e = &catalog.entries()[0];
        assert_eq!(e.icon.as_deref(), Some(*file));
        assert!(e.mark.icon.is_none(), "{file}: refused, so its own mark");
        assert_eq!(e.mark.letters, "Y");
        assert!(problems.len() == 1 && problems[0].to_string().contains(why), "{file}: {problems:?}");
        assert!(problems[0].to_string().contains("its own mark is"), "{problems:?}");
    }
}

#[test]
fn a_program_is_found_by_its_script_first_then_by_the_name_it_was_started_as() {
    let (catalog, _) = Catalog::of(parse(STAND_IN).unwrap());
    assert_eq!(catalog.find(&program("yori-fake-agent", None)).map(|e| e.id.as_str()), Some("yori-fake-agent"));
    assert_eq!(catalog.find(&program("python3.12", Some("fake.py"))).map(|e| e.id.as_str()), Some("yori-fake-agent"));
    assert!(catalog.find(&program("python3.12", Some("other.py"))).is_none());
    assert!(catalog.find(&program("zsh", None)).is_none());
    // Never by part of a name.
    assert!(catalog.find(&program("yori-fake", None)).is_none());
}

#[test]
fn only_a_harness_build_reads_the_test_catalog() {
    let named = test_catalog(Some("/s/catalog.toml".into()));
    assert_eq!(named.is_some(), cfg!(feature = "harness"), "{named:?}");
    assert_eq!(test_catalog(None), None);
    assert_eq!(test_catalog(Some("".into())), None);
}

#[test]
fn a_test_catalog_adds_entries_after_the_shipped_ones_and_a_bad_one_is_said() {
    let dir = std::env::temp_dir().join(format!("yori-catalog-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let good = dir.join("good.toml");
    std::fs::write(&good, STAND_IN).unwrap();
    let (catalog, problems) = Catalog::load(Some(&good));
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(catalog.entries().last().map(|e| e.id.as_str()), Some("yori-fake-agent"));
    assert_eq!(catalog.entries().len(), Catalog::shipped().entries().len() + 1);
    let bad = dir.join("bad.toml");
    std::fs::write(&bad, STAND_IN.replace("kind = \"agent\"", "kind = \"robot\"")).unwrap();
    let (catalog, problems) = Catalog::load(Some(&bad));
    assert_eq!(catalog, Catalog::shipped());
    assert!(problems[0].to_string().contains("bad.toml"), "{problems:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn entries_are_checked() {
    let bad = |from: &str, to: &str| parse(&STAND_IN.replace(from, to)).unwrap_err();
    assert!(bad("detect = \"yori-fake-agent\"", "detect = \"x; rm -rf ~\"").contains("command name"));
    assert!(bad("letters = \"Y\"", "letters = \"YOR\"").contains("one or two"));
    assert!(bad("#4CC38A", "green").contains("isn't a colour"));
    assert!(bad("id = \"yori-fake-agent\"", "id = \"Fake Agent\"").contains("isn't an id"));
    assert!(bad("start = [\"yori-fake-agent\", \"--quiet\"]", "start = []").contains("argv"));
    assert!(bad("kind = \"agent\"", "kind = \"agent\"\nicon = \"../x.svg\"").contains("icon"));
    assert!(bad("kind = \"agent\"", "kind = \"agent\"\nshape = \"round\"").contains("shape"));
    // Only an editor has a remote form, and it is well formed.
    let remote = |form: &str| format!("kind = \"agent\"\nremote = {form}");
    assert!(bad("kind = \"agent\"", &remote(r#"["a", "{ssh}", "{folder}"]"#)).contains("only an editor"));
    let editor = STAND_IN.replace("kind = \"agent\"", "kind = \"editor\"");
    let bad_editor =
        |form: &str| parse(&editor.replace("kind = \"editor\"", &format!("kind = \"editor\"\nremote = {form}")));
    assert!(bad_editor(r#"["e", "{ssh}", "{folder}"]"#).is_ok());
    assert!(bad_editor(r#"["e", "--port={port}", "ssh-remote+{ssh}", "{folder}"]"#).is_ok());
    assert!(bad_editor(r#"["e", "{folder}"]"#).unwrap_err().contains("once each"));
    assert!(bad_editor(r#"["e", "{ssh}", "{ssh}", "{folder}"]"#).unwrap_err().contains("once each"));
    assert!(bad_editor(r#"["e", "{ssh}", "{folder}", "{port}", "{port}"]"#).unwrap_err().contains("at most once"));
    assert!(bad_editor(r#"["e", "{ssh}", "{folder}", "{user}"]"#).unwrap_err().contains("other than"));
    assert!(bad_editor(r#"["{ssh}", "{folder}"]"#).unwrap_err().contains("first word"));
    assert!(bad_editor(r#"[]"#).unwrap_err().contains("argv"));
    // `{port}` shares no argument with the address or the folder: one
    // left out with no port would take them with it.
    assert!(bad_editor(r#"["e", "ssh://{ssh}:{port}{folder}"]"#).unwrap_err().contains("of its own"));
    assert!(bad_editor(r#"["e", "{ssh}", "{port}:{folder}"]"#).unwrap_err().contains("of its own"));
    let twice = parse(&format!("{STAND_IN}{STAND_IN}")).unwrap();
    let (catalog, problems) = Catalog::of(twice);
    assert_eq!(catalog.entries().len(), 1);
    assert!(problems[0].to_string().contains("twice"));
    // Tool entries: no detect/start, match or match_ext required.
    let tool = r##"
[[program]]
id = "node"
name = "Node.js"
kind = "tool"
match = ["node"]
mark = { letters = "JS", background = "#5FA04E", foreground = "#071806" }
"##;
    let parsed = parse(tool).unwrap();
    assert_eq!(parsed[0].kind, Kind::Tool);
    assert_eq!(parsed[0].detect, None);
    assert!(parsed[0].start.is_empty());
    assert!(!parsed[0].has_terminal_mark(), "a tool with no icon falls back to >_, not the agent spark");
    let (cat, _) = Catalog::of(parsed);
    assert_eq!(cat.agents().count(), 0);
    assert_eq!(cat.editors().count(), 0);
    assert_eq!(cat.tools().count(), 1);
    assert_eq!(&look_exec(&cat).argv[3..], ["sh"], "tools are never probed with command -v");
    let bad_tool =
        |extra: &str| parse(&tool.replace("kind = \"tool\"", &format!("kind = \"tool\"\n{extra}"))).unwrap_err();
    assert!(bad_tool("detect = \"node\"").contains("tool"));
    assert!(bad_tool("start = [\"node\"]").contains("tool"));
    assert!(bad_tool("match_ext = [\".ts\"]").contains("match_ext"));
    assert!(bad_tool("match_ext = [\"TS\"]").contains("match_ext"));
    assert!(parse(&tool.replace("match = [\"node\"]", "")).unwrap_err().contains("match"));
}

#[test]
fn a_look_finds_paths_and_the_shell_and_counts_only_absolute_paths() {
    let (catalog, _) = Catalog::of(parse(STAND_IN).unwrap());
    let exec = look_exec(&catalog);
    assert_eq!(&exec.argv[..2], ["/bin/sh", "-c"]);
    assert_eq!(&exec.argv[3..], ["sh", "yori-fake-agent"]);
    let found = parse_look(&out(
        0,
        "shell\t/bin/zsh\nfound\tyori-fake-agent\t/home/a/bin/yori-fake-agent\nfound\tll\tll\nnoise\n",
    ))
    .unwrap();
    assert_eq!(found.shell.as_deref(), Some("/bin/zsh"));
    assert_eq!(found.paths.len(), 1);
    assert!(found.has(&catalog.entries()[0]));
    assert!(parse_look(&out(3, "")).is_err());
    assert!(parse_look(&ExecOutput { timed_out: true, ..out(0, "") }).is_err());
}

/// Run a look's script here, as the daemon's exec would inside the
/// login shell, with `PATH` and `SHELL` as given and nothing else.
fn run_look(exec: &Exec, path: &str, shell: &Path) -> Installed {
    let started = std::time::Instant::now();
    let out = std::process::Command::new(&exec.argv[0])
        .args(&exec.argv[1..])
        .env_clear()
        .env("PATH", path)
        .env("SHELL", shell)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(started.elapsed() < LOOK_TIMEOUT);
    assert!(out.status.success(), "{out:?}");
    parse_look(&self::out(0, &String::from_utf8(out.stdout).unwrap())).unwrap()
}

#[test]
fn a_name_the_login_shell_doesnt_find_is_looked_for_in_an_interactive_one() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = std::env::temp_dir().join(format!("yori-app-look-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (rc_bin, fish) = (dir.join("rc-bin"), dir.join("fish"));
    std::fs::create_dir_all(&rc_bin).unwrap();
    std::fs::create_dir_all(&fish).unwrap();
    let script = |path: &Path, text: &str| {
        std::fs::write(path, text).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    script(&rc_bin.join("yori-fake-agent"), "#!/bin/sh\n");
    // A stand-in zsh: interactive, its rc talks (without a newline
    // too), defines an alias-like name, and puts `rc-bin` on PATH.
    let zsh = dir.join("zsh");
    script(
        &zsh,
        &format!(
            "#!/bin/sh\n[ \"$1\" = -i ] || exit 1\necho 'Welcome!'\nprintf 'no newline'\nPATH={}:$PATH\nshift\n[ \"$1\" = -c ] || exit 1\nexec /bin/sh -c \"$2\"\n",
            rc_bin.display()
        ),
    );
    let (catalog, _) = Catalog::of(parse(STAND_IN).unwrap());
    let mut exec = look_exec(&catalog);
    exec.argv.extend(["ls".to_string(), "yori-not-anywhere".to_string()]);
    let found = run_look(&exec, "/usr/bin:/bin", &zsh);
    assert_eq!(found.shell.as_deref(), zsh.to_str());
    let agent = rc_bin.join("yori-fake-agent");
    assert_eq!(found.paths.get("yori-fake-agent").map(String::as_str), agent.to_str(), "{found:?}");
    assert!(found.paths.get("ls").is_some_and(|p| p.ends_with("/ls")), "the login shell's own");
    assert!(!found.paths.contains_key("yori-not-anywhere"));
    // A shell that isn't POSIX isn't asked (fish reads its config
    // either way); nor one that isn't there.
    let not_posix = fish.join("fish");
    std::fs::copy(&zsh, &not_posix).unwrap();
    assert!(!run_look(&exec, "/usr/bin:/bin", &not_posix).paths.contains_key("yori-fake-agent"));
    assert!(!run_look(&exec, "/usr/bin:/bin", &dir.join("nowhere/zsh")).paths.contains_key("yori-fake-agent"));
    // One that prints no PATH (it failed, say) changes nothing.
    let quiet = dir.join("bash");
    script(&quiet, "#!/bin/sh\necho 'just talk'\nexit 3\n");
    let found = run_look(&exec, "/usr/bin:/bin", &quiet);
    assert!(!found.paths.contains_key("yori-fake-agent") && found.paths.contains_key("ls"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_entry_starts_through_the_login_shell_by_the_path_found() {
    let (catalog, _) = Catalog::of(parse(STAND_IN).unwrap());
    let e = &catalog.entries()[0];
    let mut found = Installed { shell: Some("/usr/bin/zsh".into()), paths: BTreeMap::new() };
    assert_eq!(start_argv(e, &found, None), None, "not installed: nothing to start");
    found.paths.insert("yori-fake-agent".into(), "/home/a/bin/yori-fake-agent".into());
    assert_eq!(
        start_argv(e, &found, None).unwrap(),
        ["/usr/bin/zsh", "-l", "-c", "exec \"$@\"", "zsh", "/home/a/bin/yori-fake-agent", "--quiet"]
    );
    found.shell = Some("/usr/bin/fish".into());
    assert_eq!(start_argv(e, &found, None).unwrap()[..4], ["/usr/bin/fish", "-l", "-c", "exec $argv"]);
    found.shell = Some("/usr/bin/nu".into());
    assert_eq!(start_argv(e, &found, None).unwrap()[..5], ["/bin/sh", "-l", "-c", "exec \"$@\"", "sh"]);
    let shipped = Catalog::shipped();
    let editor = shipped.editors().next().unwrap();
    let mut found = Installed { shell: None, paths: BTreeMap::new() };
    found.paths.insert(editor.detect.clone().unwrap(), "/usr/bin/ed-cmd".into());
    assert_eq!(start_argv(editor, &found, None), None, "an editor needs its folder");
    assert_eq!(start_argv(editor, &found, Some("/src/api")).unwrap()[5..], ["/usr/bin/ed-cmd", "/src/api"]);
}

#[test]
fn an_editors_remote_form_puts_the_address_port_and_folder_each_in_one_argument() {
    let shipped = Catalog::shipped();
    let editor = shipped.editors().next().unwrap().clone();
    let mut found = Installed { shell: Some("/bin/zsh".into()), paths: BTreeMap::new() };
    let at = |address: &str, port| yori_client::SshAddress { address: address.into(), port };
    let folder = "/home/alice/my project";
    assert_eq!(remote_argv(&editor, &found, &at("alice@build", None), folder), Err(NoRemote::NotInstalled));
    found.paths.insert(editor.detect.clone().unwrap(), "/usr/bin/ed-cmd".into());
    // The shipped editor: no port in its form, so one with a port is refused.
    let argv = remote_argv(&editor, &found, &at("alice@build", None), folder).unwrap();
    assert_eq!(argv[..5], ["/bin/zsh", "-l", "-c", "exec \"$@\"", "zsh"]);
    assert_eq!(argv[5], "/usr/bin/ed-cmd");
    assert!(argv[6..].iter().any(|a| a.ends_with("alice@build")), "{argv:?}");
    assert_eq!(argv.last().map(String::as_str), Some(folder), "the folder whole, spaces and all");
    assert_eq!(remote_argv(&editor, &found, &at("alice@build", Some(2222)), folder), Err(NoRemote::NoPort));
    // One that takes a port: in its own argument, left out without one;
    // nothing put in is read as a placeholder.
    let mut e = editor.clone();
    e.remote = Some(vec!["ed".into(), "--port={port}".into(), "--to".into(), "{ssh}".into(), "{folder}".into()]);
    let argv = remote_argv(&e, &found, &at("a@{folder}", Some(2222)), "/src/{ssh}").unwrap();
    assert_eq!(argv[5..], ["/usr/bin/ed-cmd", "--port=2222", "--to", "a@{folder}", "/src/{ssh}"]);
    let argv = remote_argv(&e, &found, &at("ci-box", None), "/src").unwrap();
    assert_eq!(argv[5..], ["/usr/bin/ed-cmd", "--to", "ci-box", "/src"]);
    // A form the check refuses, built anyway: every placeholder of an
    // argument put in at once with a port, and refused without one,
    // never run with a part missing.
    e.remote = Some(vec!["ed".into(), "ssh://{ssh}:{port}{folder}".into()]);
    let argv = remote_argv(&e, &found, &at("alice@build", Some(2222)), "/src").unwrap();
    assert_eq!(argv[5..], ["/usr/bin/ed-cmd", "ssh://alice@build:2222/src"]);
    assert!(matches!(remote_argv(&e, &found, &at("alice@build", None), "/src"), Err(NoRemote::Bad(_))));
    // A folder that isn't absolute there is refused.
    let e2 = editor.clone();
    for folder in ["src", "-x", "", "~/src"] {
        assert!(
            matches!(remote_argv(&e2, &found, &at("ci-box", None), folder), Err(NoRemote::Bad(why)) if why.contains("absolute")),
            "{folder:?}"
        );
    }
    e.remote = None;
    assert_eq!(remote_argv(&e, &found, &at("ci-box", None), "/src"), Err(NoRemote::NoForm));
}

#[test]
fn each_machine_is_looked_at_once_and_again_on_focus_after_an_hour() {
    let mut i = Installs::default();
    let m = MachineId::new("aa");
    let t0 = Instant::now();
    i.reached(&m);
    i.reached(&m);
    assert_eq!(i.take_asks(), std::slice::from_ref(&m));
    assert!(i.looking(&m));
    let found = Installed { shell: None, paths: [("a".to_string(), "/a".to_string())].into() };
    assert!(i.on_found(&m, Ok(found.clone()), t0));
    i.reached(&m);
    i.on_focus(t0 + Duration::from_secs(60));
    assert!(i.take_asks().is_empty(), "not again within the hour");
    i.on_focus(t0 + LOOK_AGAIN);
    assert_eq!(i.take_asks(), std::slice::from_ref(&m));
    assert_eq!(i.of(&m), Some(&found), "what it had stays meanwhile");
    // A failed look again keeps what was found.
    assert!(!i.on_found(&m, Err("no".into()), t0 + LOOK_AGAIN));
    assert_eq!(i.of(&m), Some(&found));
    // A machine whose first look failed is looked at when next reached.
    let n = MachineId::new("bb");
    i.reached(&n);
    i.take_asks();
    i.on_found(&n, Err("refused".into()), t0);
    assert_eq!(i.of(&n), None);
    i.reached(&n);
    assert_eq!(i.take_asks(), [n]);
}

#[test]
fn the_pane_bars_mark_is_the_boards_dulled_placeholder() {
    let mark = Mark::own("C", Rgba::parse("#D9775A").unwrap(), Rgba::parse("#2A0E05").unwrap());
    let d = mark.dulled();
    let near = |a: Rgba, b: &str| {
        let b = Rgba::parse(b).unwrap();
        (a.r as i32 - b.r as i32).abs() <= 3
            && (a.g as i32 - b.g as i32).abs() <= 3
            && (a.b as i32 - b.b as i32).abs() <= 3
    };
    assert!(near(d.background, "#8A5E50"), "{:?}", d.background);
    assert!(near(d.foreground, "#1A0B06"), "{:?}", d.foreground);
}
