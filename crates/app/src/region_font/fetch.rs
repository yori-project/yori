//! Fetching a font on offer into memory, checked before anything uses it.

use super::Offered;
use crate::https;
use crate::language::Message;
use crate::language::messages::extensions as says;
use crate::language::messages::settings::font_not_expected as not_expected;
use std::io::Read as _;
use std::sync::mpsc::{RecvTimeoutError, SyncSender, sync_channel};
use std::time::Duration;

/// How long nothing may come before the download is given up.
const SILENCE: Duration = Duration::from_secs(30);
/// How much is read at a time.
const PIECE: usize = 64 * 1024;
/// How many pieces may wait to be taken.
const WAITING: usize = 4;

/// The font's bytes. `goes_on` is told how many have come each time some
/// have, and ends the download by saying no.
pub fn fetch(offered: &Offered, goes_on: impl FnMut(u64) -> bool) -> Result<Vec<u8>, Message> {
    fetch_within(offered, SILENCE, goes_on)
}

pub(super) fn fetch_within(
    offered: &Offered,
    silence: Duration,
    mut goes_on: impl FnMut(u64) -> bool,
) -> Result<Vec<u8>, Message> {
    let (send, pieces) = sync_channel(WAITING);
    let asked = offered.clone();
    // On a thread of its own, so a read that never ends is walked away from.
    let reading = std::thread::Builder::new().name("yori-app-font-read".into());
    reading.spawn(move || read(&asked, &send)).map_err(|_| says::not_downloaded())?;
    let mut font = Vec::new();
    loop {
        match pieces.recv_timeout(silence) {
            Ok(piece) => font.extend(piece?),
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => return Err(says::not_downloaded()),
        }
        if font.len() as u64 > offered.bytes {
            return Err(not_expected());
        }
        if !goes_on(font.len() as u64) {
            return Err(says::not_downloaded());
        }
    }
    if (font.len() as u64) < offered.bytes {
        return Err(says::not_downloaded());
    }
    if offered.is(&font) { Ok(font) } else { Err(not_expected()) }
}

/// Send the file's bytes as they come, until they end or nobody takes them.
fn read(offered: &Offered, send: &SyncSender<Result<Vec<u8>, Message>>) {
    let client = https::patient_client(offered.scheme);
    let url = format!("{}/{}", offered.from, offered.file);
    let get = |url: &str| client.get(url).header("User-Agent", "yori").call().map_err(|_| says::not_downloaded());
    let mut body = match https::release_asset(&url, get, says::not_downloaded) {
        Ok(answer) if answer.status() == 200 => answer.into_body().into_reader(),
        _ => {
            let _ = send.send(Err(says::not_downloaded()));
            return;
        }
    };
    loop {
        let mut piece = vec![0; PIECE];
        let read = body.read(&mut piece);
        let piece = match read {
            Ok(0) => return,
            Ok(n) => {
                piece.truncate(n);
                Ok(piece)
            }
            Err(_) => Err(says::not_downloaded()),
        };
        let failed = piece.is_err();
        if send.send(piece).is_err() || failed {
            return;
        }
    }
}
