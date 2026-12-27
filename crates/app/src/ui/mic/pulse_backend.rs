//! Linux microphone capture using the pure-Rust MIT `pulseaudio` crate
//! (speaks PulseAudio native protocol to PipeWire-pulse or PulseAudio).

use super::codec::MicEncoder;
use super::{CaptureArgs, CaptureEvent, CaptureMode, CapturedFrame, InputDevice, LEVEL_INTERVAL};
use bytes::Bytes;
use futures_util::AsyncReadExt as _;
use pulseaudio::protocol::stream::{BufferAttr, StreamFlags};
use pulseaudio::protocol::{ChannelMap, ChannelPosition, RecordStreamParams, SampleFormat, SampleSpec};
use std::ffi::CString;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use yori_proto::mic::{MIC_FRAME_SAMPLES, MIC_SAMPLE_RATE};

const FRAME_BYTES: usize = MIC_FRAME_SAMPLES * 2;
const OPEN_TIMEOUT: Duration = Duration::from_secs(2);
const CLOSE_TIMEOUT: Duration = Duration::from_millis(500);

pub(super) fn list_devices() -> Vec<InputDevice> {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
        return Vec::new();
    };
    rt.block_on(async {
        let Ok(client) = pulseaudio::Client::from_env(c"yori-app-devices") else { return Vec::new() };
        let default_name = client.server_info().await.ok().and_then(|s| s.default_source_name);
        let Ok(sources) = client.list_sources().await else { return Vec::new() };
        sources
            .into_iter()
            .filter(|s| s.monitor_of_sink_index.is_none())
            .map(|s| {
                let id = s.name.to_string_lossy().into_owned();
                let desc = s.description.map(|d| d.to_string_lossy().into_owned()).unwrap_or_else(|| id.clone());
                let is_default = default_name.as_ref().is_some_and(|d| d == &s.name);
                InputDevice { id, name: desc, is_default }
            })
            .collect()
    })
}

pub(super) fn run(args: CaptureArgs) {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
        (args.on_event)(CaptureEvent::Failed("couldn't start audio runtime".into()));
        return;
    };
    rt.block_on(run_async(args));
}

async fn run_async(mut args: CaptureArgs) {
    let Some((stream, mut buf)) = open_record_stream(args.device_id.as_deref(), &*args.on_event).await else { return };
    let Ok(mut encoder) = MicEncoder::new(MIC_SAMPLE_RATE) else {
        (args.on_event)(CaptureEvent::Failed("couldn't start Opus encoder".into()));
        return;
    };
    let mut pending = Vec::with_capacity(FRAME_BYTES * 2);
    let mut scratch = vec![0u8; FRAME_BYTES];
    let last_level = Instant::now().checked_sub(LEVEL_INTERVAL).unwrap_or_else(Instant::now);
    let mut state = PumpState { seq: 0, last_level, mode: args.mode, audio_tx: args.audio_tx };
    while !args.stop.load(Ordering::Acquire) {
        // Cancel-safe single `read` into `scratch`, then drain exact 20 ms
        // frames from `pending` so s16le sample boundaries are never misaligned.
        let got = tokio::select! {
            biased;
            _ = args.stop_rx.changed() => break,
            res = buf.read(&mut scratch) => res,
        };
        match got {
            Ok(0) | Err(_) => {
                report_stream_error(args.device_id.as_deref(), "microphone stream ended unexpectedly", &*args.on_event);
                break;
            }
            Ok(n) => {
                pending.extend_from_slice(&scratch[..n]);
                while pending.len() >= FRAME_BYTES {
                    let frame: Vec<u8> = pending.drain(..FRAME_BYTES).collect();
                    pump_raw(&mut encoder, &frame, &mut state, &*args.on_event);
                }
            }
        }
    }
    let _ = tokio::time::timeout(CLOSE_TIMEOUT, stream.delete()).await;
}

async fn open_record_stream(
    device_id: Option<&str>,
    on_event: &(dyn Fn(CaptureEvent) + Send),
) -> Option<(pulseaudio::RecordStream, pulseaudio::RecordBuffer)> {
    let client = match pulseaudio::Client::from_env(c"yori-app") {
        Ok(c) => c,
        Err(e) => {
            on_event(CaptureEvent::Failed(format!("couldn't connect to host audio server: {e}")));
            return None;
        }
    };
    let params = RecordStreamParams {
        source_name: device_id.and_then(|s| CString::new(s).ok()),
        sample_spec: SampleSpec { format: SampleFormat::S16Le, channels: 1, sample_rate: MIC_SAMPLE_RATE },
        channel_map: ChannelMap::new([ChannelPosition::Mono]),
        buffer_attr: BufferAttr {
            max_length: (FRAME_BYTES * 4) as u32,
            fragment_size: FRAME_BYTES as u32,
            ..Default::default()
        },
        flags: StreamFlags { adjust_latency: true, ..Default::default() },
        ..Default::default()
    };
    let buf = pulseaudio::RecordBuffer::new(FRAME_BYTES * 8);
    match tokio::time::timeout(OPEN_TIMEOUT, client.create_record_stream(params, buf.as_record_sink())).await {
        Ok(Ok(stream)) => Some((stream, buf)),
        Ok(Err(e)) => {
            report_stream_error(device_id, &format!("couldn't open microphone: {e}"), on_event);
            None
        }
        Err(_) => {
            on_event(CaptureEvent::Failed("timed out opening host audio stream".into()));
            None
        }
    }
}

fn report_stream_error(device_id: Option<&str>, fallback: &str, on_event: &(dyn Fn(CaptureEvent) + Send)) {
    if let Some(id) = device_id {
        on_event(CaptureEvent::DeviceLost(id.to_string()));
    } else {
        on_event(CaptureEvent::Failed(fallback.to_string()));
    }
}

struct PumpState {
    seq: u32,
    last_level: Instant,
    mode: CaptureMode,
    audio_tx: Option<mpsc::Sender<CapturedFrame>>,
}

fn pump_raw(encoder: &mut MicEncoder, raw: &[u8], state: &mut PumpState, on_event: &(dyn Fn(CaptureEvent) + Send)) {
    let mono: Vec<f32> = raw.as_chunks::<2>().0.iter().map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0).collect();
    let Ok(frames) = encoder.push_mono(&mono) else { return };
    for (pkt, rms) in frames {
        let now = Instant::now();
        if state.mode == CaptureMode::Stream
            && let Some(tx) = &state.audio_tx
        {
            let _ = tx.try_send(CapturedFrame { seq: state.seq, payload: Bytes::from(pkt), captured_at: now });
        }
        state.seq = state.seq.wrapping_add(1);
        if now.duration_since(state.last_level) >= LEVEL_INTERVAL {
            on_event(CaptureEvent::Level(rms));
            state.last_level = now;
        }
    }
}
