use super::super::tests::scratch;
use super::*;
use crate::model::icon::bundled;
use std::path::PathBuf;

/// A folder of icons with `files` in it.
fn with(name: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let dir = scratch(name);
    std::fs::create_dir_all(dir.join(FOLDER)).unwrap();
    for (file, bytes) in files {
        std::fs::write(dir.join(FOLDER).join(file), bytes).unwrap();
    }
    dir
}

fn read(dir: &Path, last: &[ActionIcon]) -> (Vec<ActionIcon>, Vec<String>) {
    let mut problems = Vec::new();
    let icons = load(dir, last, &mut problems);
    (icons, problems)
}

fn svg() -> &'static [u8] {
    bundled("yori.svg").unwrap()
}

/// A picture as big as one may be: 16 MiB decoded.
fn largest_png() -> Vec<u8> {
    let side = crate::model::icon::MAX_PNG_DIM;
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, side, side);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&vec![0; (side * side) as usize]).unwrap();
    writer.finish().unwrap();
    bytes
}

#[test]
fn an_icon_in_bounds_is_read_and_one_that_isnt_says_why() {
    let files: &[(&str, &[u8])] =
        &[("good.svg", svg()), ("bad.svg", b"<svg"), ("n\u{e9}.svg", svg()), ("notes.txt", b"x"), (".a.svg", svg())];
    let dir = with("icons-read", files);
    std::fs::create_dir(dir.join(FOLDER).join("folder.png")).unwrap();
    let (icons, problems) = read(&dir, &[]);
    assert_eq!(icons.iter().map(|i| i.file.as_str()).collect::<Vec<_>>(), ["good.svg"]);
    assert_eq!(problems.len(), 3, "{problems:?}");
    let said = |file: &str| problems.iter().any(|p| p.starts_with(&format!("{FOLDER}/{file}: ")));
    assert!(said("bad.svg") && said("n\u{e9}.svg") && said("folder.png"), "{problems:?}");
    // A changed file is another icon; an unchanged one the same.
    assert_eq!(read(&dir, &icons).0, icons);
    std::fs::write(dir.join(FOLDER).join("good.svg"), [svg(), b"\n"].concat()).unwrap();
    assert_ne!(read(&dir, &icons).0, icons);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn at_most_64_icons_and_64_mib_of_them_are_read() {
    let many: Vec<String> = (0..70).map(|i| format!("{i:02}.svg")).collect();
    let files: Vec<(&str, &[u8])> = many.iter().map(|n| (n.as_str(), svg())).collect();
    let dir = with("icons-many", &files);
    let (icons, problems) = read(&dir, &[]);
    assert_eq!((icons.len(), problems.len()), (MAX_FILES, 1), "{problems:?}");
    let source = dir.join("one-more.svg");
    std::fs::write(&source, [svg(), b"\n"].concat()).unwrap();
    assert!(add(&dir, &source, &icons).unwrap_err().contains("64 icons already"));
    let _ = std::fs::remove_dir_all(&dir);

    let big = largest_png();
    let dir =
        with("icons-big", &[("1.png", &big), ("2.png", &big), ("3.png", &big), ("4.png", &big), ("5.svg", svg())]);
    let (icons, problems) = read(&dir, &[]);
    assert_eq!((icons.len(), problems.len()), (5, 0), "{problems:?}");
    let source = dir.join("fifth.png");
    std::fs::write(&source, [&big[..], b"\n"].concat()).unwrap();
    assert!(add(&dir, &source, &icons).unwrap_err().contains("64 MiB"));
    std::fs::copy(&source, dir.join(FOLDER).join("4b.png")).unwrap();
    let (icons, problems) = read(&dir, &icons);
    assert_eq!(icons.len(), 4);
    assert!(problems.len() == 1 && problems[0].contains("4b.png") && problems[0].contains("64 MiB"), "{problems:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_icon_added_never_takes_the_place_of_one_there() {
    let dir = with("icons-add", &[("Deploy.svg", svg())]);
    let source = dir.join("Deploy.svg");
    std::fs::write(&source, svg()).unwrap();
    assert_eq!(add(&dir, &source, &[]).unwrap(), "Deploy.svg", "the same picture is used as it is");
    let other = [svg(), b"\n"].concat();
    std::fs::write(&source, &other).unwrap();
    assert_eq!(add(&dir, &source, &[]).unwrap(), "Deploy-2.svg");
    assert_eq!(std::fs::read(dir.join(FOLDER).join("Deploy.svg")).unwrap(), svg());
    assert_eq!(std::fs::read(dir.join(FOLDER).join("Deploy-2.svg")).unwrap(), other);
    // A link to nothing has its name too.
    std::os::unix::fs::symlink("gone", dir.join(FOLDER).join("Deploy-3.svg")).unwrap();
    std::fs::write(&source, [svg(), b"\n\n"].concat()).unwrap();
    assert_eq!(add(&dir, &source, &[]).unwrap(), "Deploy-4.svg");
    let mut names: Vec<_> = std::fs::read_dir(dir.join(FOLDER)).unwrap().map(|e| e.unwrap().file_name()).collect();
    names.sort();
    assert_eq!(names, ["Deploy-2.svg", "Deploy-3.svg", "Deploy-4.svg", "Deploy.svg"], "nothing of the copying is left");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn where_nothing_can_be_linked_a_new_file_is_written_and_never_over_one() {
    let dir = with("icons-no-links", &[("there.svg", b"mine")]);
    let folder = dir.join(FOLDER);
    // A link from a file that isn't there fails, as every link does on a
    // disk without them.
    let nothing = folder.join("gone");
    link_or_write(&nothing, &folder.join("new.svg"), svg()).unwrap();
    assert_eq!(std::fs::read(folder.join("new.svg")).unwrap(), svg());
    let taken = link_or_write(&nothing, &folder.join("there.svg"), svg()).unwrap_err();
    assert_eq!(taken.kind(), ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(folder.join("there.svg")).unwrap(), b"mine");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_isnt_a_picture_is_refused_without_waiting_and_nothing_is_copied() {
    let dir = with("icons-refused", &[]);
    let source = |name: &str| dir.join(name);
    std::fs::write(source("a.jpg"), b"x").unwrap();
    std::fs::write(source("broken.svg"), b"<svg").unwrap();
    std::fs::create_dir(source("folder.svg")).unwrap();
    let fifo = std::ffi::CString::new(source("fifo.svg").as_os_str().as_encoded_bytes()).unwrap();
    // SAFETY: a NUL-terminated path of our own.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    for (name, why) in
        [("a.jpg", "SVG or PNG"), ("folder.svg", "regular"), ("fifo.svg", "regular"), ("gone.svg", "isn't there")]
    {
        let refused = add(&dir, &source(name), &[]).unwrap_err();
        assert!(refused.contains(why), "{name}: {refused}");
    }
    assert!(add(&dir, &source("broken.svg"), &[]).is_err());
    assert_eq!(std::fs::read_dir(dir.join(FOLDER)).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn uppercase_extensions_dropped_by_hand_load_cleanly() {
    let dir = with("icons-upper", &[("Deploy.SVG", svg()), ("Badge.PNG", bundled("codex.png").unwrap())]);
    let (icons, problems) = read(&dir, &[]);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(icons.iter().map(|i| i.file.as_str()).collect::<Vec<_>>(), ["Badge.PNG", "Deploy.SVG"]);
    let _ = std::fs::remove_dir_all(&dir);
}
