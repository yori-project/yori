use super::super::{
    portable::{self, samples},
    storage::Directory,
};
use super::*;
use crate::panel::package::Source;
use serde_json::json;
use std::{fs, os::unix::fs::symlink};

const MODULE: &[u8] = b"\0asm\x01\0\0\0";
const CHILD: &str = "panel::runtime::fixture::tests::install_in_a_child";

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("panel-{name}-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    dir
}

#[test]
#[ignore = "run by installing_reads_only_bounded_regular_files"]
fn install_in_a_child() {
    let mut release = samples::release("v1.0.0");
    release["digest"] = json!(signed::hash(MODULE));
    let package = Package::verified(&samples::seal(&release, 47), Source::Fixture, None).unwrap();
    let root = scratch("install");
    let dir = Directory::lock(root.join("store")).unwrap();
    let installed = portable::install(&dir, &package);
    let module = portable::module(&dir, &package);
    drop(dir);
    fs::remove_dir_all(root).unwrap();
    assert_eq!(installed, Ok(()));
    module.unwrap();
}

#[test]
fn installing_reads_only_bounded_regular_files() {
    let dir = scratch("assets");
    let names = ["panel-v4.wasm".to_owned(), signed::hash(MODULE)];
    let outside = dir.join("outside");
    fs::write(&outside, MODULE).unwrap();
    let mut large = MODULE.to_vec();
    large.resize(MAX_LINE + 1, 0);
    type Place<'a> = &'a dyn Fn(&Path);
    let cases: [(&str, Place, bool); 6] = [
        ("regular", &|path| fs::write(path, MODULE).unwrap(), true),
        ("link", &|path| symlink(&outside, path).unwrap(), false),
        ("folder", &|path| fs::create_dir(path).unwrap(), false),
        ("pipe", &pipe, false),
        ("large", &|path| fs::write(path, &large).unwrap(), false),
        ("changed", &|path| fs::write(path, b"\0asm\x01\0\0\0x").unwrap(), false),
    ];
    for (kind, place, accepted) in cases {
        let folder = dir.join(kind);
        fs::create_dir(&folder).unwrap();
        names.iter().for_each(|name| place(&folder.join(name)));
        let (installed, said) = samples::run_alone(CHILD, Some(&folder), &dir);
        assert_eq!(installed, accepted, "{kind}: {said}");
    }
    fs::remove_dir_all(dir).unwrap();
}

fn pipe(path: &Path) {
    use std::os::unix::ffi::OsStrExt;
    let name = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
    // SAFETY: a valid path that outlives the call.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
}
