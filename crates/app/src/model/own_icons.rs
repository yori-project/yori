//! Marks of the person's own: an SVG or PNG at `<config>/icons/<catalog
//! id>.svg` or `<config>/icons/<catalog id>.png` (`YORI_CONFIG_HOME`, say
//! `~/.config/yori/icons/claude-code.svg`) is drawn in place of that
//! program's mark everywhere a mark is, within exactly the bounds a bundled
//! mark has (`model::icon`). Nothing is fetched: the app only reads what's
//! there, when it starts and again when the window gains focus, so a mark
//! can be swapped without a build. One that breaks the bounds isn't drawn,
//! and the catalog's problems say why; the program keeps its mark.

use super::catalog::{Catalog, Entry, Problem};
use crate::language::messages::config;
use crate::language::{Said, Theirs};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The folder's name under the config folder.
pub const FOLDER: &str = "icons";

/// The person's own marks, and the catalog as it was before them.
#[derive(Debug, Clone, Default)]
pub struct OwnIcons {
    /// The folder they're read from (`None`: none read, as in tests).
    folder: Option<PathBuf>,
    /// The catalog's entries before any own mark: what an entry goes back
    /// to when its file is removed.
    base: Option<Vec<Entry>>,
    /// The files read last time, by catalog id, as `(ext, content hash)`.
    read: HashMap<String, (&'static str, u64)>,
}

impl OwnIcons {
    /// Own marks read from `folder`.
    pub fn new(folder: PathBuf) -> OwnIcons {
        OwnIcons { folder: Some(folder), base: None, read: HashMap::new() }
    }

