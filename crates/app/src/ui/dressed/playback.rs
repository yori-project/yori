//! Choose players only after the last first frame arrives. Neither source
//! sorting for the reader nor the order of its replies chooses who plays.
use super::Dressing;
use crate::ui::{
    frame_pacing::Motion,
    gpu::{Frame, Gpu},
    look_assets::{Assets, GpuProxy, animation::Player},
};
use std::time::Instant;

#[derive(Default)]
pub(in crate::ui) struct Playback {
    pub players: Vec<Player>,
    pub frame: Option<Frame>,
    pub requested: bool,
    pub playing: bool,
    pub reduced: bool,
    pub notice: Option<crate::language::Said>,
    granted: usize,
}

impl Dressing {
    pub(in crate::ui) fn plan_playback(&mut self) {
        self.playback = Playback::default();
        let Some(dressed) = &self.shown else { return };
        let (pictures, notice) =
            dressed.moving_layers(|source| dressed.pictures.get(source).is_some_and(|t| t.delay.is_some()));
        self.playback.notice = notice;
        for picture in pictures {
            if let Some(key) = self.sources.iter().find(|k| k.source == picture.source) {
                let first = dressed.pictures[&picture.source].clone();
                self.playback.players.push(Player::new(picture, key.clone(), first));
            }
        }
        self.playback.granted = self.playback.players.len();
    }

    // Windows take their share in workspace order. Keep the file order
    // within each window even if a later file finishes reading first.
    pub(in crate::ui) fn allocate_playback(&mut self, slots: &mut usize, motion: Motion) -> bool {
        let granted = self.playback.players.len().min(*slots);
        *slots -= granted;
        if self.playback.granted == granted && self.playback.reduced == motion.reduced {
            return false;
        }
        self.plan_playback();
        self.playback.reduced = motion.reduced;
        self.playback.granted = granted;
        if granted < self.playback.players.len() {
            self.playback.notice = Some(crate::language::messages::layouts::animation_limit().into());
        }
        true
    }

    pub(in crate::ui) fn animation_due(
        &mut self,
        now: Instant,
        motion: Motion,
        assets: &mut Assets,
        proxy: &GpuProxy,
    ) -> Option<Instant> {
        let mut due = None;
        for player in &mut self.playback.players[..self.playback.granted] {
            if !motion.plays(player.plays) {
                player.pause(now);
                continue;
            }
            match player.schedule(now, assets, proxy) {
                Ok(Some(at)) => due = Some(due.map_or(at, |earlier: Instant| earlier.min(at))),
                Ok(None) => (),
                Err(failure) => self.problems.push(player.stop(failure)),
            }
        }
        self.playback.playing = due.is_some();
        due
    }

    pub(in crate::ui) fn step(&mut self, now: Instant, assets: &mut Assets, gpu: &mut Gpu) -> bool {
        let mut changed = false;
        let mut budget = crate::ui::look_assets::PER_FRAME;
        for player in &mut self.playback.players[..self.playback.granted] {
            match player.step(now, assets, gpu, &mut budget) {
                Ok(true) => {
                    changed = true;
                    if let Some(frame) = &mut self.playback.frame
                        && gpu.change_picture(frame, player).is_err()
                    {
                        self.problems.push(player.stop(crate::ui::look_assets::Failure::Gpu));
                    }
                }
                Ok(false) => (),
                Err(failure) => self.problems.push(player.stop(failure)),
            }
        }
        changed
    }

    pub(in crate::ui) fn problem_count(&self) -> usize {
        self.problems.len()
    }
}
