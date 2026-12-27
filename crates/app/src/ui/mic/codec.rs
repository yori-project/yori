//! App-side microphone audio pipeline: mono downmix, band-limited resampling
//! to 48 kHz (`rubato`), Opus CBR 24 kbit/s 20 ms mono encoding (`DTX = 0`),
//! and RMS level metering (M10i T10i.4).

use audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Async, FixedAsync, Resampler as _, SincInterpolationParameters, SincInterpolationType, WindowFunction};
use unsafe_libopus::{
    OPUS_APPLICATION_VOIP, OPUS_OK, OPUS_SET_BITRATE_REQUEST, OPUS_SET_DTX_REQUEST, OPUS_SET_VBR_REQUEST,
    OpusEncoder as RawOpusEncoder, opus_encode, opus_encoder_create, opus_encoder_ctl, opus_encoder_destroy,
};
use yori_proto::mic::{MAX_MIC_AUDIO_PAYLOAD, MIC_FRAME_SAMPLES, MIC_SAMPLE_RATE};

const MIC_BITRATE_BPS: i32 = 24_000;

/// Encodes arbitrary-rate mono PCM into 20 ms Opus CBR 24 kbit/s packets at
/// 48 kHz mono with `DTX = 0`, returning encoded packets plus per-frame RMS.
pub struct MicEncoder {
    resampler: Option<Async<f32>>,
    in_chunk: usize,
    pending_in: Vec<f32>,
    pending_48k: Vec<f32>,
    opus: OpusEncoder48k,
}

impl MicEncoder {
    /// Create a new encoder expecting mono PCM at `in_rate` Hz.
    pub fn new(in_rate: u32) -> Result<Self, String> {
        if !(8_000..=192_000).contains(&in_rate) {
            return Err(format!("unsupported capture sample rate {in_rate}"));
        }
        let in_chunk = ((in_rate as usize) / 50).max(160);
        let resampler = if in_rate == MIC_SAMPLE_RATE {
            None
        } else {
            let params = SincInterpolationParameters {
                sinc_len: 128,
                f_cutoff: Some(0.95),
                interpolation: SincInterpolationType::Cubic,
                oversampling_factor: 128,
                window: WindowFunction::BlackmanHarris2,
            };
            let ratio = f64::from(MIC_SAMPLE_RATE) / f64::from(in_rate);
            let r = Async::new_sinc(ratio, 1.0, &params, in_chunk, 1, FixedAsync::Input).map_err(|e| e.to_string())?;
            Some(r)
        };
        Ok(Self {
            resampler,
            in_chunk,
            pending_in: Vec::with_capacity(in_chunk * 2),
            pending_48k: Vec::with_capacity(MIC_FRAME_SAMPLES * 2),
            opus: OpusEncoder48k::new()?,
        })
    }

    /// Push mono `f32` samples in `-1.0..=1.0`, returning `(opus_packet, rms)`
    /// for each complete 20 ms frame produced.
    pub fn push_mono(&mut self, samples: &[f32]) -> Result<Vec<(Vec<u8>, f32)>, String> {
        if let Some(resampler) = &mut self.resampler {
            self.pending_in.extend_from_slice(samples);
            while self.pending_in.len() >= self.in_chunk {
                let block: Vec<f32> = self.pending_in.drain(..self.in_chunk).collect();
                let in_buf = InterleavedSlice::new(&block, 1, self.in_chunk).map_err(|e| e.to_string())?;
                let mut out_vec = vec![0.0f32; resampler.output_frames_max()];
                let mut out_buf = InterleavedSlice::new_mut(&mut out_vec, 1, resampler.output_frames_max())
                    .map_err(|e| e.to_string())?;
                let (_, written) =
                    resampler.process_into_buffer(&in_buf, &mut out_buf, None).map_err(|e| e.to_string())?;
                self.pending_48k.extend_from_slice(&out_vec[..written]);
            }
        } else {
            self.pending_48k.extend_from_slice(samples);
        }
        let mut frames = Vec::new();
        let mut pcm_i16 = [0i16; MIC_FRAME_SAMPLES];
        while self.pending_48k.len() >= MIC_FRAME_SAMPLES {
            let mut sum_sq = 0.0f64;
            for (dst, sample) in pcm_i16.iter_mut().zip(self.pending_48k.drain(..MIC_FRAME_SAMPLES)) {
                let s = sample.clamp(-1.0, 1.0);
                sum_sq += f64::from(s) * f64::from(s);
                *dst = (s * 32767.0).round() as i16;
            }
            let rms = ((sum_sq / MIC_FRAME_SAMPLES as f64).sqrt() as f32).clamp(0.0, 1.0);
            let packet = self.opus.encode(&pcm_i16)?;
            frames.push((packet, rms));
        }
        Ok(frames)
    }
}

