//! A viewer whose file was renamed or moved while it is open: it goes on
//! showing the file, called what it is called now.

use super::super::highlight;
use super::doc::too_big_to_highlight;
use super::preview::Preview;
use super::{HIGHLIGHT_MAX, Shown, Viewer, ViewerMode};
use std::path::PathBuf;

/// What was asked of the file by the name it had before: its answer says
/// that name again, and is not taken for the file's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct AskedByOldName {
    pub(crate) read: bool,
    pub(crate) save: bool,
}

impl Viewer {
    /// The file is `path` now, `file` as its machine resolves it: with
    /// another extension, it is coloured and previewed as that kind.
    pub(crate) fn rename(&mut self, path: String, file: PathBuf) {
        self.by_old_name = AskedByOldName { read: self.reading, save: self.saving };
        self.path = path;
        self.file = Some(file);
        self.follow_extension();
    }

    fn follow_extension(&mut self) {
        let Some(file) = self.file.clone() else { return };
        let Shown::Doc(doc) = &mut self.shown else { return };
        if doc.binary {
            return;
        }
        let language = highlight::language_of(&file);
        let too_big = doc.size > HIGHLIGHT_MAX;
        let another = language.map(|l| l.name()) != doc.language;
        if another {
            doc.spans.clear();
            doc.language = None;
            doc.plain_why = (language.is_some() && too_big).then(too_big_to_highlight);
        }
        self.highlight_stale = (another || self.highlight_stale) && language.is_some() && !too_big;
        let preview = Preview::of(&file).filter(|_| !doc.cut);
        let kind = |preview: &Option<Preview>| preview.as_ref().map(std::mem::discriminant);
        if kind(&preview) != kind(&doc.preview) {
            doc.preview = preview;
            self.mode = ViewerMode::Source;
            self.preview_is_stale();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::doc::prepare;
    use super::*;
    use crate::model::machines::MachineId;
    use std::path::Path;
    use yori_client::files::test_stamp;

    fn opened(name: &str) -> Viewer {
        let mut v = Viewer::new(MachineId::new("local"), name.into(), None);
        let text = b"fn a() {}\n";
        let doc = prepare(Path::new(name), text, text.len() as u64, false, &Default::default());
        v.take_read(Path::new("/w").join(name), test_stamp(1), doc);
        v
    }

    #[test]
    fn a_save_by_the_old_name_doesnt_bring_it_back() {
        let mut v = opened("a.rs");
        v.saving = true;
        v.rename("/w/b.rs".into(), "/w/b.rs".into());
        v.take_saved("/w/a.rs".into(), test_stamp(3), 10, 0);
        assert_eq!(v.file.as_deref(), Some(Path::new("/w/b.rs")));
        // The next is by its new name, and says where that is.
        v.saving = true;
        v.take_saved("/real/b.rs".into(), test_stamp(4), 10, 0);
        assert_eq!(v.file.as_deref(), Some(Path::new("/real/b.rs")));
    }

    #[test]
    fn another_extension_is_coloured_and_previewed_as_its_kind() {
        let mut v = opened("a.rs");
        assert_eq!(v.doc().unwrap().language, Some("rust"));
        v.rename("/w/a.md".into(), "/w/a.md".into());
        assert!(v.has_preview_toggle() && v.highlight_stale && v.doc().unwrap().spans.is_empty());
        v.toggle_preview();
        assert!(v.next_preview().is_some());
        v.rename("/w/a.txt".into(), "/w/a.txt".into());
        assert!(!v.has_preview_toggle() && !v.highlight_stale);
    }
}
