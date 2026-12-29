//! Open pictures under the layout folder. The handle is checked before
//! reading, and the bound still holds if the file grows while being read.
use crate::model::look::path::valid;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::time::SystemTime;

pub(crate) const MAX_BYTES: u64 = 64 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stamp {
    len: u64,
    modified: SystemTime,
    id: u64,
}

pub(crate) enum ReadPicture {
    Unchanged,
    Bytes(Stamp, Vec<u8>),
}

pub(crate) fn read(folder: &Path, path: &str, previous: Option<&Stamp>) -> Result<ReadPicture, Failure> {
    if !valid(path) {
        return Err(Failure::Missing);
    }
    let file = super::layouts::open_in(folder, path).map_err(|_| Failure::Missing)?;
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
    Ok(Stamp { len: meta.len(), modified: meta.modified().map_err(|_| Failure::Missing)?, id: identity(file, &meta)? })
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub(crate) enum Failure {
    Missing,
    Large,
}

#[cfg(unix)]
fn identity(_: &File, metadata: &std::fs::Metadata) -> Result<u64, Failure> {
    use std::os::unix::fs::MetadataExt;
    Ok(metadata.ino())
}
#[cfg(windows)]
fn identity(file: &File, _: &std::fs::Metadata) -> Result<u64, Failure> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle};
    let mut stat = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the file owns this handle and stat is writable for the call.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut stat) } == 0 {
        return Err(Failure::Missing);
    }
    Ok(u64::from(stat.nFileIndexHigh) << 32 | u64::from(stat.nFileIndexLow))
}

/// Watch through the opened handle too, including the last existing parent
/// when a picture is missing. The file itself matters on macOS for in-place edits.
#[cfg(unix)]
pub(super) fn watch(config: &Path, found: &crate::model::layouts::Found, mut add: impl FnMut(File)) {
    for file in &found.files {
        let Some(name) = found.named(&file.name) else { continue };
        let Ok(layout) = &file.says else { continue };
        let Some(look) = &layout.look else { continue };
        let folder = config.join(super::layouts::FOLDER).join(name);
        let mut seen = std::collections::HashSet::new();
        for path in look.dark.images().chain(look.light.images()) {
            let paths = path.match_indices('/').map(|(at, _)| &path[..at]);
            for part in paths.chain(cfg!(target_os = "macos").then_some(path)) {
                if seen.insert(part)
                    && let Ok(file) = super::layouts::open_in(&folder, part)
                {
                    add(file)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
