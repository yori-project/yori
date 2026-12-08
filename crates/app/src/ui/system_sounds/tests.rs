use super::*;
use std::os::unix::fs::symlink;

/// A scratch folder of this test's own, empty.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("yori-system-sounds-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// An empty file at `path`, its folders made.
fn touch(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"").unwrap();
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

#[test]
fn a_sound_is_a_file_its_player_plays_named_as_the_settings_accept() {
    let name = |file: &str| sound_name(OsStr::new(file), MAC_EXTENSIONS);
    assert_eq!(name("Glass.aiff").as_deref(), Some("Glass"));
    assert_eq!(name("Ping.AIFF").as_deref(), Some("Ping"), "an extension in any case");
    assert_eq!(name("My Chime.m4a").as_deref(), Some("My Chime"));
    for not in ["README", "notes.txt", "index.theme", ".aiff", ".hidden.aiff", "a$b.aiff", "Glass.oga"] {
        assert_eq!(name(not), None, "{not}");
    }
    let theme = |file: &str| sound_name(OsStr::new(file), THEME_EXTENSIONS);
    assert_eq!(theme("message-new-instant.oga").as_deref(), Some("message-new-instant"));
    assert_eq!(theme("complete.ogg").as_deref(), Some("complete"));
    assert_eq!(theme("bell.aiff"), None);
    let long = format!("{}.wav", "a".repeat(65));
    assert_eq!(theme(&long), None, "longer than a setting may name");
}

#[test]
fn a_theme_lists_its_sounds_two_folders_down_and_never_through_a_folder_link() {
    let root = scratch("theme");
    let sounds = root.join("sounds");
    touch(&sounds.join("freedesktop/stereo/bell.oga"));
    touch(&sounds.join("freedesktop/stereo/complete.oga"));
    touch(&sounds.join("freedesktop/index.theme"));
    touch(&sounds.join("other/stereo/deeper/hidden.oga"));
    touch(&sounds.join("loose.oga"));
    touch(&root.join("elsewhere/stereo/linked-away.oga"));
    // A link to a file is followed; a dangling one, or one to a folder, isn't.
    symlink(sounds.join("freedesktop/stereo/bell.oga"), sounds.join("other/stereo/dialog-warning.oga")).unwrap();
    symlink(root.join("gone.oga"), sounds.join("other/stereo/dangling.oga")).unwrap();
    symlink(root.join("elsewhere"), sounds.join("linked-theme")).unwrap();
    symlink(root.join("elsewhere/stereo"), sounds.join("other/linked-profile")).unwrap();

    let folders = SoundFolders { roots: vec![sounds], depth: THEME_DEPTH, extensions: THEME_EXTENSIONS };
    let found = find(&folders);
    assert_eq!(sorted(found.names), ["bell", "complete", "dialog-warning"]);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_mac_folder_lists_the_files_in_it_and_a_missing_one_nothing() {
    let root = scratch("mac");
    touch(&root.join("Sounds/Glass.aiff"));
    touch(&root.join("Sounds/Mine.caf"));
    touch(&root.join("Sounds/Folder/Inside.aiff"));
    touch(&root.join("Sounds/notes.txt"));
    let folders =
        SoundFolders { roots: vec![root.join("Sounds"), root.join("Missing")], depth: 0, extensions: MAC_EXTENSIONS };
    let found = find(&folders);
    assert_eq!(sorted(found.names), ["Glass", "Mine"]);
    assert!(found.problems.is_empty(), "a folder that isn't there is no problem: {:?}", found.problems);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_folder_that_cant_be_read_lists_nothing_and_says_so_once() {
    use std::os::unix::fs::PermissionsExt as _;
    let root = scratch("unreadable");
    touch(&root.join("Locked/Glass.aiff"));
    touch(&root.join("Open/Ping.aiff"));
    std::fs::set_permissions(root.join("Locked"), std::fs::Permissions::from_mode(0o000)).unwrap();
    // Run as root, every folder can be read: nothing to check then.
    if std::fs::read_dir(root.join("Locked")).is_ok() {
        std::fs::set_permissions(root.join("Locked"), std::fs::Permissions::from_mode(0o700)).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        return;
    }
    let folders =
        SoundFolders { roots: vec![root.join("Locked"), root.join("Open")], depth: 0, extensions: MAC_EXTENSIONS };
    let found = find(&folders);
    std::fs::set_permissions(root.join("Locked"), std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(found.names, ["Ping"]);
    assert_eq!(found.problems.len(), 1, "{:?}", found.problems);
    assert!(found.problems[0].contains("Locked"), "{:?}", found.problems);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_mac_reads_the_systems_sounds_then_the_persons_own() {
    let folders = mac_folders(Some("/Users/sam".into()));
    assert_eq!(folders.roots, [PathBuf::from("/System/Library/Sounds"), PathBuf::from("/Users/sam/Library/Sounds")]);
    assert_eq!((folders.depth, folders.extensions), (0, MAC_EXTENSIONS));
    assert_eq!(mac_folders(None).roots, [PathBuf::from("/System/Library/Sounds")]);
}

#[test]
fn linux_reads_the_xdg_data_folders_sounds_with_their_defaults() {
    let env = |pairs: &'static [(&'static str, &'static str)]| {
        move |key: &str| pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| OsString::from(v))
    };
    let roots = |folders: SoundFolders| folders.roots;
    let defaults = theme_folders(env(&[("HOME", "/home/sam")]));
    assert_eq!((defaults.depth, defaults.extensions), (THEME_DEPTH, THEME_EXTENSIONS));
    assert_eq!(
        defaults.roots,
        ["/home/sam/.local/share/sounds", "/usr/local/share/sounds", "/usr/share/sounds"].map(PathBuf::from)
    );
    let set = env(&[("HOME", "/home/sam"), ("XDG_DATA_HOME", "/data"), ("XDG_DATA_DIRS", "/a:/b")]);
    assert_eq!(roots(theme_folders(set)), ["/data/sounds", "/a/sounds", "/b/sounds"].map(PathBuf::from));
    // Empty is unset, and a relative path is ignored.
    let odd = env(&[("HOME", "/home/sam"), ("XDG_DATA_HOME", "rel"), ("XDG_DATA_DIRS", "rel:/b:")]);
    assert_eq!(roots(theme_folders(odd)), ["/home/sam/.local/share/sounds", "/b/sounds"].map(PathBuf::from));
    let empty = env(&[("XDG_DATA_HOME", ""), ("XDG_DATA_DIRS", "")]);
    assert_eq!(roots(theme_folders(empty)), ["/usr/local/share/sounds", "/usr/share/sounds"].map(PathBuf::from));
}

#[test]
fn a_folder_whose_read_fails_partway_lists_nothing_and_says_so_once() {
    let file = |name: &str| Ok(Entry { name: name.into(), path: PathBuf::from("/s").join(name), kind: Kind::File });
    let failed = || Err(std::io::Error::other("its kind couldn't be told"));
    let mut found = Found::default();
    take(Path::new("/s"), [file("Glass.aiff"), failed(), file("Ping.aiff")].into_iter(), 0, MAC_EXTENSIONS, &mut found);
    assert_eq!(found.names, Vec::<String>::new(), "nothing of it, not what came before the failure");
    assert_eq!(found.problems, ["couldn't read all of /s: its kind couldn't be told"]);
    // Read whole, the same entries list their sounds.
    let mut found = Found::default();
    take(Path::new("/s"), [file("Glass.aiff"), file("Ping.aiff")].into_iter(), 0, MAC_EXTENSIONS, &mut found);
    assert_eq!(found.names, ["Glass", "Ping"]);
}
