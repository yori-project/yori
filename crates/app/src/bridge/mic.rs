//! Bridge-side microphone streaming forwarder (M10i T10i.5): takes encoded
//! 20 ms Opus frames from the dedicated capture thread and forwards them
//! directly into the currently active [`yori_client::MicSession`] without
//! crossing the UI thread.

use crate::model::layout::PaneId;
use crate::ui::mic::CapturedFrame;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use yori_client::mic::MicSession;

/// Shared active microphone session slot between the bridge carrier and the
/// audio-frame forwarder task. Guarded by a monotonic generation counter so a
/// stale `MicStart` reply can never overwrite a newer pane or closed mic.
#[derive(Clone, Default)]
pub(super) struct ActiveMic {
    slot: Arc<Mutex<Option<(PaneId, MicSession)>>>,
    generation: Arc<AtomicU64>,
}

impl ActiveMic {
    /// Clear any active session immediately and reserve a fresh generation for a
    /// new in-flight `MicStart`.
    pub(super) fn begin_start(&self) -> u64 {
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        *self.slot.lock().unwrap() = None;
        generation
    }

    /// Install a newly authorized `MicSession` for `pane` only if `generation` is
    /// still the latest generation (prevents stale start replies from bleeding
    /// audio into a previously focused pane).
    pub(super) fn set_if_current(&self, generation: u64, pane: PaneId, session: MicSession) -> bool {
        let mut guard = self.slot.lock().unwrap();
        if self.generation.load(Ordering::Acquire) != generation {
            return false;
        }
        *guard = Some((pane, session));
        true
    }

    /// Clear the active session if it belongs to `pane` (immediate cutoff).
    pub(super) fn clear_pane(&self, pane: PaneId) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        let mut guard = self.slot.lock().unwrap();
        if guard.as_ref().is_some_and(|(p, _)| *p == pane) {
            *guard = None;
        }
    }

    /// Clear any active session immediately.
    pub(super) fn clear_all(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        *self.slot.lock().unwrap() = None;
    }

    /// Spawn the background task forwarding captured Opus frames straight to
    /// the active `MicSession`.
    pub(super) fn spawn_forwarder(&self, mut audio_rx: mpsc::Receiver<CapturedFrame>) -> tokio::task::JoinHandle<()> {
        let slot = self.slot.clone();
        tokio::spawn(async move {
            while let Some(frame) = audio_rx.recv().await {
                let guard = slot.lock().unwrap();
                if let Some((_, session)) = guard.as_ref() {
                    let _ = session.send(frame.seq, frame.payload, frame.captured_at);
                }
            }
        })
    }
}
