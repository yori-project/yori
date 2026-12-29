use super::*;
use crate::model::layouts::Folder;
use crate::model::look::fonts::{Faces, Source};
use crate::ui::look_assets::font_file::Batch;

const REGULAR: &str = "fonts/IBMPlexMono-Regular.ttf";

fn choice(path: &str) -> Faces {
    let mut faces = Faces::default();
    faces.terminal.source = Some(Source::File { regular: path.into(), styles: Default::default() });
    faces
}

fn install(fonts: &mut Fonts, bytes: Vec<u8>) -> (Set, Vec<crate::language::Said>) {
    let mut batch = Batch::default();
    batch.files.insert(REGULAR.into(), Arc::new(bytes));
    let mut problems = Vec::new();
    let set = fonts.install(&choice(REGULAR), &batch, 13., &mut problems);
    (set, problems)
}

fn regular() -> Vec<u8> {
    crate::model::layouts::scene::asset(REGULAR).unwrap().to_vec()
}

fn table(bytes: &[u8], tag: &[u8; 4]) -> usize {
    let entry = bytes[12..].as_chunks::<16>().0.iter().find(|entry| &entry[..4] == tag).unwrap();
    u32::from_be_bytes(entry[8..12].try_into().unwrap()) as usize
}

#[test]
fn hostile_font_rejected_before_use() {
    let mut bad_map = regular();
    let cmap = table(&bad_map, b"cmap");
    bad_map[cmap + 2..cmap + 4].fill(0);
    let mut absurd = regular();
    let head = table(&absurd, b"head");
    absurd[head + 18..head + 20].copy_from_slice(&1u16.to_be_bytes());
    for bytes in [bad_map, absurd, regular()[..200].to_vec(), regular()[..regular().len() - 1024].to_vec()] {
        let mut fonts = Fonts::bundled();
        let (set, problems) = install(&mut fonts, bytes);
        let own = fonts.mono(false, false);
        let _guard = fonts.enter(set.id);
        assert_eq!(fonts.mono(false, false), own);
        assert!(!problems.is_empty());
    }
}

#[test]
fn hostile_font_shaper_drops_after_panic_or_three_slow_runs() {
    for panic in [false, true] {
        let mut fonts = Fonts::bundled();
        let own = fonts.mono(false, false);
        let (set, problems) = install(&mut fonts, regular());
        assert!(problems.is_empty());
        let _guard = fonts.enter(set.id);
        let id = fonts.mono(false, false);
        assert_ne!(id, own);
        for _ in 0..if panic { 1 } else { 3 } {
            assert_eq!(fonts.mono(false, false), id);
            fonts.guarded(id, |_| {
                assert!(!panic);
                std::thread::sleep(std::time::Duration::from_millis(55));
                Some(())
            });
        }
        assert_eq!(fonts.mono(false, false), own);
        assert!(!fonts.failed_faces(set.id).is_empty());
    }
}

#[test]
fn hostile_font_outline_is_bounded_before_pixels() {
    let mut fonts = Fonts::bundled();
    let (set, _) = install(&mut fonts, regular());
    let _guard = fonts.enter(set.id);
    let id = fonts.mono(false, false);
    let glyph = fonts.loaded(id).font().charmap().map('W');
    assert!(fonts.rasterise(id, glyph, 1400.).is_none());
    assert!(fonts.bank.failed.contains(&id));
    assert!(!fonts.failed_faces(set.id).is_empty());
    assert_eq!(fonts.mono(false, false), fonts.mono[0]);
}

#[test]
fn folder_font_ignores_instructions() {
    let mut fonts = Fonts::bundled();
    let bytes = regular();
    let mut stripped = bytes.clone();
    for tag in [b"fpgm", b"prep", b"cvt "] {
        let entry = stripped[12..].as_chunks_mut::<16>().0.iter_mut().find(|e| &e[..4] == tag).unwrap();
        entry[12..].fill(0);
    }
    // The glyph's program is embedded in glyf, after its contour ends.
    let face = swash::FontRef::from_index(&bytes, 0).unwrap();
    let glyph = usize::from(face.charmap().map('m'));
    let loca = table(&bytes, b"loca");
    let word = |at| u16::from_be_bytes(bytes[at..at + 2].try_into().unwrap()) as usize;
    let offset = |i: usize| {
        if word(table(&bytes, b"head") + 50) == 0 {
            2 * word(loca + i * 2)
        } else {
            let at = loca + i * 4;
            u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
        }
    };
    let glyf = table(&bytes, b"glyf");
    let start = glyf + offset(glyph);
    let length = start + 10 + word(start) * 2;
    assert_ne!(word(length), 0);
    stripped[length..length + 2].fill(0);
    stripped.copy_within(length + 2 + word(length)..glyf + offset(glyph + 1), length + 2);
    let mut raster = |bytes| {
        let own = fonts.mono(false, false);
        let (set, problems) = install(&mut fonts, bytes);
        assert!(problems.is_empty());
        let _guard = fonts.enter(set.id);
        let id = fonts.mono(false, false);
        assert_ne!(id, own);
        let glyph = fonts.loaded(id).font().charmap().map('m');
        fonts.rasterise(id, glyph, 13.).unwrap().data
    };
    assert_eq!(raster(bytes), raster(stripped));
}

#[test]
fn ten_font_switches_release_bytes_and_shapes() {
    let mut fonts = Fonts::bundled();
    let own = fonts.mono(false, false);
    let mut previous = 0;
    let mut baseline = None;
    let mut prior_bytes = None;
    for i in 0..=10 {
        let path = if i % 2 == 0 { REGULAR } else { "fonts/IBMPlexMono-Italic.ttf" };
        let batch = Batch::load(
            &crate::ui::look_assets::font_file::Request {
                folder: Folder::Scene,
                paths: vec![path.into()],
                families: vec![],
                revision: 0,
            },
            None,
        );
        let set = fonts.install(&choice(path), &batch, 13., &mut Vec::new());
        assert!(set.id > previous);
        previous = set.id;
        let _guard = fonts.enter(set.id);
        assert_ne!(fonts.mono(false, false), own);
        {
            let _personal = fonts.enter(0);
            assert_eq!(fonts.mono(false, false), own);
        }
        fonts.measure(Face::Mono, 13., "Hello");
        fonts.retain_sets(&[set.id].into());
        if let Some(weak) = prior_bytes.take() {
            assert!(std::sync::Weak::<Vec<u8>>::upgrade(&weak).is_none());
        }
        prior_bytes = Some(Arc::downgrade(&batch.files[path]));
        let bytes = batch.files[path].len();
        assert_eq!(fonts.bank.faces.len(), 4);
        let memory = (bytes, fonts.shaped.len(), fonts.plans.len());
        if i == 0 {
            baseline = Some(memory)
        }
        if i == 10 {
            assert_eq!(baseline, Some(memory))
        }
    }
}
