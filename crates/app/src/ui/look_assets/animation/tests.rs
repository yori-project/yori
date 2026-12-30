use super::*;
use image::{
    Delay, Frame, Rgba, RgbaImage,
    codecs::gif::{GifEncoder, Repeat},
};
use std::io::Cursor;
use std::time::{Duration, Instant};

fn gif(count: u32, repeat: Option<Repeat>) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = GifEncoder::new(&mut bytes);
    if let Some(repeat) = repeat {
        encoder.set_repeat(repeat).unwrap();
    }
    for i in 0..count {
        let pixels = RgbaImage::from_pixel(2, 1, Rgba([i as u8, 0, 0, 255]));
        encoder.encode_frame(Frame::from_parts(pixels, 0, 0, Delay::from_numer_denom_ms(50, 1))).unwrap();
    }
    drop(encoder);
    bytes
}

fn apng(frames: u32, plays: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_animated(frames, plays).unwrap();
    encoder.set_frame_delay(1, 20).unwrap();
    let mut writer = encoder.write_header().unwrap();
    for i in 0..frames as u8 {
        writer.write_image_data(&[i, 0, 0, 255]).unwrap();
    }
    writer.finish().unwrap();
    bytes
}

fn webp() -> Vec<u8> {
    let mut bytes = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\x12\0\0\0\0\0\0\0\0\0ANIM\x06\0\0\0\0\0\0\0\x02\0".to_vec();
    for i in 0..2 {
        let mut still = Cursor::new(Vec::new());
        RgbaImage::from_pixel(1, 1, Rgba([i, 0, 0, 255])).write_to(&mut still, image::ImageFormat::WebP).unwrap();
        let chunk = &still.get_ref()[12..];
        bytes.extend(b"ANMF");
        bytes.extend((chunk.len() as u32 + 16).to_le_bytes());
        bytes.extend([0; 12]);
        bytes.extend([50, 0, 0, 2]);
        bytes.extend(chunk);
    }
    let size = (bytes.len() as u32 - 8).to_le_bytes();
    bytes[4..8].copy_from_slice(&size);
    bytes
}

#[test]
fn gif_webp_and_apng_keep_their_delays_and_finite_plays() {
    for bytes in [gif(2, Some(Repeat::Finite(1))), webp(), apng(2, 2)] {
        let mut stream = Stream::open(&bytes).unwrap().unwrap();
        for i in [0, 1, 0, 1] {
            let frame = stream.next_frame().unwrap().unwrap();
            assert_eq!(frame.buffer()[(0, 0)][0], i);
            assert_eq!(Duration::from(frame.delay()), Duration::from_millis(50));
        }
        assert!(stream.next_frame().unwrap().is_none());
    }
    let once = gif(2, None);
    let mut stream = Stream::open(&once).unwrap().unwrap();
    assert!(stream.next_frame().unwrap().is_some());
    assert!(stream.next_frame().unwrap().is_some());
    assert!(stream.next_frame().unwrap().is_none());
    assert!(Stream::open(&gif(1, None)).unwrap().is_none());
}

#[test]
fn a_one_frame_apng_with_infinite_repeats_has_no_next_frame() {
    let bytes = apng(1, 0);
    let mut stream = Stream::open(&bytes).unwrap().unwrap();
    assert!(stream.next_frame().unwrap().is_some());
    assert!(stream.next_frame().unwrap().is_none());
}

#[test]
fn a_thousand_frames_only_decode_one_ahead() {
    let bytes = gif(1000, None);
    let mut stream = Stream::open(&bytes).unwrap().unwrap();
    let mut shown = stream.next_frame().unwrap().unwrap();
    for i in 1..1000 {
        let next = stream.next_frame().unwrap().unwrap();
        assert_eq!(stream.decoded, i + 1);
        assert_eq!(shown.buffer().len() + next.buffer().len(), 2 * 2 * 4);
        assert_eq!(next.buffer()[(0, 0)][0], i as u8);
        shown = next;
    }
    assert!(stream.next_frame().unwrap().is_none());
}

