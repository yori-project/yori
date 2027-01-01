//! Follow a link to the layout itself. Beneath it each native open names
//! exactly one child of a directory handle we have already checked.
use crate::model::layouts::Wrong;
use std::fs::File;
use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _};
use std::path::Path;
use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows_sys::Wdk::Storage::FileSystem::{FILE_OPEN_REPARSE_POINT, FILE_SYNCHRONOUS_IO_NONALERT, NtOpenFile};
use windows_sys::Win32::Foundation::{OBJ_CASE_INSENSITIVE, RtlNtStatusToDosError, UNICODE_STRING};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_GENERIC_READ, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE,
};
use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;

pub(super) fn open_folder(path: &Path) -> Result<File, Wrong> {
    let file = File::options().read(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(path).map_err(wrong)?;
    if !file.metadata().map_err(wrong)?.is_dir() {
        return Err(Wrong::not_a_file());
    }
    Ok(file)
}

pub(in crate::config) fn open_in(folder: &File, path: &str) -> Result<File, Wrong> {
    let mut parent = folder.try_clone().map_err(wrong)?;
    for part in path.split('/') {
        parent = child(&parent, part)?;
        if parent.metadata().map_err(wrong)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(Wrong::link());
        }
    }
    Ok(parent)
}

fn child(parent: &File, part: &str) -> Result<File, Wrong> {
    let mut units: Vec<_> = part.encode_utf16().collect();
    let length = u16::try_from(std::mem::size_of_val(units.as_slice())).map_err(Wrong::cant_read)?;
    let name = UNICODE_STRING { Length: length, MaximumLength: length, Buffer: units.as_mut_ptr() };
    let attributes = OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: parent.as_raw_handle(),
        ObjectName: &name,
        Attributes: OBJ_CASE_INSENSITIVE,
        ..Default::default()
    };
    let mut result = std::ptr::null_mut();
    let mut status = IO_STATUS_BLOCK::default();
    // SAFETY: name and parent live through this synchronous call. Both
    // output pointers are writable. No remaining path can be reparsed.
    let code = unsafe {
        NtOpenFile(
            &mut result,
            FILE_GENERIC_READ,
            &attributes,
            &mut status,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            FILE_OPEN_REPARSE_POINT | FILE_SYNCHRONOUS_IO_NONALERT,
        )
    };
    if code < 0 {
        // SAFETY: converts a returned NTSTATUS to the corresponding OS error.
        let error = unsafe { RtlNtStatusToDosError(code) };
        return Err(wrong(std::io::Error::from_raw_os_error(error as i32)));
    }
    // SAFETY: a successful open transferred ownership of a new handle.
    Ok(unsafe { File::from_raw_handle(result) })
}

fn wrong(e: std::io::Error) -> Wrong {
    match e.kind() {
        std::io::ErrorKind::NotFound => Wrong::gone(),
        _ => Wrong::cant_read(e),
    }
}

#[test]
fn intermediate_junctions_and_symlinks_open_only_the_reparse_point() {
    let root = std::env::temp_dir().join(format!("layout-reparse-{}", std::process::id()));
    let target = root.join("target");
    std::fs::create_dir_all(&target).unwrap();
    let folder = open_folder(&root).unwrap();
    // Deny any second open of the target. Following the link would get a
    // sharing violation instead of a handle to the reparse point.
    let junction = root.join("junction");
    assert!(
        std::process::Command::new("cmd.exe")
            .current_dir(&root)
            .args(["/c", "mklink", "/J", "junction", "target"])
            .status()
            .unwrap()
            .success()
    );
    std::os::windows::fs::symlink_dir(&target, root.join("link")).unwrap();
    let denied =
        File::options().read(true).share_mode(0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(&target).unwrap();
    for path in ["link", "junction"] {
        let point = child(&folder, path).unwrap();
        assert_ne!(point.metadata().unwrap().file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT, 0);
        assert_eq!(open_in(&folder, &format!("{path}/picture")).unwrap_err().kind, "link");
    }
    drop(denied);
    drop(folder);
    std::fs::remove_dir(junction).unwrap();
    std::fs::remove_dir_all(root).unwrap();
}
