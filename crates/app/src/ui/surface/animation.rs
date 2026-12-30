//! Normal redraws take precedence. A picture-only redraw leaves input,
//! measurement, terminal resizes and the cursor blink deadline untouched.
use super::App;
use std::time::Instant;

impl App {
    pub(in crate::ui) fn redraw_requested(&mut self) {
        let dirty = std::mem::take(&mut self.ui_mut().frame_asked);
        let requested = std::mem::take(&mut self.ui_mut().dressing.playback.requested);
        // The display server alone can report an uncovered window on X11.
        if !dirty && !requested {
            self.because("the display server (exposed)");
        }
        if self.ui().occluded {
            return;
        }
        if !self.workspace.win().window_shown {
            self.note_shown();
        }
        let ui = self.ui();
        if dirty || !requested || ui.frame_due.is_some() || ui.drawn != self.workspace.version {
            self.draw_normal_frame();
        } else if !self.picture_only_frame() {
            self.frame();
        }
    }

    fn draw_normal_frame(&mut self) {
        // A normal frame spends the upload allowance on pending assets first.
        if self.ui().dressing.playback.playing && !self.assets.uploading() {
            self.advance_animation();
        }
        self.frame();
    }

    fn picture_only_frame(&mut self) -> bool {
        #[cfg(feature = "harness")]
        let before = self.ui().picture_frames.scene_builds;
        let Some(_stepped) = self.advance_animation() else { return false };
        if !self.replay_animation() {
            return false;
        }
        #[cfg(feature = "harness")]
        if _stepped {
            let counts = &mut self.ui_mut().picture_frames;
            counts.animation_builds += counts.scene_builds - before;
            counts.consecutive_replays += 1;
        }
        true
    }

    // None means the scene needs a normal redraw. A partial upload still
    // presents the previous frame to get the next compositor callback.
    fn advance_animation(&mut self) -> Option<bool> {
        if !self.workspace.win().window_shown {
            return None;
        }
        let ui = self.wins.get_mut(&self.ui_current)?;
        let before = ui.dressing.problem_count();
        let stepped = ui.dressing.step(Instant::now(), &mut self.assets, self.gpu.as_mut()?);
        #[cfg(feature = "harness")]
        if stepped {
            ui.picture_frames.animation_steps += 1;
        }
        if before != ui.dressing.problem_count() {
            self.list_problems();
            return None;
        }
        Some(stepped)
    }

    fn replay_animation(&mut self) -> bool {
        let Some(ui) = self.wins.get_mut(&self.ui_current) else { return false };
        let Some(gpu) = self.gpu.as_mut() else { return false };
        let Some(frame) = &ui.dressing.playback.frame else { return false };
        let Some(surface) = &mut ui.surface else { return false };
        let Some(texture) = surface.acquire(gpu) else { return true };
        let view = texture.texture.create_view(&Default::default());
        if !gpu.replay(frame, &view) {
            ui.dressing.playback.frame =
                Some(gpu.moving_frame(&ui.scene, &mut self.fonts, &view, &ui.dressing.playback.players));
        }
        surface.window.pre_present_notify();
        gpu.queue.present(texture);
        true
    }
}
