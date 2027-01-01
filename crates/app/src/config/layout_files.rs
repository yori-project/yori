//! Open pictures and fonts under the layout folder. The handle is checked before
//! reading, and the bound still holds if the file grows while being read.
use crate::model::layouts::Folder;
use crate::model::look::path::valid;
use std::fs::File;
use std::io::Read;
use std::time::SystemTime;

pub(crate) const FONT_LIMIT: u64 = 32 << 20;
pub(crate) const FONT_TOTAL: u64 = 64 << 20;
pub(crate) const MAX_BYTES: u64 = 64 << 20;

pub(crate) enum FontKind {
    Supported,
    Web,
    Other,
}

pub(crate) fn font_kind(path: &str) -> FontKind {
    let ext = path.rsplit_once('.').map_or("", |(_, ext)| ext).to_ascii_lowercase();
    match ext.as_str() {
        "ttf" | "otf" | "ttc" => FontKind::Supported,
        "woff" | "woff2" => FontKind::Web,
        _ => FontKind::Other,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stamp {
    pub(crate) len: u64,
    modified: SystemTime,
    id: (u64, u64),
}

pub(crate) enum ReadPicture {
    Unchanged,
    Bytes(Stamp, Vec<u8>),
}

pub(crate) fn read(folder: &Folder, path: &str, previous: Option<&Stamp>) -> Result<ReadPicture, Failure> {
    bounded(folder, path, previous, MAX_BYTES)
}

pub(crate) fn bounded(
    folder: &Folder,
    path: &str,
    previous: Option<&Stamp>,
    limit: u64,
) -> Result<ReadPicture, Failure> {
    if !valid(path) {
        return Err(Failure::Missing);
    }
    let Folder::Local { file, .. } = folder else {
        return bundled_asset(path, previous, limit);
    };
    let file = super::layouts::open_in(file, path).map_err(|_| Failure::Missing)?;
    let stamp = stamp_of(&file, limit)?;
    if Some(&stamp) == previous {
        return Ok(ReadPicture::Unchanged);
    }
    let mut bytes = Vec::with_capacity(stamp.len as usize + 1);
    file.take(limit + 1).read_to_end(&mut bytes).map_err(|_| Failure::Missing)?;
    if bytes.len() as u64 > limit {
        return Err(Failure::Large);
    }
    if stamp.len != bytes.len() as u64 {
        return Err(Failure::Missing);
    }
    Ok(ReadPicture::Bytes(stamp, bytes))
}

fn bundled_asset(path: &str, previous: Option<&Stamp>, limit: u64) -> Result<ReadPicture, Failure> {
    let bytes = crate::model::layouts::scene::asset(path).ok_or(Failure::Missing)?;
    let len = bytes.len() as u64;
    if len > limit {
        return Err(Failure::Large);
    }
    if previous.is_some() {
        return Ok(ReadPicture::Unchanged);
    }
    let stamp = Stamp { len, modified: SystemTime::UNIX_EPOCH, id: (0, 0) };
    Ok(ReadPicture::Bytes(stamp, bytes.to_vec()))
}

fn stamp_of(file: &File, limit: u64) -> Result<Stamp, Failure> {
    let meta = file.metadata().map_err(|_| Failure::Missing)?;
    if !meta.is_file() {
        return Err(Failure::Missing);
    }
    if meta.len() > limit {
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
pub(super) fn watch_assets(found: &crate::model::layouts::Found, mut add: impl FnMut(File)) {
    for file in &found.files {
        let Some(Folder::Local { file: folder, .. }) = &file.folder else { continue };
        let Ok(layout) = &file.says else { continue };
        let mut seen = std::collections::HashSet::new();
        for path in layout.images.iter().chain(&layout.font_files).map(String::as_str) {
            let paths = path.match_indices('/').map(|(at, _)| &path[..at]);
            for part in paths.chain(cfg!(target_os = "macos").then_some(path)) {
                if seen.insert(part)
                    && let Ok(file) = super::layouts::open_in(folder, part)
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
