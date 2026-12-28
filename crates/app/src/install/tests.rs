use super::into_place::run_started;
use super::launcher::exec_arg;
use super::*;
use std::io::Read as _;
use std::os::unix::fs::PermissionsExt as _;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("yori-install-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn dotted(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with('.'))
        .collect();
    names.sort();
    names
}

fn a_build(dir: &Path, text: &str) -> PathBuf {
    let path = dir.join(format!("built-{text}"));
    std::fs::write(&path, text).unwrap();
    path
}

/// A process id that ran and has ended: a crashed install's.
fn ended_pid() -> u32 {
    let mut child = std::process::Command::new("/bin/sh").arg("-c").arg("exit 0").spawn().unwrap();
    let pid = child.id();
    child.wait().unwrap();
    pid
}

#[test]
fn linux_puts_the_binary_beside_yori_and_a_launcher_with_icons_in_the_data_folder() {
    let dir = scratch("linux");
    let (bin, data) = (dir.join("bin"), dir.join("data"));
    let first = install_linux(&a_build(&dir, "one"), &bin, &data).unwrap();
    assert_eq!(first.app, bin.join("yori-app"));
    assert!(!first.replaced);
    assert_eq!(std::fs::read_to_string(&first.app).unwrap(), "one");
    assert_eq!(std::fs::metadata(&first.app).unwrap().permissions().mode() & 0o777, 0o755);
    let launcher = first.launcher.clone().unwrap();
    assert_eq!(launcher, data.join("applications/yori.desktop"));
    let entry = std::fs::read_to_string(&launcher).unwrap();
    let (app, yori) = (first.app.display(), bin.join("yori"));
    assert!(entry.lines().any(|l| l == format!("Exec=env YORI_APP_YORI={} {app}", yori.display())), "{entry}");
    assert!(entry.lines().any(|l| l == format!("TryExec={app}")), "{entry}");
    for size in [128, 256, 512] {
        let png = std::fs::read(data.join(format!("icons/hicolor/{size}x{size}/apps/yori.png"))).unwrap();
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), size);
    }
    assert!(data.join("icons/hicolor/scalable/apps/yori.svg").is_file());

    // A running app holds the old binary open: it reads the old one on.
    let mut running = std::fs::File::open(&first.app).unwrap();
    let again = install_linux(&a_build(&dir, "two"), &bin, &data).unwrap();
    assert!(again.replaced);
    assert_eq!(std::fs::read_to_string(&again.app).unwrap(), "two");
    let mut old = String::new();
    running.read_to_string(&mut old).unwrap();
    assert_eq!(old, "one");
    for d in [bin.clone(), data.join("applications"), data.join("icons/hicolor/256x256/apps")] {
        assert_eq!(dotted(&d), Vec::<String>::new(), "{}", d.display());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_failed_copy_leaves_the_old_binary_and_nothing_half_written() {
    let dir = scratch("failed");
    let (bin, data) = (dir.join("bin"), dir.join("data"));
    install_linux(&a_build(&dir, "one"), &bin, &data).unwrap();
    let why = install_linux(&dir.join("missing"), &bin, &data).unwrap_err();
    assert!(why.to_string().contains(&dir.join("missing").display().to_string()), "{why}");
    assert_eq!(std::fs::read_to_string(bin.join("yori-app")).unwrap(), "one");
    assert_eq!(dotted(&bin), Vec::<String>::new());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_launcher_that_cant_be_written_leaves_the_old_binary_and_names_where() {
    let dir = scratch("unwritable");
    let (bin, data) = (dir.join("bin"), dir.join("data"));
    install_linux(&a_build(&dir, "one"), &bin, &data).unwrap();
    let applications = data.join("applications");
    std::fs::set_permissions(&applications, std::fs::Permissions::from_mode(0o555)).unwrap();
    let refused = install_linux(&a_build(&dir, "two"), &bin, &data);
    std::fs::set_permissions(&applications, std::fs::Permissions::from_mode(0o755)).unwrap();
    let why = refused.unwrap_err().to_string();
    assert!(why.contains(&applications.join("yori.desktop").display().to_string()), "{why}");
    assert_eq!(std::fs::read_to_string(bin.join("yori-app")).unwrap(), "one", "the binary goes last");
    assert_eq!(dotted(&bin), Vec::<String>::new());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_bundle_is_made_and_signed_beside_the_old_one_then_swapped_in() {
    let dir = scratch("bundle");
    let apps = dir.join("Applications");
    let yori = dir.join("bin/yori");
    let signed = std::sync::Mutex::new(Vec::new());
    let sign = |b: &Path| {
        assert!(b.join("Contents/MacOS/yori-app").is_file(), "signed once whole");
        signed.lock().unwrap().push(b.to_path_buf());
        Ok(())
    };
    let first = install_bundle(&a_build(&dir, "one"), &apps, "1.2.3", &yori, &sign).unwrap();
    assert_eq!(first.app, apps.join("Yori.app"));
    assert!(!first.replaced);
    let contents = first.app.join("Contents");
    let plist = std::fs::read_to_string(contents.join("Info.plist")).unwrap();
    assert!(plist.contains("<key>CFBundleExecutable</key>\n\t<string>yori-app</string>"), "{plist}");
    assert!(plist.contains("<string>1.2.3</string>"));
    let lsenv = format!("<key>YORI_APP_YORI</key>\n\t\t<string>{}</string>", yori.display());
    assert!(plist.contains(&lsenv), "{plist}");
    assert!(std::fs::read(contents.join("Resources/Yori.icns")).unwrap().starts_with(b"icns"));
    let binary = contents.join("MacOS/yori-app");
    assert_eq!(std::fs::metadata(&binary).unwrap().permissions().mode() & 0o777, 0o755);
    // Signed where it was made, with the bundle's own name, never in place.
    let at = signed.lock().unwrap()[0].clone();
    assert_eq!(at.file_name().unwrap(), "Yori.app");
    assert_ne!(at, first.app);
    assert_eq!(at.parent().unwrap().parent().unwrap(), apps);

    let mut running = std::fs::File::open(&binary).unwrap();
    let again = install_bundle(&a_build(&dir, "two"), &apps, "1.2.4", &yori, &sign).unwrap();
    assert!(again.replaced);
    assert_eq!(std::fs::read_to_string(&binary).unwrap(), "two");
    let mut old = String::new();
    running.read_to_string(&mut old).unwrap();
    assert_eq!(old, "one", "the running app's binary reads on");
    assert_eq!(dotted(&apps), Vec::<String>::new(), "the old bundle and the work folder are gone");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_bundle_is_never_missing_while_a_new_one_goes_in() {
    // Removing the old bundle and then renaming the new one in would
    // leave no `Yori.app` for a moment; a watcher looking all the
    // while must always find one.
    let dir = scratch("never-missing");
    let apps = dir.join("Applications");
    let yori = dir.join("bin/yori");
    install_bundle(&a_build(&dir, "one"), &apps, "1", &yori, &|_| Ok(())).unwrap();
    let binary = apps.join("Yori.app/Contents/MacOS/yori-app");
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let watcher = {
        let (stop, binary) = (stop.clone(), binary.clone());
        std::thread::spawn(move || {
            let (mut looks, mut missing) = (0u64, 0u64);
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                looks += 1;
                if !binary.is_file() {
                    missing += 1;
                }
            }
            (looks, missing)
        })
    };
    // Removing then renaming left it missing a few dozen times in 8.
    for n in 0..4 {
        install_bundle(&a_build(&dir, &format!("build{n}")), &apps, "1", &yori, &|_| Ok(())).unwrap();
    }
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let (looks, missing) = watcher.join().unwrap();
    assert!(looks > 100, "the watcher looked only {looks} times");
    assert_eq!(missing, 0, "Yori.app was missing {missing} of {looks} looks");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_bundle_that_fails_to_sign_replaces_nothing() {
    let dir = scratch("unsigned");
    let apps = dir.join("Applications");
    let yori = dir.join("bin/yori");
    install_bundle(&a_build(&dir, "one"), &apps, "1", &yori, &|_| Ok(())).unwrap();
    let refused = install_bundle(&a_build(&dir, "two"), &apps, "2", &yori, &|_| Err(io::Error::other("no")));
    assert!(refused.is_err());
    assert_eq!(std::fs::read_to_string(apps.join("Yori.app/Contents/MacOS/yori-app")).unwrap(), "one");
    assert_eq!(dotted(&apps), Vec::<String>::new());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn what_a_crashed_install_left_is_cleared_but_nothing_else() {
    let dir = scratch("leftovers");
    let apps = dir.join("Applications");
    std::fs::create_dir_all(&apps).unwrap();
    let dead = ended_pid();
    let crashed = apps.join(format!(".yori-install-{dead}-0"));
    std::fs::create_dir_all(crashed.join("Yori.app/Contents")).unwrap();
    // One whose process still runs (another install going on), and
    // other dot files, are left.
    let running = apps.join(format!(".yori-install-{}-0", std::os::unix::process::parent_id()));
    std::fs::create_dir_all(&running).unwrap();
    std::fs::write(apps.join(".DS_Store"), "").unwrap();
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join(format!(".yori-app.new-{dead}-3")), "half").unwrap();
    // All made an hour before this install began.
    let hour_ago = run_started() - Duration::from_secs(3600);
    for path in [&crashed, &running, &apps.join(".DS_Store"), &bin.join(format!(".yori-app.new-{dead}-3"))] {
        std::fs::File::open(path).unwrap().set_modified(hour_ago).unwrap();
    }
    // And one made since, by a process that has ended: not this run's to clear.
    let recent = apps.join(format!(".yori-install-{dead}-1"));
    std::fs::create_dir_all(&recent).unwrap();
    std::fs::File::open(&recent).unwrap().set_modified(run_started() + Duration::from_secs(60)).unwrap();
    install_bundle(&a_build(&dir, "one"), &apps, "1", &bin.join("yori"), &|_| Ok(())).unwrap();
    assert!(!crashed.exists(), "a crashed install's work folder is cleared");
    assert!(running.exists() && recent.exists() && apps.join(".DS_Store").exists());
    install_linux(&a_build(&dir, "one"), &bin, &dir.join("data")).unwrap();
    assert_eq!(dotted(&bin), Vec::<String>::new(), "a crashed install's half-written binary is cleared");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn swapping_exchanges_two_folders_in_one_rename() {
    let dir = scratch("swap");
    let (a, b) = (dir.join("a"), dir.join("b"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    std::fs::write(a.join("f"), "a").unwrap();
    std::fs::write(b.join("f"), "b").unwrap();
    swap(&a, &b).unwrap();
    assert_eq!(std::fs::read_to_string(a.join("f")).unwrap(), "b");
    assert_eq!(std::fs::read_to_string(b.join("f")).unwrap(), "a");
    assert!(swap(&a, &dir.join("missing")).is_err(), "both must exist");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_running_build_knows_when_another_is_installed_over_it() {
    let dir = scratch("exe");
    let bin = dir.join("bin");
    install_linux(&a_build(&dir, "one"), &bin, &dir.join("data")).unwrap();
    let exe = Exe::at(&bin.join("yori-app")).unwrap();
    assert!(!exe.replaced());
    install_linux(&a_build(&dir, "two"), &bin, &dir.join("data")).unwrap();
    assert!(exe.replaced());
    std::fs::remove_file(bin.join("yori-app")).unwrap();
    assert!(!exe.replaced(), "removed is no newer build");
    assert!(Exe::current().is_some_and(|e| !e.replaced()), "this test's own binary");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn exec_arguments_are_quoted_only_when_they_need_it() {
    assert_eq!(exec_arg("/home/a/.local/bin/yori-app"), "/home/a/.local/bin/yori-app");
    assert_eq!(exec_arg("YORI_APP_YORI=/home/a/.local/bin/yori"), "YORI_APP_YORI=/home/a/.local/bin/yori");
    assert_eq!(exec_arg("/home/a b/yori-app"), "\"/home/a b/yori-app\"");
    assert_eq!(exec_arg("/x/100%/$y"), "\"/x/100%%/\\\\$y\"");
    assert_eq!(exec_arg("/x\\y"), "\"/x\\\\\\\\y\"");
    assert!(desktop_entry(Path::new("/x\ny"), Path::new("/b/yori")).is_err());
    let entry = desktop_entry(Path::new("/a b/yori-app"), Path::new("/a b/yori")).unwrap();
    assert!(entry.starts_with("[Desktop Entry]\n"));
    for line in [
        "Type=Application",
        "Name=Yori",
        "TryExec=/a b/yori-app",
        "Exec=env \"YORI_APP_YORI=/a b/yori\" \"/a b/yori-app\"",
        "Icon=yori",
        "StartupNotify=true",
        "StartupWMClass=yori",
    ] {
        assert!(entry.lines().any(|l| l == line), "{line} in {entry}");
    }
}

#[test]
fn the_plist_names_the_binary_icon_identifier_and_yori() {
    let plist = info_plist("0.1.0<", Path::new("/Users/a & b/.local/bin/yori")).unwrap();
    for want in [
        "<string>yori-app</string>",
        "<string>Yori</string>",
        "<string>io.github.matthammond96.yori</string>",
        "<string>/Users/a &amp; b/.local/bin/yori</string>",
    ] {
        assert!(plist.contains(want), "{want}");
    }
    assert!(plist.contains("<string>0.1.0&lt;</string>"), "a version can't break the XML");
}

#[test]
fn the_portable_plist_omits_ls_environment_and_escapes_version() {
    let plist = info_plist_portable("0.2.0<");
    for want in ["<string>yori-app</string>", "<string>Yori</string>", "<string>io.github.matthammond96.yori</string>"]
    {
        assert!(plist.contains(want), "{want}");
    }
    assert!(plist.contains("<string>0.2.0&lt;</string>"));
    assert!(!plist.contains("LSEnvironment"), "{plist}");
    assert!(!plist.contains("YORI_APP_YORI"), "{plist}");
}

#[test]
fn the_portable_bundle_packages_both_binaries_with_no_machine_paths() {
    let dir = scratch("portable-bundle");
    let out = dir.join("stage");
    let app_bin = a_build(&dir, "app-one");
    let yori_bin = a_build(&dir, "yori-one");
    let bundle = build_portable_bundle(&app_bin, &yori_bin, &out, "1.2.3").unwrap();
    assert_eq!(bundle, out.join("Yori.app"));
    let contents = bundle.join("Contents");
    let plist = std::fs::read_to_string(contents.join("Info.plist")).unwrap();
    assert!(plist.contains("<string>1.2.3</string>"), "{plist}");
    assert!(!plist.contains("LSEnvironment"), "{plist}");
    assert!(std::fs::read(contents.join("Resources/Yori.icns")).unwrap().starts_with(b"icns"));
    let bundled_app = contents.join("MacOS/yori-app");
    let bundled_yori = contents.join("MacOS/yori");
    assert_eq!(std::fs::read_to_string(&bundled_app).unwrap(), "app-one");
    assert_eq!(std::fs::read_to_string(&bundled_yori).unwrap(), "yori-one");
    assert_eq!(std::fs::metadata(&bundled_app).unwrap().permissions().mode() & 0o777, 0o755);
    assert_eq!(std::fs::metadata(&bundled_yori).unwrap().permissions().mode() & 0o777, 0o755);

    // Building again replaces the existing bundle cleanly.
    build_portable_bundle(&a_build(&dir, "app-two"), &a_build(&dir, "yori-two"), &out, "1.2.4").unwrap();
    assert_eq!(std::fs::read_to_string(&bundled_app).unwrap(), "app-two");
    assert_eq!(std::fs::read_to_string(&bundled_yori).unwrap(), "yori-two");
    assert_eq!(dotted(&out), Vec::<String>::new());

    // A missing daemon binary leaves the previous bundle intact.
    assert!(build_portable_bundle(&a_build(&dir, "app-three"), &dir.join("missing"), &out, "1.2.5").is_err());
    assert_eq!(std::fs::read_to_string(&bundled_app).unwrap(), "app-two");
    assert_eq!(dotted(&out), Vec::<String>::new());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_app_answers_only_while_its_socket_listens_and_asking_never_hangs() {
    let dir = scratch("answers");
    let socket = dir.join("app.sock");
    assert!(!app_answers(&socket));
    let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    // It never accepts: the kernel's queue answers for it.
    assert!(app_answers(&socket));
    drop(listener);
    assert!(!app_answers(&socket), "a socket left behind answers nothing");
    std::fs::write(dir.join("file"), "").unwrap();
    let started = std::time::Instant::now();
    assert!(!app_answers(&dir.join("file")), "a file isn't a socket");
    assert!(!app_answers(&dir.join("x".repeat(200))), "too long a path");
    assert!(started.elapsed() < PROBE_WAIT);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn portable_bundle_includes_adjacent_browser_helper_when_present() {
    let dir = scratch("browser-helper");
    let out = dir.join("out");
    let app = dir.join("yori-app");
    let helper = dir.join(BROWSER_HELPER);
    let yori = a_build(&dir, "yori-bin");
    std::fs::write(&app, "app-bin").unwrap();
    std::fs::write(&helper, "helper-bin").unwrap();

    let dest = build_portable_bundle(&app, &yori, &out, "1.2.3").unwrap();
    let bundled_helper = dest.join("Contents/MacOS").join(BROWSER_HELPER);
    assert_eq!(std::fs::read_to_string(&bundled_helper).unwrap(), "helper-bin");
    assert_eq!(std::fs::metadata(&bundled_helper).unwrap().permissions().mode() & 0o777, 0o755);
    std::fs::remove_dir_all(&dir).unwrap();
}
