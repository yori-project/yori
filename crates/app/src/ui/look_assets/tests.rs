use super::*;
use worker::isolated;

#[test]
fn s251_panics_and_stalled_readers_are_isolated() {
    assert_eq!(isolated::<()>(|| panic!("decoder")), Err(Failure::Invalid));
    assert_eq!(isolated(|| Ok(42)), Ok(42));
    let mut assets = Assets::default();
    let now = Instant::now();
    let key = picture("late");
    let (resume, paused) = mpsc::channel();
    let (tx, rx) = mpsc::sync_channel(1);
    let job = Job { key: key.clone(), side: 32, previous: None, reply: tx };
    let late = std::thread::spawn(move || {
        paused.recv().unwrap();
        let answer = job.load();
        assert!(matches!(answer, Ok(Some(_))));
        job.reply.send(answer).is_err()
    });
    let active = |rx| Active { key: key.clone(), side: 0, due: now + WAIT, stage: Stage::Reading(rx) };
    assets.active = Some(active(rx));
    assert!(assets.received(now, |_| true, None).is_none());
    assert_eq!(assets.received(now + WAIT, |_| true, None).unwrap().1, Err(Failure::Slow));
    let (tx, rx) = mpsc::sync_channel(1);
    assets.active = Some(active(rx));
    let replacement = std::thread::spawn(move || tx.send(Err(Failure::Missing)).is_ok());
    assert!(replacement.join().unwrap());
    resume.send(()).unwrap();
    assert!(late.join().unwrap());
    assert_eq!(assets.received(now, |_| true, None).unwrap().1, Err(Failure::Missing));
    let (tx, rx) = mpsc::sync_channel(1);
    assets.active = Some(active(rx));
    tx.send(Err(Failure::Invalid)).unwrap();
    assert_eq!(assets.received(now + WAIT, |_| true, None).unwrap().1, Err(Failure::Slow));
    let (_tx, rx) = mpsc::sync_channel(1);
    assets.active = Some(active(rx));
    assert_eq!(assets.received(now + WAIT, |_| true, None).unwrap().1, Err(Failure::Stopped));
    assert_eq!(assets.stuck, MAX_STUCK);
    remove(&key);
}

#[test]
fn s251_readers_refuse_truncated_files_oversize_headers_and_drawings_within_drawings() {
    let mut bmp = vec![0; 54];
    bmp[..2].copy_from_slice(b"BM");
    bmp[10] = 54;
    bmp[14] = 40;
    bmp[18..22].copy_from_slice(&16384u32.to_le_bytes());
    bmp[22..26].copy_from_slice(&16384u32.to_le_bytes());
    bmp[26] = 1;
    bmp[28] = 24;
    let nested = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20">
        <image href="data:image/svg+xml;base64,PHN2Zy8+"/></svg>"#;
    let wide = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20000" height="2"/>"#;
    for file in [bmp.as_slice(), b"\x89PNG\r\n\x1a\n", b"\xff\xd8\xff\xe0", nested, wide] {
        let failure = decode::decode(file, 32).err().expect("a refusal");
        assert!(!failure.said("picture").in_english().is_empty());
    }
}

#[test]
fn a_sideways_photo_keeps_its_oriented_size_when_scaled_down() {
    use image::codecs::jpeg::JpegEncoder;
    let mut jpeg = Vec::new();
    let mut pixels = vec![0u8; 32 * 16 * 3];
    for row in pixels.as_chunks_mut::<{ 32 * 3 }>().0 {
        row[..16 * 3].fill(255);
    }
    JpegEncoder::new(&mut jpeg).encode(&pixels, 32, 16, image::ExtendedColorType::Rgb8).unwrap();
    // TIFF orientation 6 turns the white left half to the top.
    jpeg.splice(2..2, *b"\xff\xe1\x00\x22Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0");
    let result = decode::decode(&jpeg, 16).unwrap();
    assert_eq!(result.original, [16., 32.]);
    assert_eq!(result.pixels.dimensions(), (8, 16));
    assert!(result.pixels[(4, 2)][0] > 240);
    assert!(result.pixels[(4, 14)][0] < 15);
}

#[test]
fn transparent_blue_does_not_enter_a_downsampled_red_edge() {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_raw(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 0])
        .unwrap()
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    let result = decode::decode(bytes.get_ref(), 1).unwrap();
    let [red, _, blue, alpha] = result.pixels[(0, 0)].0;
    assert_eq!(blue, 0);
    assert_eq!(red, alpha);
    assert!(alpha.abs_diff(128) <= 1);
}

pub(in crate::ui) fn picture(name: &str) -> Key {
    let path = format!("yori-test-{name}-{}.svg", std::process::id());
    let file = std::fs::File::create_new(std::env::temp_dir().join(&path)).unwrap();
    use std::io::Write;
    writeln!(
        &file,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="4096" height="4096"><rect width="4096" height="4096"/></svg>"#
    )
    .unwrap();
    Key { folder: crate::config::layout_files::test_folder(), path, revision: 0 }
}

pub(in crate::ui) fn remove(key: &Key) {
    std::fs::remove_file(std::env::temp_dir().join(&key.path)).unwrap();
}

pub(in crate::ui) fn upload(assets: &mut Assets, gpu: &Gpu, key: &Key) -> Arc<Texture> {
    let (reply, rx) = mpsc::sync_channel(1);
    let job =
        Job { key: key.clone(), side: assets.side, previous: assets.previous(key).map(|t| t.stamp.clone()), reply };
    std::thread::spawn(move || job.reply.send(job.load()).unwrap()).join().unwrap();
    let now = Instant::now();
    assets.active = Some(Active { key: key.clone(), side: assets.side, due: now + WAIT, stage: Stage::Reading(rx) });
    assert!(assets.received(now, |_| true, None).is_none());
    let mut frames = 0;
    loop {
        frames += 1;
        if let Some((_, answer)) = assets.received(now, |_| true, Some(gpu)) {
            let texture = answer.unwrap();
            assert!(frames >= texture.bytes.div_ceil(texture::PER_FRAME.into()));
            return texture;
        }
        assert!(frames < 100);
    }
}

#[test]
#[ignore = "needs a graphics adapter for texture uploads"]
fn three_large_pictures_keep_replacement_room_and_recover_after_eviction() {
    let gpu = Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut assets = Assets::default();
    let mut keys = [picture("one"), picture("two"), picture("three")];
    let limit = gpu.device.limits().max_texture_dimension_2d;
    assert!(assets.plan(keys.iter().chain(&keys), limit));
    let mut live: Vec<_> = keys.iter().map(|k| upload(&mut assets, &gpu, k)).collect();
    let width = live[0].view.texture().width();
    assert!(width >= 2048);
    assert!(live.iter().all(|t| t.view.texture().width() == width));
    use std::io::Write;
    std::fs::OpenOptions::new()
        .append(true)
        .open(std::env::temp_dir().join(&keys[0].path))
        .unwrap()
        .write_all(b" ")
        .unwrap();
    keys[0].revision += 1;
    let replacement = upload(&mut assets, &gpu, &keys[0]);
    assert_eq!(replacement.view.texture().width(), width);
    assert!(!Arc::ptr_eq(&replacement, &live[0]));
    live.clear();
    assert!(assets.plan(keys[..1].iter(), limit));
    let upgraded = upload(&mut assets, &gpu, &keys[0]);
    assert_eq!(upgraded.view.texture().width(), 4096);
    for key in &keys {
        remove(key);
    }
}
