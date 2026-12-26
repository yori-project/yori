use super::fallback::Load;
use super::index::{Kind, Lookup, Wanted};
use super::shape::clusters;
use super::*;
use crate::language::messages::settings;
use crate::language::{Languages, Theirs};

/// Fonts whose only installed font is the bundled JetBrains Mono's
/// regular face, written to a folder of its own (`name`): a fallback
/// every machine has, whatever it has installed.
fn with_installed_mono(name: &str) -> (Fonts, PathBuf) {
    let dir = std::env::temp_dir().join(format!("yori-fonts-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Installed.ttf"), bundled::MONO[0]).unwrap();
    let mut db = fontdb::Database::new();
    db.load_fonts_dir(&dir);
    (Fonts::with(BUNDLED_MONO, Some(db)).unwrap(), dir)
}

/// `text` in `face`, shaped frame after frame until no character in it
/// waits on the fonts thread or a font file.
fn settled(fonts: &mut Fonts, face: Face, text: &str) -> Arc<Shaped> {
    let started = std::time::Instant::now();
    loop {
        fonts.begin_frame();
        let shaped = fonts.shape(face, 13.0, 0.0, text);
        if !shaped.provisional {
            return shaped;
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(60), "{text:?} never settled");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// The glyphs drawn for each character of `text`, which has one glyph a character.
fn per_char(shaped: &Shaped, text: &str) -> Vec<(char, TextGlyph)> {
    assert_eq!(shaped.glyphs.len(), text.chars().count(), "{text:?}: {:?}", shaped.glyphs);
    text.chars().zip(shaped.glyphs.iter().copied()).collect()
}

#[test]
fn ui_text_draws_a_symbol_its_face_lacks_from_a_fallback_font() {
    // The installed font has ⌘ but not ✳.
    let (mut fonts, dir) = with_installed_mono("ui-symbols");
    let ui = fonts.face(Face::Ui);
    for c in ['⌘', '✳'] {
        assert!(!fonts.loaded(ui).has(c), "the interface's font lacks {c}: the case the fix is for");
    }
    assert!(fonts.loaded(fonts.face(Face::Mono)).has('⌘') && !fonts.loaded(fonts.face(Face::Mono)).has('✳'));
    // The sidebar's search button, the empty window's hint, a tab
    // titled by an agent.
    for text in ["⌘K", "No tabs open. ⌘T opens a new terminal.", "✳ Claude Code ⌘"] {
        for face in [Face::Ui, Face::UiMedium, Face::UiSemibold] {
            let shaped = settled(&mut fonts, face, text);
            let primary = fonts.face(face);
            for (c, g) in per_char(&shaped, text) {
                if c == '✳' {
                    // No font here has it: the box, and said so.
                    assert_eq!((g.id, g.font), (0, primary), "{c:?} in {text:?}");
                    continue;
                }
                assert_ne!(g.id, 0, "{c:?} in {text:?} is a real glyph, not the box");
                let want = if c == '⌘' { "JetBrains Mono" } else { UiFont::default().name() };
                assert_eq!(fonts.family_of(g.font), want, "{c:?} in {text:?}");
                assert_eq!(g.font == primary, c != '⌘', "{c:?} in {text:?}");
            }
            // Measured as drawn, the fallback glyph's advance included.
            assert_eq!(fonts.measure(face, 13.0, text), shaped.width);
        }
    }
    assert_eq!(fonts.uncovered, BTreeSet::from(['✳']));
    assert_eq!(fonts.fallbacks(), ["JetBrains Mono"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_fields_tail_is_its_end_that_fits_found_in_a_few_shapings() {
    let mut fonts = Fonts::bundled();
    assert_eq!(fonts.fit_tail(Face::Mono, 13.0, "alice@build", 1000.0), "alice@build");
    let long = format!("{}end", "x".repeat(4000));
    let tail = fonts.fit_tail(Face::Mono, 13.0, &long, 200.0);
    assert!(tail.starts_with('…') && tail.ends_with("end"), "{tail}");
    assert!(fonts.measure(Face::Mono, 13.0, &tail) <= 200.0);
    let one_more = format!("…x{}", &tail['…'.len_utf8()..]);
    assert!(fonts.measure(Face::Mono, 13.0, &one_more) > 200.0, "as much as fits");
    // Too narrow for any of it: its last character still.
    assert_eq!(fonts.fit_tail(Face::Mono, 13.0, "abc", 1.0), "…c");
}

/// However long a name is, what is said of it stays: a name can't push out
/// that it is somebody's own.
#[test]
fn a_long_name_is_cut_before_what_is_said_of_it() {
    let mut fonts = Fonts::bundled();
    let listed = |name: &str| {
        let label = settings::language_own(Theirs::name(name), Theirs::code("xx"));
        Languages::default().show(&label.into())
    };
    let cut = fonts.fit_first_value(Face::Ui, 13.0, listed(&"French (fr) ".repeat(5)), 200.0);
    assert!(cut.is_cut() && cut.text().starts_with("French") && cut.text().ends_with("… (xx) · your file"), "{cut:?}");
    assert!(fonts.measure(Face::Ui, 13.0, cut.text()) <= 200.0);
    assert!(!fonts.fit_first_value(Face::Ui, 13.0, listed("French"), 200.0).is_cut());
}

#[test]
fn ui_text_with_a_character_no_font_has_keeps_the_box_and_says_so() {
    // No installed fonts at all.
    let mut fonts = Fonts::bundled();
    let shaped = fonts.shape(Face::Ui, 13.0, 0.0, "⌘K");
    assert!(!shaped.provisional);
    let glyphs = per_char(&shaped, "⌘K");
    assert_eq!(glyphs[0].1.id, 0, "the box");
    assert_ne!(glyphs[1].1.id, 0);
    assert_eq!(fonts.uncovered, BTreeSet::from(['⌘']));
}

#[test]
fn ui_text_waiting_on_the_fonts_thread_is_shaped_again_not_kept() {
    let (mut fonts, dir) = with_installed_mono("ui-waiting");
    // No lookups left this frame: nothing drawn for now but its room, and
    // not kept.
    fonts.lookups = 0;
    let first = fonts.shape(Face::Ui, 13.0, 0.0, "⌘K");
    assert!(first.provisional);
    assert_eq!(first.glyphs.len(), 1, "K alone, not the box");
    assert!(first.glyphs[0].x > 0.0);
    let shaped = settled(&mut fonts, Face::Ui, "⌘K");
    assert_ne!(shaped.glyphs[0].id, 0);
    assert!(fonts.uncovered.is_empty(), "{:?}", fonts.uncovered);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn ui_text_falls_back_with_the_installed_fonts_too() {
    // This machine's own fonts: ⌘ and ✳ draw from one of them, unless
    // none has them, which `uncovered` then says. Every Mac has fonts
    // with both (Apple Symbols, Zapf Dingbats).
    let mut fonts = Fonts::load(BUNDLED_MONO).unwrap();
    let text = "⌘T ✳ Claude Code";
    let shaped = settled(&mut fonts, Face::Ui, text);
    let ui = fonts.face(Face::Ui);
    for (c, g) in per_char(&shaped, text) {
        assert!(g.id != 0 || fonts.uncovered.contains(&c), "{c:?} drew the box but isn't reported uncovered");
        if matches!(c, '⌘' | '✳') && g.id != 0 {
            assert_ne!(g.font, ui, "{c:?} from a fallback font");
            eprintln!("{c:?} from {}", fonts.family_of(g.font));
        }
    }
    if cfg!(target_os = "macos") {
        assert!(fonts.uncovered.is_empty(), "the Mac's fonts lack {:?}", fonts.uncovered);
    } else if !fonts.uncovered.is_empty() {
        eprintln!("no installed font has {:?}", fonts.uncovered);
    }
}

#[test]
fn a_character_only_an_emoji_face_has_is_drawn_from_it_not_as_the_box() {
    // Two faces, for their ids: one stands for an emoji face with ✅
    // and ★, the other for a text face with ★.
    let mut db = fontdb::Database::new();
    db.load_font_data(bundled::ui(UiFont::IbmPlexSans)[0].to_vec());
    db.load_font_data(bundled::MONO[0].to_vec());
    let ids: Vec<fontdb::ID> = db.faces().map(|f| f.id).collect();
    let (emoji_face, text_face) = (ids[0], ids[1]);
    let index = Index::run(None, move |index, _| {
        let mut scanned = index.scanned.lock().unwrap();
        scanned.push((emoji_face, Kind::Emoji, vec![(0x2605, 0x2605), (0x2705, 0x2705)]));
        scanned.push((text_face, Kind::Other, vec![(0x2605, 0x2605)]));
    });
    let started = std::time::Instant::now();
    while !index.done.load(std::sync::atomic::Ordering::SeqCst) {
        assert!(started.elapsed() < std::time::Duration::from_secs(10), "the index never finished");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let face = |c: char, emoji: bool| match index.find(Wanted { c, emoji, terminal: false }, |_| true) {
        Lookup::Found(id) => Some(id),
        _ => None,
    };
    assert_eq!(face('★', false), Some(text_face), "a text face first for text");
    assert_eq!(face('★', true), Some(emoji_face));
    assert_eq!(face('✅', false), Some(emoji_face), "only the emoji face has it");
    assert_eq!(face('日', false), None);
}

#[test]
fn ui_text_is_cut_into_clusters_a_font_is_chosen_for() {
    let pieces = |text: &str| clusters(text).into_iter().map(|r| text[r].to_string()).collect::<Vec<_>>();
    assert_eq!(pieces("⌘K"), ["⌘", "K"]);
    assert_eq!(pieces("e\u{301}x"), ["e\u{301}", "x"]);
    assert_eq!(pieces("❤\u{FE0F}!"), ["❤\u{FE0F}", "!"]);
    assert_eq!(pieces("👍🏽a"), ["👍🏽", "a"]);
    assert_eq!(pieces("👩\u{200D}💻 a"), ["👩\u{200D}💻", " ", "a"]);
    // Two flags, then a lone letter.
    assert_eq!(pieces("🇬🇧🇫🇷🇩"), ["🇬🇧", "🇫🇷", "🇩"]);
    assert!(pieces("").is_empty());
}

#[test]
fn the_bundled_fonts_are_the_designs() {
    let mut fonts = Fonts::bundled();
    assert_eq!(fonts.family(Face::Mono), "JetBrains Mono");
    assert_eq!(fonts.family(Face::Ui), "Manrope", "the interface's, by default");
    fonts.set_ui(UiFont::IbmPlexSans);
    assert_eq!(fonts.family(Face::UiSemibold), "IBM Plex Sans", "the other, as a setting");
    // Four distinct terminal faces.
    let faces: BTreeSet<FontId> =
        [(false, false), (true, false), (false, true), (true, true)].iter().map(|(b, i)| fonts.mono(*b, *i)).collect();
    assert_eq!(faces.len(), 4);
    // 13 px at 1.55: an 8 × 20 cell.
    assert_eq!(fonts.cell(13.0, 1.55), (8.0, 20.0));
}

#[test]
fn ligatures_are_off() {
    let mut fonts = Fonts::bundled();
    let mono = fonts.mono(false, false);
    // JetBrains Mono joins these when its contextual alternates are on.
    for text in ["!=", "->", "===", "www"] {
        let glyphs = fonts.shape_run(mono, 13.0, text);
        assert_eq!(glyphs.len(), text.len(), "{text}");
        let plain: Vec<u16> = text.chars().map(|c| fonts.shape_run(mono, 13.0, &c.to_string())[0].id).collect();
        let ids: Vec<u16> = glyphs.iter().map(|g| g.id).collect();
        assert_eq!(ids, plain, "{text} is drawn as its own characters");
    }
}

#[test]
fn a_character_the_bundled_font_lacks_and_no_font_has_is_reported() {
    let mut fonts = Fonts::bundled();
    let mono = fonts.mono(false, false);
    assert_eq!(fonts.font_for(mono, 'a', false), Some(mono));
    assert_eq!(fonts.font_for(mono, '日', false), Some(mono), "no installed fonts here: the box");
    assert!(fonts.uncovered.contains(&'日'));
}

#[test]
fn a_flood_of_characters_no_font_has_is_bounded_work_a_frame() {
    // 1024 private-use characters, as `print(chr(0xF0000)…)` writes.
    let mut fonts = Fonts::load(BUNDLED_MONO).unwrap();
    let mono = fonts.mono(false, false);
    let chars: Vec<char> = (0xF0000..0xF0400).filter_map(char::from_u32).collect();
    let bound = std::time::Duration::from_millis(250);
    let started = std::time::Instant::now();
    let mut frames = 0;
    loop {
        frames += 1;
        fonts.begin_frame();
        let before = fonts.deferred();
        let frame = std::time::Instant::now();
        for &c in &chars {
            fonts.font_for(mono, c, false);
        }
        // At most LOOKUPS looked up a frame, whatever the fonts installed.
        assert!(frame.elapsed() < bound, "frame {frames} took {:?}", frame.elapsed());
        let deferred = fonts.deferred() - before;
        if frames == 1 {
            assert!(deferred >= (chars.len() - LOOKUPS) as u64, "only {deferred} left for later");
        }
        if deferred == 0 {
            break;
        }
        // Each later frame answers what the fonts thread knows by then.
        assert!(started.elapsed() < std::time::Duration::from_secs(120), "never all answered");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(frames >= chars.len() / LOOKUPS, "{frames} frames");
}

#[test]
fn a_fonts_thread_that_panics_still_finishes_the_index_and_wakes_the_window() {
    let woken = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = woken.clone();
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    });
    let index = Index::run(Some(wake), |_, _| panic!("injected: a face the fonts thread can't read"));
    let started = std::time::Instant::now();
    while !index.done.load(std::sync::atomic::Ordering::SeqCst) {
        assert!(started.elapsed() < std::time::Duration::from_secs(10), "the index never finished");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // The window is woken, and a waiting character gets its box now.
    let started = std::time::Instant::now();
    while woken.load(std::sync::atomic::Ordering::SeqCst) == 0 {
        assert!(started.elapsed() < std::time::Duration::from_secs(10), "the window was never woken");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(matches!(index.find(Wanted { c: '日', emoji: false, terminal: false }, |_| true), Lookup::Missing));
}

#[test]
fn a_fallback_face_is_read_off_the_window_thread_and_an_unreadable_one_gets_the_box() {
    let dir = std::env::temp_dir().join(format!("yori-fonts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (kept, lost) = (dir.join("Kept.ttf"), dir.join("Lost.ttf"));
    std::fs::write(&kept, bundled::ui(UiFont::IbmPlexSans)[0]).unwrap();
    std::fs::write(&lost, bundled::ui(UiFont::IbmPlexSans)[1]).unwrap();
    let mut db = fontdb::Database::new();
    db.load_fonts_dir(&dir);
    let id = |path: &std::path::Path| {
        db.faces().find(|f| matches!(&f.source, fontdb::Source::File(p) if p == path)).map(|f| f.id).unwrap()
    };
    let (kept_id, lost_id) = (id(&kept), id(&lost));
    // Gone by the time it's wanted, as a font removed while the app runs.
    std::fs::remove_file(&lost).unwrap();
    let mut fonts = Fonts::with(BUNDLED_MONO, Some(db)).unwrap();
    let woken = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = woken.clone();
    fonts.set_wake(move || {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    });

    // Asked for while drawing: read on the reader's thread, not here.
    assert_eq!(fonts.load_installed(kept_id), Load::Reading);
    assert_eq!(fonts.load_installed(lost_id), Load::Reading);
    assert_eq!(fonts.load_installed(kept_id), Load::Reading, "asked once, still reading");
    assert!(fonts.indexing(), "the window waits to be woken");
    let started = std::time::Instant::now();
    while fonts.indexing() {
        assert!(started.elapsed() < std::time::Duration::from_secs(10), "never read");
        std::thread::sleep(std::time::Duration::from_millis(5));
        fonts.begin_frame();
    }
    // The reader wakes the window just after sending each file: once it
    // has served all it was asked for, it was asked twice and woke the
    // window twice (a file asked for twice would be read, and woken
    // for, twice).
    let reader = fonts.reader.as_ref().unwrap();
    let started = std::time::Instant::now();
    while reader.served.load(std::sync::atomic::Ordering::SeqCst) < reader.asked {
        assert!(started.elapsed() < std::time::Duration::from_secs(10), "the reader never got through");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(reader.asked, 2, "one read a file");
    assert_eq!(woken.load(std::sync::atomic::Ordering::SeqCst), 2, "one read, and one wake, a file");
    let Load::Ready(Some(font)) = fonts.load_installed(kept_id) else { panic!("the read face loads") };
    assert_eq!(fonts.family_of(font), "IBM Plex Sans");
    assert_eq!(fonts.load_installed(lost_id), Load::Ready(None), "unreadable: the box");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn emoji_are_told_from_text() {
    assert!(is_emoji("😀", true));
    assert!(is_emoji("❤\u{FE0F}", false));
    assert!(is_emoji("1\u{FE0F}\u{20E3}", false));
    assert!(!is_emoji("日", true));
    assert!(!is_emoji("☺\u{FE0E}", true));
    assert!(!is_emoji("a", false));
}

#[test]
fn only_letters_with_capitals_are_spaced() {
    let mut fonts = Fonts::bundled();
    let mut extra = |text: &str| fonts.measure_spaced(Face::Ui, 11.0, 0.8, text) - fonts.measure(Face::Ui, 11.0, text);
    assert!((extra("TODAY 3") - 6.0 * 0.8).abs() < 0.01);
    assert_eq!(extra("設定"), 0.0);
    assert_eq!(extra("YORI の設定"), 0.0);
    let code = "let x = 設";
    let on_cells = fonts.measure_spaced(Face::Mono, 13.0, 0.2, code) - fonts.measure(Face::Mono, 13.0, code);
    assert!((on_cells - 8.0 * 0.2).abs() < 0.01, "code keeps to its cells: {on_cells}");
}

#[test]
fn a_heading_cut_back_to_its_capitals_still_fits() {
    let mut fonts = Fonts::bundled();
    let heading =
        crate::language::Shown::from(crate::language::Theirs::name("NEW TAB ON A MACHINE WITH A LONG NAME 設定"));
    for max in [80.0, 140.0, 200.0, 240.0] {
        let cut = fonts.fit_spaced(Face::UiSemibold, (11.0, 0.8), heading.clone(), max);
        let width = fonts.measure_spaced(Face::UiSemibold, 11.0, 0.8, cut.text());
        assert!(cut.is_cut() && width <= max, "{} is {width} wide, not {max}", cut.text());
    }
}

/// A variable font named "Yori Test Sans JP" whose default weight is Thin
/// (its README says what is in it), and one like it named `other`.
fn with_japanese(other: Option<&str>) -> Fonts {
    let japanese = include_bytes!("../../../tests/fixtures/fonts/variable-japanese.ttf");
    let mut db = fontdb::Database::new();
    db.load_font_data(japanese.to_vec());
    if let Some(other) = other {
        db.load_font_data(renamed(japanese, "Yori Test Sans JP", other));
    }
    Fonts::with(BUNDLED_MONO, Some(db)).unwrap()
}

/// `font` with its family `from` named `to`, as long.
fn renamed(font: &[u8], from: &str, to: &str) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let stored = |name: &str| name.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>();
    let (from, to) = (stored(from), stored(to));
    let mut font = font.to_vec();
    for at in 0..font.len() - from.len() {
        if font[at..].starts_with(&from) {
            font[at..at + to.len()].copy_from_slice(&to);
        }
    }
    font
}

#[test]
fn a_variable_font_is_drawn_and_measured_at_the_faces_weight() {
    let mut fonts = with_japanese(None);
    let mut stem = |face: Face| {
        let glyph = settled(&mut fonts, face, "直").glyphs[0];
        fonts.rasterise(glyph.font, glyph.id, 100.0).unwrap().width
    };
    // 40 units at 100 and 440 at 900: 190, 240 and 290 of a thousand.
    assert_eq!([stem(Face::Ui), stem(Face::UiMedium), stem(Face::UiSemibold)], [20, 24, 30]);
    assert_eq!(settled(&mut fonts, Face::Ui, "直骨").width, 26.0);
}

#[test]
fn japanese_marks_beside_latin_letters_keep_their_size() {
    let mut fonts = with_japanese(None);
    let mut scale = |text: &str| settled(&mut fonts, Face::Ui, text).glyphs.iter().map(|g| g.scale).fold(1.0, f32::max);
    assert_eq!(scale("Yori、Yori"), 1.0);
    assert_eq!(scale("直、骨"), 1.0);
}

#[test]
fn another_region_draws_what_was_drawn_before_in_its_own_forms() {
    let mut fonts = with_japanese(Some("Yori CJK  Sans ZZ"));
    fonts.set_region(FontRegion::Japan);
    let family = |fonts: &mut Fonts| {
        let font = settled(fonts, Face::Ui, "直").glyphs[0].font;
        fonts.family_of(font).to_string()
    };
    assert_eq!(family(&mut fonts), "Yori Test Sans JP");
    let before = fonts.generation();
    fonts.set_region(FontRegion::Japan);
    assert_eq!(fonts.generation(), before, "the same region: nothing to shape again");
    fonts.set_region(FontRegion::Korea);
    assert_ne!(fonts.generation(), before);
    assert_eq!(family(&mut fonts), "Yori CJK  Sans ZZ", "no font of the region's own: the CJK ones first");
}

#[test]
fn the_next_font_is_tried_where_ones_file_cant_be_read() {
    let mut fonts = with_japanese(Some("Yori CJK  Sans ZZ"));
    let japanese = |face: &&fontdb::FaceInfo| face.families[0].0 == "Yori Test Sans JP";
    let lost = fonts.db.as_ref().unwrap().faces().find(japanese).unwrap().id;
    fonts.loaded.insert(lost, None);
    let font = settled(&mut fonts, Face::Ui, "直").glyphs[0].font;
    assert_eq!(fonts.family_of(font), "Yori CJK  Sans ZZ");
}

#[test]
fn a_font_named_for_the_region_without_its_letters_comes_last() {
    let mut db = fontdb::Database::new();
    let japanese = include_bytes!("../../../tests/fixtures/fonts/variable-japanese.ttf");
    db.load_font_data(renamed(japanese, "Yori Test Sans JP", "Yori Test Sans KR"));
    db.load_font_data(japanese.to_vec());
    let mut fonts = Fonts::with(BUNDLED_MONO, Some(db)).unwrap();
    fonts.set_region(FontRegion::Korea);
    let font = settled(&mut fonts, Face::Ui, "直").glyphs[0].font;
    assert_eq!(fonts.family_of(font), "Yori Test Sans JP");
}
