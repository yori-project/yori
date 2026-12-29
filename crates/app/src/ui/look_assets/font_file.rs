//! One bounded batch per layout. The worker owns the blocking reads and
//! publishes all faces together, including failures.
use super::{GpuProxy, UserEvent, event_loop};
use crate::config::layout_files::{self, ReadPicture, Stamp};
use crate::language::{Said, Theirs, messages::layouts as says};
use crate::model::layouts::{Folder, shown_word};
use crate::ui::text::{self, Blob};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock, Weak};

const PER_FILE: u64 = 32 << 20;
const TOTAL: u64 = 64 << 20;

#[derive(Clone, Default)]
pub(in crate::ui) struct Batch {
    pub shipped: bool,
    pub files: HashMap<String, Arc<Vec<u8>>>,
    pub problems: Vec<Said>,
    pub families: HashMap<(String, u16), Vec<DeviceFace>>,
    stamps: HashMap<String, Stamp>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(in crate::ui) struct Request {
    pub folder: Folder,
    pub paths: Vec<String>,
    pub families: Vec<(String, u16)>,
    pub revision: u64,
}

pub(in crate::ui) type Answer = OnceLock<Arc<Batch>>;

#[derive(Default)]
pub(in crate::ui) struct Loader {
    jobs: HashMap<Request, Weak<Answer>>,
}

impl Loader {
    /// Windows showing the same revision share the read, and the bytes.
    /// A blocked filesystem must not leave an unbounded number of readers.
    pub fn start(&mut self, key: Request, previous: Option<Arc<Batch>>, proxy: GpuProxy) -> Option<Arc<Answer>> {
        self.jobs.retain(|_, job| job.strong_count() != 0);
        if let Some(job) = self.jobs.get(&key).and_then(Weak::upgrade) {
            return Some(job);
        }
        let active = self.jobs.values().filter_map(Weak::upgrade).filter(|a| a.get().is_none()).count();
        if active >= 2 {
            return None;
        }
        let answer = Arc::new(Answer::new());
        self.jobs.insert(key.clone(), Arc::downgrade(&answer));
        let worker = answer.clone();
        let wake = proxy.clone();
        let read = move || {
            let batch =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Batch::load(&key, previous.as_deref())))
                    .unwrap_or_else(|_| Batch::slow());
            let _ = worker.set(Arc::new(batch));
            event_loop::send(&wake, UserEvent::Picture);
        };
        if let Err(error) = std::thread::Builder::new().name("layout fonts".into()).spawn(read) {
            tracing::warn!(%error,"could not start the font reader");
            let _ = answer.set(Arc::new(Batch::slow()));
            event_loop::send(&proxy, UserEvent::Picture);
        }
        Some(answer)
    }
}

impl Batch {
    fn slow() -> Self {
        Self { problems: vec![says::font_slow().into()], ..Self::default() }
    }

    pub fn load(request: &Request, previous: Option<&Self>) -> Self {
        let mut batch = Self { shipped: matches!(request.folder, Folder::Scene), ..Self::default() };
        let mut left = TOTAL;
        for path in &request.paths {
            match batch.file(&request.folder, path, previous, left.min(PER_FILE)) {
                Ok(len) => left = left.checked_sub(len).expect("file checked against remaining budget"),
                Err(problem) => batch.problems.push(problem),
            }
        }
        if !request.families.is_empty() {
            let mut db = fontdb::Database::new();
            db.load_system_fonts();
            let mut files = HashMap::new();
            for (name, weight) in &request.families {
                let faces = text::query_mono(&db, name, *weight)
                    .and_then(|ids| ids.into_iter().map(|id| text::read_now(&db, id, &mut files)).collect());
                if let Some(faces) = faces {
                    batch.families.insert((name.clone(), *weight), faces);
                } else {
                    let problem = says::font_unavailable(Theirs::code(shown_word(name))).into();
                    if !batch.problems.contains(&problem) {
                        batch.problems.push(problem)
                    }
                }
            }
        }
        batch
    }

    fn file(&mut self, folder: &Folder, path: &str, previous: Option<&Self>, limit: u64) -> Result<u64, Said> {
        let name = || Theirs::path(shown_word(path));
        let ext = path.rsplit_once('.').map_or("", |(_, ext)| ext).to_ascii_lowercase();
        match ext.as_str() {
            "ttf" | "otf" | "ttc" => (),
            "woff" | "woff2" => return Err(says::font_web(name()).into()),
            _ => return Err(says::font_kind(name()).into()),
        }
        let stamp = previous.and_then(|b| b.stamps.get(path));
        let (stamp, bytes) = match layout_files::bounded(folder, path, stamp, limit) {
            Ok(ReadPicture::Bytes(s, b)) => (s, Arc::new(b)),
            Ok(ReadPicture::Unchanged) => {
                let old = previous.expect("an unchanged stamp came from the last batch");
                (old.stamps[path].clone(), old.files[path].clone())
            }
            Err(layout_files::Failure::Large) => return Err(says::font_large(name()).into()),
            Err(layout_files::Failure::Missing) => return Err(says::font_invalid(name()).into()),
        };
        let len = bytes.len() as u64;
        if len > limit {
            return Err(says::font_large(name()).into());
        }
        if len != stamp.len {
            return Err(says::font_invalid(name()).into());
        }
        self.stamps.insert(path.into(), stamp);
        self.files.insert(path.into(), bytes);
        Ok(len)
    }
}

type DeviceFace = (Blob, u32);

#[test]
fn cached_bytes_must_fit_remaining_allowance() {
    let path = crate::model::layouts::scene::FONTS[0];
    let mut old = Batch::default();
    let len = old.file(&Folder::Scene, path, None, PER_FILE).unwrap();
    old.files.insert(path.into(), Arc::new(vec![0; len as usize + 1]));
    let mut batch = Batch::default();
    assert!(batch.file(&Folder::Scene, path, Some(&old), len).is_err());
    assert!(batch.files.is_empty());
}
