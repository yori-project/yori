//! Opening a layout's file on Windows.

use crate::model::layouts::Wrong;
use std::fs::File;
use std::io::ErrorKind;
use std::os::windows::ffi::OsStringExt as _;
use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::os::windows::io::AsRawHandle as _;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, GetFinalPathNameByHandleW,
};

/// The longest path Windows has, in UTF-16 units.
const LONGEST_PATH: usize = 32_768;

/// The file in the layout's `folder`, which may itself be a link: never
/// through a link, and refused where the folder was changed for another
/// meanwhile.
pub(in crate::config) fn open_in(folder: &Path, path: &str) -> Result<File, Wrong> {
    let wrong = |e: std::io::Error| match e.kind() {
        ErrorKind::NotFound => Wrong::gone(),
        _ => Wrong::cant_read(e),
    };
    let folder = std::fs::canonicalize(folder).map_err(wrong)?;
    // Verbatim Windows paths do not treat forward slashes as separators.
    let expected = path.split('/').fold(folder, |parent, part| parent.join(part));
    // A link itself is opened, not what it leads to.
    let mut options = std::fs::OpenOptions::new();
    let file = options.read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(&expected).map_err(wrong)?;
    if file.metadata().map_err(wrong)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(Wrong::link());
    }
    if path_of(&file).map_err(wrong)? != expected {
        return Err(Wrong::link());
    }
    Ok(file)
}

/// Where the opened `file` is, every link followed, as
/// [`std::fs::canonicalize`] writes a path.
fn path_of(file: &File) -> std::io::Result<PathBuf> {
    let mut path = vec![0u16; LONGEST_PATH];
    // SAFETY: a valid handle, and room for as many units as is said. Flags of
    // 0 ask for the usual form of the path.
    let len = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), path.as_mut_ptr(), path.len() as u32, 0) };
    if len == 0 || len as usize > path.len() {
        return Err(std::io::Error::last_os_error());
    }
    Ok(std::ffi::OsString::from_wide(&path[..len as usize]).into())
}