#[test]
fn slow_frames_must_be_consecutive_and_report_a_notice() {
    let mut slow = SlowFrames::default();
    let over = Duration::from_millis(1001);
    for time in [over, over, Duration::from_secs(1), over, over] {
        slow.record(time).unwrap();
    }
    let failure = slow.record(over).unwrap_err();
    assert!(failure.said("waves").in_english().contains("stopped"));
}

#[test]
fn clock_keeps_the_file_speed_drops_frames_and_restarts_from_late_delivery() {
    let ms = Duration::from_millis;
    let mut cadence = Cadence::default();
    let mut clock = Clock::default();
    let now = Instant::now();
    clock.shown(now, cadence.after(ms(80)).unwrap());
    assert_eq!(clock.due(), Some(now + ms(80)));
    clock.shown(now + ms(120), cadence.after(ms(50)).unwrap());
    assert_eq!(clock.due(), Some(now + ms(170)));
    let mut elapsed = Duration::ZERO;
    let mut shown = Vec::new();
    for index in 0..100 {
        if let Some(wait) = cadence.after(ms(10)) {
            assert!(wait.as_secs_f64() >= 1. / 30.);
            elapsed += wait;
            shown.push(index);
        }
    }
    assert_eq!(shown.len(), 30);
    assert_eq!(&shown[..4], &[0, 3, 6, 10]);
    assert!(elapsed.abs_diff(ms(1000)) < Duration::from_micros(1));
}

#[test]
fn paused_clocks_never_wake_and_resume_with_time_remaining() {
    let mut clock = Clock::default();
    let now = Instant::now();
    let ms = Duration::from_millis;
    assert_eq!(clock.due(), None);
    clock.shown(now, ms(90));
    clock.pause(now + ms(30));
    assert_eq!(clock.due(), None);
    clock.resume(now + ms(500));
    assert_eq!(clock.due(), Some(now + ms(560)));
}

#[test]
fn a_worker_waits_for_consumption_and_exits_when_its_window_closes() {
    use super::super::tests::{picture, remove};
    use crate::config::layout_files::{ReadPicture, read};
    use std::sync::{Arc, mpsc};
    let key = picture("long-animation");
    std::fs::write(std::env::temp_dir().join(&key.source.path), gif(1000, Some(Repeat::Infinite))).unwrap();
    let ReadPicture::Bytes(stamp, _) = read(&key.folder, &key.source.path, None).unwrap() else { unreachable!() };
    let request = reader::Request { key: key.clone(), stamp, side: 2, cadence: Cadence::default() };
    let (send, ready) = mpsc::channel();
    let wake = move || {
        send.send(()).unwrap();
    };
    let reader = reader::Reader::start(request, wake, Arc::new(())).unwrap();
    let now = Instant::now();
    let receive = || {
        reader
            .poll(now, now)
            .unwrap_or_else(|| {
                ready.recv_timeout(Duration::from_secs(10)).unwrap();
                reader.poll(now, now).unwrap()
            })
            .unwrap()
            .unwrap()
    };
    let mut shown = receive();
    remove(&key);
    for index in 2..=1000 {
        assert!(reader.poll(now, now + Duration::from_secs(1)).is_none());
        reader.advance().unwrap();
        let next = receive();
        assert_eq!(next.batch.levels[0][(0, 0)][0], (index % 1000) as u8);
        // Both 2×1 images include one 1×1 mip level.
        assert_eq!(shown.batch.bytes() + next.batch.bytes(), 24);
        shown = next;
    }
    drop(reader);
    assert_eq!(ready.recv_timeout(Duration::from_secs(10)), Err(mpsc::RecvTimeoutError::Disconnected));
}

#[test]
fn animation_textures_are_bounded_even_on_a_large_device() {
    let mut bytes = Vec::new();
    let mut gif = GifEncoder::new(&mut bytes);
    for i in 0..2 {
        gif.encode_frame(Frame::new(RgbaImage::from_pixel(2048, 2, Rgba([i, 0, 0, 255])))).unwrap();
    }
    drop(gif);
    let pixels = decode::decode(&bytes, 4096).unwrap();
    assert_eq!(pixels.original, [2048., 2.]);
    assert_eq!(pixels.pixels.width(), 1920);
    bytes[6..8].copy_from_slice(&u16::MAX.to_le_bytes());
    assert!(Stream::open(&bytes).is_err());
}
