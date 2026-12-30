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
        let answer = job.load(&mut None);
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

pub(in crate::ui) fn picture(name: &str) -> Key {
    let path = format!("yori-test-{name}-{}.svg", std::process::id());
    let file = std::fs::File::create_new(std::env::temp_dir().join(&path)).unwrap();
    use std::io::Write;
    writeln!(
        &file,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="4096" height="4096"><rect width="4096" height="4096"/></svg>"#
    )
    .unwrap();
    Key { folder: crate::config::layout_files::test_folder(), source: Source::new(path, 0.), revision: 0 }
}

pub(in crate::ui) fn remove(key: &Key) {
    std::fs::remove_file(std::env::temp_dir().join(&key.source.path)).unwrap();
}

fn begin_upload(assets: &mut Assets, key: &Key) -> Instant {
    let (reply, rx) = mpsc::sync_channel(1);
    let job =
        Job { key: key.clone(), side: assets.side, previous: assets.previous(key).map(|t| t.stamp.clone()), reply };
    std::thread::spawn(move || job.reply.send(job.load(&mut None)).unwrap()).join().unwrap();
    let now = Instant::now();
    assets.active = Some(Active { key: key.clone(), side: assets.side, due: now + WAIT, stage: Stage::Reading(rx) });
    assert!(assets.received(now, |_| true, None).is_none());
    now
}

#[test]
#[ignore = "needs two graphics devices"]
fn migration_drops_a_partly_uploaded_picture_and_restarts_it() {
    let old = Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut assets = Assets::default();
    let key = picture("partial");
    assets.plan(std::iter::once(&key), 2048);
    let now = begin_upload(&mut assets, &key);
    assert!(assets.received(now, |_| true, Some(&old)).is_none());
    assert!(assets.uploading());
    assets.discard_textures();
    assert!(!assets.uploading());
    assert!(assets.due().is_none());
    drop(old);
    let new = Gpu::new(wgpu::Instance::default(), None).unwrap();
    let complete = upload(&mut assets, &new, &key);
    assert_eq!(complete.view.texture().width(), 2048);
    remove(&key);
}

pub(in crate::ui) fn upload(assets: &mut Assets, gpu: &Gpu, key: &Key) -> Arc<Texture> {
    let now = begin_upload(assets, key);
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
        .open(std::env::temp_dir().join(&keys[0].source.path))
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

#[test]
fn neighbouring_variants_share_one_read_and_decode_within_a_revision() {
    let key = picture("variant");
    let (reply, _) = mpsc::sync_channel(1);
    let mut job = Job { key: key.clone(), side: 32, previous: None, reply };
    let mut last = None;
    assert!(job.load(&mut last).unwrap().is_some());
    remove(&key);
    job.key.source = Source::new(key.source.path, 0.1);
    assert!(job.load(&mut last).unwrap().is_some());
    job.key.revision += 1;
    assert!(matches!(job.load(&mut last), Err(Failure::Missing)));
}

#[test]
fn a_failed_decode_also_serves_all_blur_variants() {
    let key = picture("invalid-variants");
    std::fs::write(std::env::temp_dir().join(&key.source.path), b"not an image").unwrap();
    let (reply, _) = mpsc::sync_channel(1);
    let mut job = Job { key: key.clone(), side: 32, previous: None, reply };
    let mut last = None;
    assert!(matches!(job.load(&mut last), Err(Failure::Invalid)));
    remove(&key);
    job.key.source = Source::new(key.source.path, 0.1);
    assert!(matches!(job.load(&mut last), Err(Failure::Invalid)));
}

#[test]
fn variants_share_the_pixel_allowance_across_windows() {
    let most = crate::model::layout::MAX_WINDOWS * crate::model::look::MAX_VARIANTS;
    for count in 1..=most {
        let side = u64::from(mipmaps::side(count, 8192));
        assert!(side * side * count as u64 <= 24 * 1024 * 1024);
    }
}

#[test]
fn exiting_workers_delay_new_players_without_stopping_decoding() {
    let mut assets = Assets::default();
    let mut workers: Vec<_> =
        (0..animation::LIMIT + usize::from(MAX_STUCK)).map(|_| assets.decoder_guard().unwrap().unwrap()).collect();
    assert_eq!(assets.decoder_guard(), Ok(None));
    workers.pop();
    assert!(assets.decoder_guard().unwrap().is_some());
    assets.stuck = MAX_STUCK;
    assert_eq!(assets.decoder_guard(), Err(Failure::Stopped));
}

#[test]
#[ignore = "requires a graphics adapter"]
fn animation_upload_waits_for_a_row_and_reuses_the_first_sample() {
    let gpu = Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut assets = Assets::default();
    let key = picture("upload-budget");
    assets.plan(std::iter::once(&key), 32);
    let first = upload(&mut assets, &gpu, &key);
    remove(&key);
    let batch = mipmaps::Mipmaps::from_pixels(
        first.stamp.clone(),
        decode::Pixels { original: [32.; 2], pixels: image::RgbaImage::new(32, 32), delay: None },
        32,
        0.,
    );
    let row = 32 * 4;
    assert!(assets.begin_animation_upload(&gpu, &batch, row - 1).unwrap().is_none());
    assert_eq!(assets.live.len(), 1);
    let partial = assets.begin_animation_upload(&gpu, &batch, row).unwrap().unwrap();
    assert!(assets.begin_animation_upload(&gpu, &batch, row).unwrap().is_none());
    drop(partial);
    let mut upload = assets.begin_animation_upload(&gpu, &batch, row).unwrap().unwrap();
    let mut budget = PER_FRAME;
    let next = upload.band(&gpu, &batch, &mut budget, Some(&first)).unwrap().unwrap();
    assert!(Arc::ptr_eq(&first.sample, &next.sample));
    assert_eq!(u64::from(PER_FRAME - budget), batch.bytes());
}