    /// Read the folder again and draw what's there over `catalog`: whether
    /// anything changed, and what's wrong with a file, if anything.
    pub fn apply(&mut self, catalog: &mut Catalog) -> (bool, Vec<Said>) {
        let Some(folder) = self.folder.clone() else { return (false, Vec::new()) };
        let base = self.base.get_or_insert_with(|| catalog.entries().to_vec()).clone();
        let files = read_folder(&folder, &base);
        let hashes: HashMap<String, (&'static str, u64)> =
            files.iter().map(|(id, ext, bytes)| (id.clone(), (*ext, hash(bytes)))).collect();
        if hashes == self.read {
            return (false, Vec::new());
        }
        // Each own file under a name of its own, its extension and content's
        // hash in it, so a changed file is rasterised again (the atlas keys a
        // mark by its name).
        let names: HashMap<String, (&'static str, String)> =
            hashes.iter().map(|(id, (ext, h))| (id.clone(), (*ext, format!("own/{id}.{ext}@{h:016x}")))).collect();
        let entries: Vec<Entry> = base
            .into_iter()
            .map(|mut e| {
                if let Some((_, name)) = names.get(&e.id) {
                    e.icon = Some(name.clone());
                }
                e
            })
            .collect();
        let by_name: HashMap<&str, &[u8]> = files
            .iter()
            .filter_map(|(id, _, bytes)| names.get(id).map(|(_, n)| (n.as_str(), bytes.as_slice())))
            .collect();
        let (with, problems) =
            Catalog::with_icons(entries, |name| by_name.get(name).copied().or_else(|| super::icon::bundled(name)));
        *catalog = with;
        self.read = hashes;
        (true, problems.into_iter().filter_map(|problem| refused(problem, &folder, &names)).collect())
    }
}

/// What is said of one of `names` not drawn: by its own path in `folder`,
/// not the name it's drawn under.
fn refused(problem: Problem, folder: &Path, names: &HashMap<String, (&'static str, String)>) -> Option<Said> {
    let Problem::Icon { id, why, .. } = problem else { return None };
    let (ext, _) = names.get(&id)?;
    let path = folder.join(format!("{id}.{ext}"));
    Some(config::icon_not_drawn(Theirs::path(path.display().to_string()), Theirs::error(why)).into())
}

/// Each catalog entry's own file in `folder`, if it has one (`.svg` before
/// `.png`): at most its format's byte limit plus one, so one too big is
/// refused by the bounds rather than read whole.
fn read_folder(folder: &Path, entries: &[Entry]) -> Vec<(String, &'static str, Vec<u8>)> {
    let mut out = Vec::new();
    for e in entries {
        for (ext, limit) in [("svg", super::icon::MAX_BYTES), ("png", super::icon::MAX_PNG_BYTES)] {
            let path = folder.join(format!("{}.{ext}", e.id));
            let Ok(file) = std::fs::File::open(&path) else { continue };
            let mut bytes = Vec::new();
            if file.take(limit as u64 + 1).read_to_end(&mut bytes).is_ok() {
                out.push((e.id.clone(), ext, bytes));
                break;
            }
        }
    }
    out
}

/// FNV-1a: a file's content, told apart from its last version.
pub(crate) fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("yori-own-icons-{}-{}", std::process::id(), rand_suffix()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn rand_suffix() -> u64 {
        hash(format!("{:?}", std::time::SystemTime::now()).as_bytes())
    }

    #[test]
    fn a_file_named_by_its_id_is_drawn_and_swapped_and_one_out_of_bounds_isnt() {
        let dir = folder();
        let mut catalog = Catalog::shipped();
        let id = catalog.agents().next().unwrap().id.clone();
        let before = catalog.get(&id).unwrap().mark.icon.as_ref().map(|s| s.name().to_string());
        let mut own = OwnIcons::new(dir.clone());
        assert_eq!(own.apply(&mut catalog), (false, Vec::new()));
        // SVG within the bounds: drawn in its place.
        let yori = super::super::icon::bundled("yori.svg").unwrap();
        std::fs::write(dir.join(format!("{id}.svg")), yori).unwrap();
        let (changed, problems) = own.apply(&mut catalog);
        assert!(changed && problems.is_empty(), "{problems:?}");
        let name = catalog.get(&id).unwrap().mark.icon.as_ref().unwrap().name().to_string();
        assert!(name.starts_with(&format!("own/{id}.svg@")), "{name}");
        assert!(!own.apply(&mut catalog).0);
        // Out of the bounds (inline CSS filter): not drawn, said why, its mark kept.
        let broken = String::from_utf8_lossy(yori).replacen("<path", "<path filter=\"blur(2)\"", 1);
        std::fs::write(dir.join(format!("{id}.svg")), broken.as_bytes()).unwrap();
        let (changed, problems) = own.apply(&mut catalog);
        assert!(changed);
        assert_eq!(problems.len(), 1, "{problems:?}");
        let why = problems[0].in_english();
        let path = dir.join(format!("{id}.svg"));
        assert!(why.starts_with(&format!("your icon {} isn't drawn: ", path.display())), "{why}");
        assert!(why.contains("filter"), "{why}");
        assert_eq!(catalog.get(&id).unwrap().mark.icon.as_ref().map(|s| s.name().to_string()), before);
        std::fs::remove_file(dir.join(format!("{id}.svg"))).unwrap();
        // PNG within the bounds: drawn in its place too.
        let png = super::super::icon::bundled("antigravity.png").unwrap();
        std::fs::write(dir.join(format!("{id}.png")), png).unwrap();
        let (changed, problems) = own.apply(&mut catalog);
        assert!(changed && problems.is_empty(), "{problems:?}");
        let name = catalog.get(&id).unwrap().mark.icon.as_ref().unwrap().name().to_string();
        assert!(name.starts_with(&format!("own/{id}.png@")), "{name}");
        // Removed: back to what it was.
        std::fs::remove_file(dir.join(format!("{id}.png"))).unwrap();
        assert!(own.apply(&mut catalog).0);
        assert_eq!(catalog.get(&id).unwrap().mark.icon.as_ref().map(|s| s.name().to_string()), before);
        let _ = std::fs::remove_dir_all(dir);
    }
}
