//! Shared progress bar for long-running downloads and setup operations
//! (Mac Sandbox base image / VM boot, Browser Chromium runtime install).

use crate::model::layout::Rect;
use crate::model::theme::UiColours;
use crate::ui::scene::{Scene, over};
use std::sync::OnceLock;
use std::time::Instant;

const SWEEP_MS: f32 = 1600.0;

/// Draw a rounded horizontal progress bar inside `rect`.
///
/// When `fraction` is `Some(f)` (`0.0..=1.0`), fills determinately from the
/// left; when `None`, animates a smooth sweeping accent pill across the track
/// driven by `now`.
pub(crate) fn draw_progress_bar(s: &mut Scene, rect: Rect, ui: &UiColours, fraction: Option<f32>, now: Instant) {
    if rect.w <= 2.0 || rect.h <= 0.0 {
        return;
    }
    let radius = rect.h / 2.0;
    let track = over(ui.text.with_alpha(0.11), ui.pane);
    s.rect(rect, track, radius);

    match fraction {
        Some(frac) => {
            let clamped = frac.clamp(0.0, 1.0);
            let fill_w = (rect.w * clamped).max(rect.h).min(rect.w);
            s.rect(Rect::new(rect.x, rect.y, fill_w, rect.h), ui.accent, radius);
        }
        None => {
            let pill_w = (rect.w * 0.30).clamp(28.0, 96.0).min(rect.w);
            let travel = (rect.w - pill_w).max(0.0);
            let t = sweep_position(now);
            let x = rect.x + travel * t;
            s.rect(Rect::new(x, rect.y, pill_w, rect.h), ui.accent.with_alpha(0.85), radius);
        }
    }
}

fn sweep_position(now: Instant) -> f32 {
    static START: OnceLock<Instant> = OnceLock::new();
    let start = *START.get_or_init(|| now);
    let phase = (now.duration_since(start).as_millis() as f32 % SWEEP_MS) / SWEEP_MS;
    // Smooth cosine ease back and forth in 0.0..=1.0.
    0.5 - 0.5 * (phase * std::f32::consts::TAU).cos()
}
