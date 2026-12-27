//! macOS (CoreAudio) and Windows (WASAPI) microphone capture via `cpal 0.18`.

use super::codec::{MicEncoder, downmix_mono};
use super::{CaptureArgs, CaptureEvent, CaptureMode, CapturedFrame, InputDevice, LEVEL_INTERVAL};
use bytes::Bytes;
use cpal::traits::{DeviceTrait as _, HostTrait as _, StreamTrait as _};
use cpal::{ErrorKind, SampleFormat};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

type EventCb = Arc<Mutex<Box<dyn Fn(CaptureEvent) + Send>>>;

struct StreamContext {
    device_id: Option<String>,
    mode: CaptureMode,
    audio_tx: Option<mpsc::Sender<CapturedFrame>>,
    stop: Arc<AtomicBool>,
    cb: EventCb,
}

pub(super) fn list_devices() -> Vec<InputDevice> {
    let host = cpal::default_host();
    let default_name = host.default_input_device().and_then(|d| d.description().ok()).map(|d| d.name().to_string());
    let Ok(devices) = host.input_devices() else { return Vec::new() };
    devices
        .filter_map(|d| {
            let name = d.description().ok()?.name().to_string();
            let is_default = default_name.as_deref() == Some(name.as_str());
            Some(InputDevice { id: name.clone(), name, is_default })
        })
        .collect()
}

pub(super) fn run(args: CaptureArgs) {
    if macos_mic_permission_denied() {
        (args.on_event)(CaptureEvent::PermissionDenied);
        return;
    }
    let ctx = StreamContext {
        device_id: args.device_id,
        mode: args.mode,
        audio_tx: args.audio_tx,
        stop: args.stop,
        cb: Arc::new(Mutex::new(args.on_event)),
    };
    let mut seq = 0u32;
    while !ctx.stop.load(Ordering::Acquire) {
        let reopen = Arc::new(AtomicBool::new(false));
        let Some(next_seq) = run_one_stream(&ctx, seq, &reopen) else { return };
        seq = next_seq;
        // System-default hot-swap (e.g. AirPods connect/disconnect): reopen new default.
        if ctx.device_id.is_none() && reopen.load(Ordering::Acquire) && !ctx.stop.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(120));
            continue;
        }
        return;
    }
}

fn run_one_stream(ctx: &StreamContext, start_seq: u32, reopen: &Arc<AtomicBool>) -> Option<u32> {
    let device = select_device(ctx.device_id.as_deref(), &ctx.cb)?;
    let Ok(config) = device.default_input_config() else {
        emit(&ctx.cb, CaptureEvent::Failed("couldn't read microphone config".into()));
        return None;
    };
    let Ok(encoder) = MicEncoder::new(config.sample_rate()) else {
        emit(&ctx.cb, CaptureEvent::Failed("couldn't start Opus encoder".into()));
        return None;
    };
    let state = Arc::new(Mutex::new(EncodeState {
        encoder,
        seq: start_seq,
        last_level: Instant::now().checked_sub(LEVEL_INTERVAL).unwrap_or_else(Instant::now),
        mode: ctx.mode,
        audio_tx: ctx.audio_tx.clone(),
        cb: ctx.cb.clone(),
    }));
    let stream = build_stream(&device, &config, state.clone(), ctx, reopen)?;
    if let Err(err) = stream.play() {
        report_open_error(&err, ctx.device_id.as_deref(), &ctx.cb);
        return None;
    }
    while !ctx.stop.load(Ordering::Acquire) && !reopen.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(25));
    }
    drop(stream);
    Some(state.lock().map(|g| g.seq).unwrap_or(start_seq))
}

fn select_device(device_id: Option<&str>, cb: &EventCb) -> Option<cpal::Device> {
    let host = cpal::default_host();
    match device_id {
        Some(want) => {
            let found = host
                .input_devices()
                .ok()
                .and_then(|mut it| it.find(|d| d.description().ok().is_some_and(|desc| desc.name() == want)));
            if found.is_none() {
                emit(cb, CaptureEvent::DeviceLost(want.to_string()));
            }
            found
        }
        None => {
            let found = host.default_input_device();
            if found.is_none() {
                emit(cb, CaptureEvent::Failed("no microphone found on this machine".into()));
            }
            found
        }
    }
}

fn build_stream(
    device: &cpal::Device,
    config: &cpal::SupportedStreamConfig,
    state: Arc<Mutex<EncodeState>>,
    ctx: &StreamContext,
    reopen: &Arc<AtomicBool>,
) -> Option<cpal::Stream> {
    let err_fn = make_error_callback(ctx.stop.clone(), reopen.clone(), ctx.device_id.clone(), ctx.cb.clone());
    let stream_cfg: cpal::StreamConfig = config.clone().into();
    match build_typed_stream(device, config.sample_format(), stream_cfg, state, err_fn) {
        Ok(Some(stream)) => Some(stream),
        Ok(None) => {
            emit(&ctx.cb, CaptureEvent::Failed(format!("unsupported microphone format: {:?}", config.sample_format())));
            None
        }
        Err(err) => {
            report_open_error(&err, ctx.device_id.as_deref(), &ctx.cb);
            None
        }
    }
}

