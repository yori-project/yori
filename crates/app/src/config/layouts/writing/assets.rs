//! Pin the source and every destination directory. Keep ownership of
//! published entries until the JSON or the complete new directory commits.
use super::{FILE, Folder, Stage, stage};
use crate::config::layout_files::{self, FONT_LIMIT, FONT_TOTAL, MAX_BYTES, ReadPicture};
use crate::model::layouts::{Folder as Source, Layout, scene};
use std::io::{self, ErrorKind, Read};

#[derive(Default)]
pub(super) struct Pending {
    root: Option<Stage>,
    folders: Vec<Stage>,
    files: Vec<(Stage, String)>,
}

impl Pending {
    pub(super) fn is_new(&self) -> bool {
        self.root.is_some()
    }

    pub(super) fn destination(&mut self, parent: &Folder, name: &str) -> io::Result<Folder> {
        match parent.existing(name) {
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            other => return other,
        }
        let temporary = crate::config::files::temporary_name()?;
        let root = directory(parent, &temporary)?;
        let dir = Folder(root.file.try_clone()?);
        self.root = Some(root);
        Ok(dir)
    }

    pub(super) fn prepare(&mut self, dir: &Folder, source: Option<&Source>, layout: &Layout) -> io::Result<()> {
        self.fonts(dir, source, layout)?;
        for path in layout.images.difference(&layout.font_files) {
            self.asset(dir, path, &read(source, path, MAX_BYTES)?)?;
        }
        if scene::FONTS.iter().any(|p| layout.font_files.contains(*p)) {
            let licence = "fonts/IBMPlexMono-OFL.txt";
            self.asset(dir, licence, &read(source, licence, MAX_BYTES)?)?;
        }
        Ok(())
    }

    fn fonts(&mut self, dir: &Folder, source: Option<&Source>, layout: &Layout) -> io::Result<()> {
        let mut left = FONT_TOTAL;
        for path in &layout.font_files {
            if !matches!(layout_files::font_kind(path), layout_files::FontKind::Supported) {
                return Err(ErrorKind::InvalidInput.into());
            }
            let bytes = read(source, path, left.min(FONT_LIMIT))?;
            left = left.checked_sub(bytes.len() as u64).ok_or(ErrorKind::InvalidData)?;
            self.asset(dir, path, &bytes)?;
        }
        Ok(())
    }

    fn asset(&mut self, dir: &Folder, path: &str, bytes: &[u8]) -> io::Result<()> {
        let mut parts = path.split('/');
        let name = parts.next_back().expect("a validated path has a final component");
        if path.eq_ignore_ascii_case(FILE) {
            return Err(ErrorKind::InvalidInput.into());
        }
        let mut folder = Folder(dir.0.try_clone()?);
        for part in parts {
            folder = self.child(&folder, part)?;
        }
        match folder.read(name) {
            Ok(old) => same_asset(old, bytes)?,
            Err(e) if e.kind() == ErrorKind::NotFound => self.files.push((stage(&folder, bytes)?, name.into())),
            Err(e) => return Err(e),
        }
        Ok(())
    }

    fn child(&mut self, parent: &Folder, name: &str) -> io::Result<Folder> {
        match parent.existing(name) {
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            other => return other,
        }
        let child = directory(parent, name)?;
        let folder = Folder(child.file.try_clone()?);
        self.folders.push(child);
        Ok(folder)
    }

    pub(super) fn publish_assets(&mut self) -> io::Result<()> {
        for (temp, name) in &mut self.files {
            temp.publish(name)?;
        }
        Ok(())
    }

    pub(super) fn create(&mut self, temp: Stage, name: &str) -> io::Result<()> {
        self.files.push((temp, FILE.into()));
        self.publish_assets()?;
        if let Some(root) = &mut self.root {
            root.publish(name)?;
        }
        Ok(())
    }

    pub(super) fn commit(mut self) {
        for stage in self.files.iter_mut().map(|(s, _)| s).chain(&mut self.folders).chain(&mut self.root) {
            stage.cleanup = false;
        }
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.files.clear();
        while self.folders.pop().is_some() {}
    }
}

fn directory(parent: &Folder, name: &str) -> io::Result<Stage> {
    let folder = Folder(parent.0.try_clone()?);
    let file = folder.exclusive(name)?;
    Ok(Stage { file, folder, name: name.into(), cleanup: true })
}

fn read(source: Option<&Source>, path: &str, limit: u64) -> io::Result<Vec<u8>> {
    let source = source.ok_or(ErrorKind::NotFound)?;
    match layout_files::bounded(source, path, None, limit) {
        Ok(ReadPicture::Bytes(_, bytes)) => Ok(bytes),
        Ok(ReadPicture::Unchanged) => unreachable!("no previous stamp"),
        Err(why) => Err(io::Error::new(ErrorKind::InvalidData, format!("{path}: {why:?}"))),
    }
}

fn same_asset(old: std::fs::File, bytes: &[u8]) -> io::Result<()> {
    if !old.metadata()?.is_file() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut existing = Vec::new();
    old.take(bytes.len() as u64 + 1).read_to_end(&mut existing)?;
    if existing != bytes {
        return Err(ErrorKind::AlreadyExists.into());
    }
    Ok(())
}