/// Downmix interleaved multi-channel `f32` samples to mono.
pub fn downmix_mono(interleaved: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return interleaved.to_vec();
    }
    let scale = 1.0 / channels as f32;
    interleaved.chunks_exact(channels).map(|frame| frame.iter().sum::<f32>() * scale).collect()
}

struct OpusEncoder48k {
    raw: *mut RawOpusEncoder,
}

// SAFETY: `OpusEncoder` has no thread-local state and is only accessed via `&mut`.
unsafe impl Send for OpusEncoder48k {}

impl OpusEncoder48k {
    fn new() -> Result<Self, String> {
        let mut err = 0;
        let raw = unsafe { opus_encoder_create(MIC_SAMPLE_RATE as i32, 1, OPUS_APPLICATION_VOIP, &mut err) };
        if err != OPUS_OK || raw.is_null() {
            return Err(format!("opus_encoder_create failed with code {err}"));
        }
        unsafe {
            let rc1 = opus_encoder_ctl!(raw, OPUS_SET_BITRATE_REQUEST, MIC_BITRATE_BPS);
            let rc2 = opus_encoder_ctl!(raw, OPUS_SET_VBR_REQUEST, 0i32);
            let rc3 = opus_encoder_ctl!(raw, OPUS_SET_DTX_REQUEST, 0i32);
            if rc1 != OPUS_OK || rc2 != OPUS_OK || rc3 != OPUS_OK {
                opus_encoder_destroy(raw);
                return Err(format!("opus_encoder_ctl failed ({rc1}, {rc2}, {rc3})"));
            }
        }
        Ok(Self { raw })
    }

    fn encode(&mut self, pcm: &[i16; MIC_FRAME_SAMPLES]) -> Result<Vec<u8>, String> {
        let mut out = vec![0u8; MAX_MIC_AUDIO_PAYLOAD];
        let written = unsafe {
            opus_encode(self.raw, pcm.as_ptr(), MIC_FRAME_SAMPLES as i32, out.as_mut_ptr(), out.len() as i32)
        };
        if written <= 0 {
            return Err(format!("opus_encode failed with code {written}"));
        }
        out.truncate(written as usize);
        Ok(out)
    }
}

impl Drop for OpusEncoder48k {
    fn drop(&mut self) {
        unsafe { opus_encoder_destroy(self.raw) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_48k_and_resampled_44k1_into_cbr_opus_frames() {
        let mut enc48 = MicEncoder::new(48_000).unwrap();
        let tone48: Vec<f32> = (0..MIC_FRAME_SAMPLES * 3)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0).sin() * 0.5)
            .collect();
        let frames = enc48.push_mono(&tone48).unwrap();
        assert_eq!(frames.len(), 3);
        for (pkt, rms) in frames {
            assert!((40..=80).contains(&pkt.len()), "CBR 24kbps 20ms packet should be ~60 bytes, got {}", pkt.len());
            assert!(rms > 0.25 && rms < 0.5, "expected ~0.35 RMS, got {rms}");
        }

        let mut enc44 = MicEncoder::new(44_100).unwrap();
        let tone44: Vec<f32> =
            (0..4410).map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 44_100.0).sin() * 0.5).collect();
        let frames44 = enc44.push_mono(&tone44).unwrap();
        assert!(frames44.len() >= 3, "expected >=3 resampled frames, got {}", frames44.len());
    }

    #[test]
    fn downmixes_stereo_to_mono() {
        let mono = downmix_mono(&[1.0, -1.0, 0.5, 0.5], 2);
        assert_eq!(mono, vec![0.0, 0.5]);
    }
}
