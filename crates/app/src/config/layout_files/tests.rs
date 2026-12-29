use super::*;
use crate::config::tests::scratch;
use std::fs;

#[test]
fn thirty_portable_paths() {
    let cases: [(&str, bool); 30] = [
        ("sky.png", true),
        ("Images/SkY.PNG", true),
        ("春/山.png", true),
        ("a/b/c/d", true),
        ("a/b/c/d/e", false),
        ("a//b", false),
        ("a/", false),
        ("/tmp", false),
        ("", false),
        (".", false),
        ("..", false),
        ("a/../b", false),
        (".private/image", false),
        ("~/file", false),
        ("c:/picture", false),
        ("a\\file", false),
        ("a:stream", false),
        ("x\0y", false),
        ("a\u{202e}g", false),
        ("con.png", false),
        ("PrN", false),
        ("AUX/x", false),
        ("nul.txt", false),
        ("CoM1.png", false),
        ("Lpt9.txt", false),
        ("lpt²", false),
        ("con .png", false),
        ("image.", false),
        ("file ", false),
        ("console.png", true),
    ];
    for (path, expected) in cases {
        assert_eq!(valid(path), expected, "{path:?}");
    }
    assert!(valid(&"a".repeat(64)));
    assert!(!valid(&"a".repeat(65)));
}

#[test]
fn s251_files_are_bounded_and_only_unchanged_handles_are_reused() {
    let folder = scratch("layout-images");
    fs::create_dir(folder.join("Images")).unwrap();
    let path = "Images/SkY.PNG";
    fs::write(folder.join(path), b"sky").unwrap();
    let root = crate::config::layouts::folder(&folder).unwrap();
    let ReadPicture::Bytes(before, bytes) = read(&root, path, None).unwrap() else { panic!() };
    assert_eq!(bytes, b"sky");
    assert!(matches!(read(&root, path, Some(&before)), Ok(ReadPicture::Unchanged)));
    let large = File::create(folder.join(path)).unwrap();
    large.set_len(MAX_BYTES + 1).unwrap();
    assert!(matches!(read(&root, path, Some(&before)), Err(Failure::Large)));
    assert!(matches!(read(&root, "Images", None), Err(Failure::Missing)));
    drop(large);
    fs::remove_dir_all(folder).unwrap();
}

#[cfg(unix)]
#[test]
fn s251_a_link_at_either_step_and_a_pipe_are_never_read() {
    use crate::config::tests::{mkfifo, within};
    use std::os::unix::fs::symlink;
    let folder = scratch("picture-links");
    let real = folder.join("real");
    fs::create_dir(&real).unwrap();
    fs::write(real.join("sky"), b"sky").unwrap();
    symlink(&real, folder.join("link")).unwrap();
    symlink(real.join("sky"), real.join("file")).unwrap();
    mkfifo(&folder.join("pipe"));
    for path in ["link/sky", "real/file", "pipe"] {
        let here = crate::config::layouts::folder(&folder).unwrap();
        assert!(within(move || matches!(read(&here, path, None), Err(Failure::Missing))), "{path}");
    }
    fs::remove_dir_all(folder).unwrap();
}
