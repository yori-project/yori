//! The fonts fetched before, in the app's own folder.

use super::Offered;
use std::io::Read as _;
use std::path::{Path, PathBuf};

const FOLDER: &str = "fonts";

fn place(app_home: &Path, offered: &Offered) -> PathBuf {
    app_home.join(FOLDER).join(offered.file)
}

/// The font's bytes, if it was fetched before and is still whole.
pub fn kept(app_home: &Path, offered: &Offered) -> Option<Vec<u8>> {
    let file = std::fs::File::open(place(app_home, offered)).ok()?;
    let mut font = Vec::new();
    // A byte over is enough to tell another file.
    file.take(offered.bytes + 1).read_to_end(&mut font).ok()?;
    offered.is(&font).then_some(font)
}

/// Keep `font`, just fetched, for the next launch.
pub fn keep(app_home: &Path, offered: &Offered, font: &[u8]) -> std::io::Result<()> {
    crate::config::write_atomic(&place(app_home, offered), font, crate::config::NewFile::Usual)
}
