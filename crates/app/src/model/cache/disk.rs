//! The cache's files: the folder they are in, reading them at launch, and
//! writing and removing one machine's.

use super::super::machines::MachineId;
use super::{Cached, MAX_BYTES, MAX_MACHINES, VERSION};
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// The folder the cache is in.
pub fn folder(app_home: &Path) -> PathBuf {
    app_home.join("machines")
}

/// Every machine kept in `dir` that this version reads, the most recently
/// answered first, at most [`MAX_MACHINES`]. A file too big, damaged or of
/// another format is left alone and not shown.
pub fn load(dir: &Path) -> Vec<Cached> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let modified = meta.modified().ok()?;
            (meta.is_file() && meta.len() <= MAX_BYTES as u64).then(|| (modified, e.path()))
        })
        .collect();
    files.sort_by_key(|a| std::cmp::Reverse(a.0));
    files
        .into_iter()
        .take(MAX_MACHINES)
        .filter_map(|(_, path)| {
            let cached: Cached = serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?;
            let named = path.file_stem().is_some_and(|s| s.to_string_lossy() == cached.machine);
            (cached.version == VERSION && named && cached.id().is_file_name()).then_some(cached)
        })
        .collect()
}

/// Write `cached` into `dir`, then drop the least recently written past
/// [`MAX_MACHINES`].
pub fn write(dir: &Path, cached: &Cached) -> std::io::Result<()> {
    if !cached.id().is_file_name() {
        return Err(std::io::Error::other(format!("{} isn't a machine's key", cached.machine)));
    }
    make_private_folder(dir)?;
    write_file(dir, cached)?;
    drop_oldest(dir)
}

/// Make `dir`, private to this user.
fn make_private_folder(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Write `cached`'s file into `dir` atomically (a new file renamed over
/// the old), private to this user.
fn write_file(dir: &Path, cached: &Cached) -> std::io::Result<()> {
    let path = dir.join(format!("{}.json", cached.machine));
    let tmp = dir.join(format!("{}.json.new", cached.machine));
    {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        file.write_all(&cached.encode())?;
        file.sync_all()?;
    }
    std::fs::rename(&tmp, &path)
}

/// Remove the least recently written files of `dir` past [`MAX_MACHINES`].
fn drop_oldest(dir: &Path) -> std::io::Result<()> {
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    files.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (_, old) in files.into_iter().skip(MAX_MACHINES) {
        let _ = std::fs::remove_file(old);
    }
    Ok(())
}

/// Remove machine `machine`'s file from `dir` (it was forgotten): nothing of it
/// is shown at the next launch. One not there is nothing to do.
pub fn forget(dir: &Path, machine: &MachineId) -> std::io::Result<()> {
    if !machine.is_file_name() {
        return Ok(());
    }
    match std::fs::remove_file(dir.join(format!("{}.json", machine.as_str()))) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
