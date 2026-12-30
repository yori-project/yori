//! A decoder lives on the thread that owns the bounded file bytes. Rewind
//! recreates that decoder, without retaining the frames of a previous play.
use super::{
    Failure,
    decode::{self, invalid},
    webp,
};
use crate::model::viewer::image::{ImageFormat, gif_frames, sniff_format};
use image::{
    AnimationDecoder, Frame, Frames, ImageDecoder,
    codecs::{gif::GifDecoder, png::PngDecoder, webp::WebPDecoder},
    metadata::{LoopCount, Orientation},
};
use std::{io::Cursor, path::Path, time::Duration};

mod player;
mod reader;
pub(in crate::ui) use player::Player;
mod timing;
use timing::{Cadence, Clock};
#[cfg(test)]
mod tests;

pub(in crate::ui) const LIMIT: usize = 4;
const SIDE: u32 = 1920;

pub(super) struct Stream<'a> {
    bytes: &'a [u8],
    frames: Frames<'a>,
    turn: Orientation,
    remaining: Option<u32>,
    decoded: usize,
}

impl<'a> Stream<'a> {
    pub(super) fn open(bytes: &'a [u8]) -> Result<Option<Self>, Failure> {
        let input = Cursor::new(bytes);
        match sniff_format(Path::new(""), bytes) {
            Some(ImageFormat::Gif) => {
                let (count, repeats) = gif_frames(bytes);
                if count < 2 {
                    return Ok(None);
                }
                let mut decoder = GifDecoder::new(input).map_err(invalid)?;
                decoder.set_limits(decode::limits()).map_err(invalid)?;
                decode::check_decoder(&decoder)?;
                let mut stream = Self::new(bytes, decoder, Orientation::NoTransforms);
                // GIF counts repetitions after the initial play. image maps
                // both an absent extension and an explicit zero to infinite.
                stream.remaining = match repeats {
                    None => Some(0),
                    Some(0) => None,
                    Some(n) => Some(u32::from(n)),
                };
                Ok(Some(stream))
            }
            Some(ImageFormat::Png) => Self::png(bytes),
            Some(ImageFormat::Webp) => Self::webp(bytes),
            _ => Ok(None),
        }
    }

    fn png(bytes: &'a [u8]) -> Result<Option<Self>, Failure> {
        let mut decoder = PngDecoder::with_limits(Cursor::new(bytes), decode::limits()).map_err(invalid)?;
        if !decoder.is_apng().map_err(invalid)? {
            return Ok(None);
        }
        decode::check_decoder(&decoder)?;
        // image exposes the animation flag but not acTL's frame count.
        let mut header = png::Decoder::new(Cursor::new(bytes));
        header.set_ignore_text_chunk(true);
        header.set_ignore_iccp_chunk(true);
        let reader = header.read_info().map_err(|_| Failure::Invalid)?;
        if reader.info().animation_control().is_none_or(|c| c.num_frames < 2) {
            return Ok(None);
        }
        let turn = decoder.orientation().map_err(invalid)?;
        Ok(Some(Self::new(bytes, decoder.apng().map_err(invalid)?, turn)))
    }

    fn webp(bytes: &'a [u8]) -> Result<Option<Self>, Failure> {
        let turn = webp::validate(bytes).ok_or(Failure::Invalid)?;
        let header = image_webp::WebPDecoder::new(Cursor::new(bytes)).map_err(|_| Failure::Invalid)?;
        if !header.is_animated() || header.num_frames() < 2 {
            return Ok(None);
        }
        let decoder = WebPDecoder::new(Cursor::new(bytes)).map_err(invalid)?;
        decode::check_decoder(&decoder)?;
        Ok(Some(Self::new(bytes, decoder, turn)))
    }

    fn new(bytes: &'a [u8], decoder: impl AnimationDecoder<'a>, turn: Orientation) -> Self {
        let remaining = match decoder.loop_count() {
            LoopCount::Finite(plays) => Some(plays.get() - 1),
            LoopCount::Infinite => None,
        };
        Self { bytes, frames: decoder.into_frames(), turn, remaining, decoded: 0 }
    }

    pub(super) fn first(&mut self, side: u32) -> Result<decode::Pixels, Failure> {
        let frame = self.next_frame()?.ok_or(Failure::Invalid)?;
        let delay = frame.delay().into();
        let mut pixels = self.scale(frame, side);
        pixels.delay = Some(delay);
        Ok(pixels)
    }

    fn scale(&self, frame: Frame, side: u32) -> decode::Pixels {
        decode::scaled(frame.into_buffer().into(), self.turn, side.min(SIDE))
    }

    fn next_frame(&mut self) -> Result<Option<Frame>, Failure> {
        if let Some(frame) = self.frames.next() {
            self.decoded += 1;
            return frame.map(Some).map_err(invalid);
        }
        // An animation header can request endless repeats of one still.
        if self.decoded < 2 || self.remaining == Some(0) {
            return Ok(None);
        }
        self.remaining = self.remaining.map(|n| n - 1);
        self.frames = Self::open(self.bytes)?.ok_or(Failure::Invalid)?.frames;
        self.decoded = 1;
        self.frames.next().transpose().map_err(invalid)
    }
}

#[derive(Default)]
struct SlowFrames(u8);

impl SlowFrames {
    const LIMIT: Duration = Duration::from_secs(1);

    fn record(&mut self, took: Duration) -> Result<(), Failure> {
        self.0 = if took > Self::LIMIT { self.0 + 1 } else { 0 };
        if self.0 >= 3 { Err(Failure::SlowAnimation) } else { Ok(()) }
    }
}
