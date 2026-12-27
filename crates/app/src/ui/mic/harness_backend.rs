//! Deterministic synthetic 440 Hz capture backend for `harness` builds so
//! headless CI and S-226..S-230 test the real Opus encoder + bridge + daemon
//! audio pipeline without hardware microphones.

use super::codec::MicEncoder;
use super::{CaptureArgs, CaptureEvent, CaptureMode, CapturedFrame, InputDevice, LEVEL_INTERVAL};
use bytes::Bytes;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use yori_proto::mic::{MIC_FRAME_SAMPLES, MIC_SAMPLE_RATE};

pub(super) fn list_devices() -> Vec<InputDevice> {
    vec![
        InputDevice { id: "harness-default".into(), name: "Built-in Microphone".into(), is_default: true },
        InputDevice { id: "harness-usb".into(), name: "USB Headset".into(), is_default: false },
    ]
}

pub(super) fn run(args: CaptureArgs) {
    if !preflight(args.device_id.as_deref(), &*args.on_event) {
        return;
    }
    let Ok(mut encoder) = MicEncoder::new(MIC_SAMPLE_RATE) else {
        (args.on_event)(CaptureEvent::Failed("failed to initialize Opus encoder".into()));
        return;
    };
    let mut seq = 0u32;
    let mut sample_idx = 0u64;
    let mut last_level = Instant::now().checked_sub(LEVEL_INTERVAL).unwrap_or_else(Instant::now);
    let mut next_tick = Instant::now();
    let mut buf = vec![0.0f32; MIC_FRAME_SAMPLES];

    while !args.stop.load(Ordering::Acquire) {
        fill_sine_440(&mut buf, &mut sample_idx);
        if let Ok(frames) = encoder.push_mono(&buf) {
            emit_frames(frames, args.mode, args.audio_tx.as_ref(), &mut seq, &mut last_level, &*args.on_event);
        }
        next_tick = pace_tick(next_tick);
    }
}

fn preflight(device_id: Option<&str>, on_event: &(dyn Fn(CaptureEvent) + Send)) -> bool {
    if std::env::var_os("YORI_TEST_MIC_DENIED").is_some() {
        on_event(CaptureEvent::PermissionDenied);
        return false;
    }
    if let Some(id) = device_id
        && !list_devices().iter().any(|d| d.id == id)
    {
        on_event(CaptureEvent::DeviceLost(id.to_string()));
        return false;
    }
    true
}

fn fill_sine_440(buf: &mut [f32], sample_idx: &mut u64) {
    for dst in buf {
        let t = *sample_idx as f32 / MIC_SAMPLE_RATE as f32;
        *dst = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.45;
        *sample_idx = sample_idx.wrapping_add(1);
    }
}

fn emit_frames(
    frames: Vec<(Vec<u8>, f32)>,
    mode: CaptureMode,
    audio_tx: Option<&mpsc::Sender<CapturedFrame>>,
    seq: &mut u32,
    last_level: &mut Instant,
    on_event: &(dyn Fn(CaptureEvent) + Send),
) {
    for (pkt, rms) in frames {
        let now = Instant::now();
        if mode == CaptureMode::Stream
            && let Some(tx) = audio_tx
        {
            let _ = tx.try_send(CapturedFrame { seq: *seq, payload: Bytes::from(pkt), captured_at: now });
        }
        *seq = seq.wrapping_add(1);
        if now.duration_since(*last_level) >= LEVEL_INTERVAL {
            on_event(CaptureEvent::Level(rms));
            *last_level = now;
        }
    }
}

fn pace_tick(mut next_tick: Instant) -> Instant {
    next_tick += Duration::from_millis(20);
    if let Some(wait) = next_tick.checked_duration_since(Instant::now()) {
        std::thread::sleep(wait.min(Duration::from_millis(20)));
        next_tick
    } else {
        Instant::now()
    }
}
