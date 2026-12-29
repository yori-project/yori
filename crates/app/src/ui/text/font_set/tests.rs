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
    let mut fonts = Fonts::bundled();
    let (set, _) = install(&mut fonts, regular());
    let _guard = fonts.enter(set.id);
    let id = fonts.mono(false, false);
    fonts.guarded::<()>(id, |_| panic!("broken shaping"));
    assert_eq!(fonts.mono(false, false), fonts.mono[0]);
}

#[test]
fn hostile_font_outline_is_bounded_before_pixels() {
    let mut fonts = Fonts::bundled();
    let bytes = triangle(30000);
    let (set, _) = install(&mut fonts, bytes);
    let _guard = fonts.enter(set.id);
    let id = fonts.mono(false, false);
    let glyph = fonts.loaded(id).font().charmap().map('W');
    assert!(fonts.rasterise(id, glyph, 20.).is_none());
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
    let unhinted = raster(bytes.clone());
    assert_eq!(unhinted, raster(stripped));
    let mut device = Batch::default();
    device.families.insert(("Device".into(), 400), vec![(Arc::new(bytes) as Blob, 0); 4]);
    for family in ["IBM Plex Mono", "Device"] {
        let mut faces = Faces::default();
        faces.terminal.source = Some(Source::Family(family.into()));
        let set = fonts.install(&faces, &device, 13., &mut vec![]);
        let _guard = fonts.enter(set.id);
        let id = fonts.mono(false, false);
        let glyph = fonts.loaded(id).font().charmap().map('m');
        assert_ne!(fonts.rasterise(id, glyph, 13.).unwrap().data, unhinted, "{family}");
    }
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

#[test]
fn scaled_cells_are_validated_before_publication() {
    let mut fonts = Fonts::bundled();
    let mut batch = Batch::default();
    batch.files.insert(REGULAR.into(), Arc::new(regular()));
    let mut faces = choice(REGULAR);
    faces.terminal.size = Some(40.);
    faces.terminal.line_height = Some(4.);
    let mut problems = vec![];
    let set = fonts.install(&faces, &batch, 18., &mut problems);
    assert_eq!(set.cell, fonts.personal(18.).cell);
    assert!(!problems.is_empty());
}
#[test]
fn strikes_follow_the_file_across_styles() {
    let mut fonts = Fonts::bundled();
    let (set, _) = install(&mut fonts, regular());
    let _guard = fonts.enter(set.id);
    fonts.bank.shape_delay = std::time::Duration::from_millis(51);
    for id in fonts.terminal().into_iter().take(3) {
        assert_eq!(fonts.usable(id), id);
        fonts.shape_run(id, 13., "test");
    }
    assert_eq!(fonts.mono(false, false), fonts.mono[0]);
}
#[test]
fn scene_files_keep_shipped_hinting_and_choose_bold_headings() {
    use crate::model::layouts::scene::FONTS;
    let mut fonts = Fonts::bundled();
    let batch = Batch::load(
        &crate::ui::look_assets::font_file::Request {
            folder: Folder::Scene,
            paths: FONTS.iter().map(|p| p.to_string()).collect(),
            families: vec![],
            revision: 0,
        },
        None,
    );
    let mut faces = choice(REGULAR);
    faces.heading.source = Some(Source::File { regular: REGULAR.into(), styles: [Some(FONTS[1].into()), None, None] });
    faces.heading.weight = Some(700);
    let set = fonts.install(&faces, &batch, 13., &mut vec![]);
    let _guard = fonts.enter(set.id);
    assert_eq!(fonts.family_of(fonts.face(Face::UiSemibold)), FONTS[1]);
    assert!(!fonts.extra(fonts.mono(false, false)).unwrap().local);
}
#[test]
fn negative_spacing_has_distinct_cache_keys() {
    let mut fonts = Fonts::bundled();
    let a = fonts.measure_spaced(Face::Mono, 13., -1., "iiii");
    assert_eq!(fonts.measure_spaced(Face::Mono, 13., -2., "iiii"), a - 3.);
}

#[test]
fn missing_marks_use_one_personal_cluster() {
    let mut fonts = Fonts::bundled();
    let (set, _) = install(&mut fonts, regular());
    let _guard = fonts.enter(set.id);
    let id = fonts.mono(false, false);
    let mark =
        ('\u{300}'..='\u{36f}').find(|&c| !fonts.loaded(id).has(c) && fonts.loaded(fonts.mono[0]).has(c)).unwrap();
    let shaped = fonts.shape(Face::Mono, 13., 0., &format!("a{mark}"));
    assert!(shaped.glyphs.iter().all(|g| g.font == fonts.mono[0] && g.id != 0));
}

/// A simple TrueType contour independent of the advance in hmtx.
fn triangle(width: i16) -> Vec<u8> {
    let mut bytes = regular();
    let glyph = swash::FontRef::from_index(&bytes, 0).unwrap().charmap().map('W') as usize;
    let loca = table(&bytes, b"loca");
    let off = if bytes[table(&bytes, b"head") + 51] == 0 {
        let at = loca + glyph * 2;
        2 * u16::from_be_bytes(bytes[at..at + 2].try_into().unwrap()) as usize
    } else {
        let at = loca + glyph * 4;
        u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
    };
    let start = table(&bytes, b"glyf") + off;
    let mut contour: Vec<_> = [1i16, 0, 0, width, 700, 2, 0].into_iter().flat_map(i16::to_be_bytes).collect();
    contour.extend([1, 1, 1]);
    contour.extend([0, width, -width, 0, 0, 700].into_iter().flat_map(i16::to_be_bytes));
    bytes[start..start + contour.len()].copy_from_slice(&contour);
    bytes
}

#[test]
fn fitting_uses_the_ink_including_the_mark_offset() {
    let mut fonts = Fonts::bundled();
    let (set, _) = install(&mut fonts, triangle(4000));
    let _guard = fonts.enter(set.id);
    let font = fonts.mono(false, false);
    let mut glyphs = fonts.shape_run(font, 13., "W");
    glyphs[0].dx = -4.;
    let (scale, offset) = fonts.fit_cluster(font, &glyphs, 13., 8.);
    assert!(scale < 0.2);
    let mut ctx = swash::scale::ScaleContext::new();
    let mut scaler = ctx.builder(fonts.loaded(font).font()).size(13.).hint(false).build();
    let ink = scaler.scale_outline(glyphs[0].id).unwrap().bounds();
    assert!(offset + (ink.min.x - 4.) * scale >= -0.001);
    assert!(offset + (ink.max.x - 4.) * scale <= 8.001);
}

#[test]
fn invalid_interface_metrics_never_reach_a_window() {
    let mut bytes = regular();
    let head = table(&bytes, b"head");
    bytes[head + 18..head + 20].copy_from_slice(&1u16.to_be_bytes());
    let mut batch = Batch::default();
    batch.files.insert(REGULAR.into(), Arc::new(bytes));
    let font = choice(REGULAR).terminal;
    let faces = Faces { ui: font.clone(), heading: font, ..Default::default() };
    let mut fonts = Fonts::bundled();
    let mut problems = Vec::new();
    let set = fonts.install(&faces, &batch, BASE, &mut problems);
    assert!(!problems.is_empty());
    let _guard = fonts.enter(set.id);
    assert_eq!(fonts.chosen(Face::Ui), fonts.ui[0]);
    assert_eq!(fonts.chosen(Face::UiSemibold), fonts.ui[2]);
}

#[test]
fn a_missing_substitution_retries_the_shaped_run() {
    let mut fonts = Fonts::bundled();
    let (set, _) = install(&mut fonts, regular());
    let _guard = fonts.enter(set.id);
    let id = fonts.mono(false, false);
    let own = fonts.mono[0];
    let missing = ('\u{100}'..='\u{2fff}')
        .find(|&c| c.is_alphabetic() && !fonts.loaded(id).has(c) && fonts.loaded(own).has(c))
        .unwrap();
    // Simulate a positive isolated probe followed by a missing contextual glyph.
    fonts.bank.coverage.insert((id, missing), true);
    let shaped = fonts.shape(Face::Mono, BASE, 0., &format!("a{missing}"));
    assert!(shaped.glyphs.iter().all(|g| g.id != 0));
    assert!(shaped.glyphs.iter().any(|g| g.font == own));
}