fn make_error_callback(
    stop: Arc<AtomicBool>,
    reopen: Arc<AtomicBool>,
    pinned_id: Option<String>,
    cb: EventCb,
) -> impl FnMut(cpal::Error) + Send + 'static {
    move |err: cpal::Error| match err.kind() {
        ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied => {}
        ErrorKind::StreamInvalidated | ErrorKind::DeviceNotAvailable if pinned_id.is_none() => {
            reopen.store(true, Ordering::Release);
        }
        ErrorKind::PermissionDenied => {
            stop.store(true, Ordering::Release);
            emit(&cb, CaptureEvent::PermissionDenied);
        }
        _ => {
            stop.store(true, Ordering::Release);
            let ev = match &pinned_id {
                Some(id) => CaptureEvent::DeviceLost(id.clone()),
                None => CaptureEvent::Failed(format!("microphone error: {err}")),
            };
            emit(&cb, ev);
        }
    }
}

fn build_typed_stream(
    device: &cpal::Device,
    format: SampleFormat,
    cfg: cpal::StreamConfig,
    state: Arc<Mutex<EncodeState>>,
    err_fn: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<Option<cpal::Stream>, cpal::Error> {
    let ch = cfg.channels as usize;
    match format {
        SampleFormat::F32 => {
            device.build_input_stream(cfg, move |d: &[f32], _| push_samples(&state, d, ch), err_fn, None).map(Some)
        }
        SampleFormat::I16 => device
            .build_input_stream(
                cfg,
                move |d: &[i16], _| {
                    let f: Vec<f32> = d.iter().map(|&s| f32::from(s) / 32768.0).collect();
                    push_samples(&state, &f, ch);
                },
                err_fn,
                None,
            )
            .map(Some),
        SampleFormat::I32 => device
            .build_input_stream(
                cfg,
                move |d: &[i32], _| {
                    let f: Vec<f32> = d.iter().map(|&s| (s as f64 / 2_147_483_648.0) as f32).collect();
                    push_samples(&state, &f, ch);
                },
                err_fn,
                None,
            )
            .map(Some),
        SampleFormat::U16 => device
            .build_input_stream(
                cfg,
                move |d: &[u16], _| {
                    let f: Vec<f32> = d.iter().map(|&s| (f32::from(s) - 32768.0) / 32768.0).collect();
                    push_samples(&state, &f, ch);
                },
                err_fn,
                None,
            )
            .map(Some),
        _ => Ok(None),
    }
}

fn report_open_error(err: &cpal::Error, pinned_id: Option<&str>, cb: &EventCb) {
    let ev = match err.kind() {
        ErrorKind::PermissionDenied => CaptureEvent::PermissionDenied,
        ErrorKind::DeviceNotAvailable => match pinned_id {
            Some(id) => CaptureEvent::DeviceLost(id.to_string()),
            None => CaptureEvent::Failed(err.to_string()),
        },
        _ => CaptureEvent::Failed(err.to_string()),
    };
    emit(cb, ev);
}

fn emit(cb: &EventCb, ev: CaptureEvent) {
    if let Ok(guard) = cb.lock() {
        (guard)(ev);
    }
}

/// On macOS, CoreAudio opens capture even when TCC denied access (feeding
/// silent zeroes). Check `AVCaptureDevice.authorizationStatusForMediaType:`
/// up front so denied permission surfaces immediately as `PermissionDenied`.
#[cfg(target_os = "macos")]
fn macos_mic_permission_denied() -> bool {
    use objc2::msg_send;
    use objc2::runtime::AnyClass;
    use objc2_foundation::NSString;
    let Some(cls) = AnyClass::get(c"AVCaptureDevice") else { return false };
    let media_type = NSString::from_str("soun");
    let status: isize = unsafe { msg_send![cls, authorizationStatusForMediaType: &*media_type] };
    status == 1 || status == 2
}

#[cfg(not(target_os = "macos"))]
fn macos_mic_permission_denied() -> bool {
    false
}

struct EncodeState {
    encoder: MicEncoder,
    seq: u32,
    last_level: Instant,
    mode: CaptureMode,
    audio_tx: Option<mpsc::Sender<CapturedFrame>>,
    cb: EventCb,
}

fn push_samples(state: &Arc<Mutex<EncodeState>>, interleaved: &[f32], channels: usize) {
    let mono = downmix_mono(interleaved, channels);
    let Ok(mut guard) = state.lock() else { return };
    let Ok(frames) = guard.encoder.push_mono(&mono) else { return };
    for (pkt, rms) in frames {
        let now = Instant::now();
        if guard.mode == CaptureMode::Stream
            && let Some(tx) = &guard.audio_tx
        {
            let _ = tx.try_send(CapturedFrame { seq: guard.seq, payload: Bytes::from(pkt), captured_at: now });
        }
        guard.seq = guard.seq.wrapping_add(1);
        if now.duration_since(guard.last_level) >= LEVEL_INTERVAL {
            emit(&guard.cb, CaptureEvent::Level(rms));
            guard.last_level = now;
        }
    }
}
