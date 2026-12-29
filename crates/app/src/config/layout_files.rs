//! Open pictures under the layout folder. The handle is checked before
//! reading, and the bound still holds if the file grows while being read.
use crate::model::layouts::Folder;
use crate::model::look::path::valid;
use std::fs::File;
use std::io::Read;
use std::time::SystemTime;

pub(crate) const MAX_BYTES: u64 = 64 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stamp {
    len: u64,
    modified: SystemTime,
    id: (u64, u64),
}

pub(crate) enum ReadPicture {
    Unchanged,
    Bytes(Stamp, Vec<u8>),
}

pub(crate) fn read(folder: &Folder, path: &str, previous: Option<&Stamp>) -> Result<ReadPicture, Failure> {
    if !valid(path) {
        return Err(Failure::Missing);
    }
    let file = super::layouts::open_in(&folder.file, path).map_err(|_| Failure::Missing)?;
    let stamp = stamp_of(&file)?;
    if Some(&stamp) == previous {
        return Ok(ReadPicture::Unchanged);
    }
    let mut bytes = Vec::with_capacity(stamp.len as usize + 1);
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).map_err(|_| Failure::Missing)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(Failure::Large);
    }
    Ok(ReadPicture::Bytes(stamp, bytes))
}

fn stamp_of(file: &File) -> Result<Stamp, Failure> {
    let meta = file.metadata().map_err(|_| Failure::Missing)?;
    if !meta.is_file() {
        return Err(Failure::Missing);
    }
    if meta.len() > MAX_BYTES {
        return Err(Failure::Large);
    }
    Ok(Stamp {
        len: meta.len(),
        modified: meta.modified().map_err(|_| Failure::Missing)?,
        id: identity(file).map_err(|_| Failure::Missing)?,
    })
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub(crate) enum Failure {
    Missing,
    Large,
}

#[cfg(unix)]
pub(super) fn identity(file: &File) -> std::io::Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let metadata = file.metadata()?;
    Ok((metadata.dev(), metadata.ino()))
}
#[cfg(windows)]
pub(super) fn identity(file: &File) -> std::io::Result<(u64, u64)> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle};
    let mut stat = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the file owns this handle and stat is writable for the call.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut stat) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok((u64::from(stat.dwVolumeSerialNumber), u64::from(stat.nFileIndexHigh) << 32 | u64::from(stat.nFileIndexLow)))
}

/// Watch through the opened handle too, including the last existing parent
/// when a picture is missing. The file itself matters on macOS for in-place edits.
#[cfg(unix)]
pub(super) fn watch(found: &crate::model::layouts::Found, mut add: impl FnMut(File)) {
    for file in &found.files {
        let Some(folder) = &file.folder else { continue };
        let Ok(layout) = &file.says else { continue };
        let Some(look) = &layout.look else { continue };
        let mut seen = std::collections::HashSet::new();
        for path in look.dark.images().chain(look.light.images()) {
            let paths = path.match_indices('/').map(|(at, _)| &path[..at]);
            for part in paths.chain(cfg!(target_os = "macos").then_some(path)) {
                if seen.insert(part)
                    && let Ok(file) = super::layouts::open_in(&folder.file, part)
                {
                    add(file)
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) fn test_folder() -> Folder {
    super::layouts::folder(&std::env::temp_dir()).unwrap()
}
#[cfg(all(test, unix))]
mod tests;
