//! The presented scene determines which layers can move. The file order
//! chooses among them independently of the order of decoder replies.
use super::Dressing;
use crate::language::Said;
use crate::model::look::Paint;
use crate::ui::{
    frame_pacing::Motion,
    gpu::{Frame, Gpu},
    look_assets::{
        Assets, Failure, GpuProxy,
        animation::{LIMIT, Player},
    },
    scene::{Ink, Item, Scene},
};
use std::{collections::HashSet, time::Instant};

#[derive(Default)]
pub(in crate::ui) struct Playback {
    pub players: Vec<Player>,
    pub frame: Option<Frame>,
    pub requested: bool,
    pub playing: bool,
    pub notice: Option<Said>,
    pub granted: usize,
    drawn: HashSet<usize>,
}

impl Playback {
    pub(in crate::ui) fn presented(&mut self, scene: &Scene) {
        if self.players.is_empty() {
            return;
        }
        self.drawn.clear();
        for item in &scene.items {
            if let Item::Paint(layer) = item
                && let Ink::Layer(ink) = &layer.ink
                && let Paint::Image(picture) = ink.as_ref()
            {
                self.drawn.insert(picture.position);
            }
        }
    }

    fn positions(&self) -> [Option<usize>; LIMIT] {
        let active = &self.players[..self.granted];
        std::array::from_fn(|i| active.get(i).map(|p| p.position))
    }

    pub(in crate::ui) fn pause_ungranted(&mut self, now: Instant, spare: &mut usize) {
        for player in &mut self.players[self.granted..] {
            player.pause(now, spare);
        }
    }
}

impl Dressing {
    pub(super) fn plan_playback(&mut self) {
        self.playback = Playback::default();
        let Some(dressed) = &self.shown else { return };
        let pictures = dressed.moving_layers(|source| dressed.pictures.get(source).is_some_and(|t| t.delay.is_some()));
        for picture in pictures {
            if !self.failed_players.contains(&picture.position)
                && let Some(key) = self.sources.iter().find(|k| k.source == picture.source)
            {
                let first = dressed.pictures[&picture.source].clone();
                self.playback.players.push(Player::new(picture, key.clone(), first));
            }
        }
    }

    pub(in crate::ui) fn allocate_playback(&mut self, slots: &mut usize, motion: Motion) -> bool {
        let playback = &mut self.playback;
        let before = playback.positions();
        let eligible = |p: &Player| {
            motion.plays(p.plays) && playback.drawn.contains(&p.position) && !self.failed_players.contains(&p.position)
        };
        playback.players.sort_unstable_by_key(|p| (!eligible(p), p.position));
        let demand = playback.players.partition_point(eligible);
        playback.granted = demand.min(*slots);
        *slots -= playback.granted;
        let limited = demand > playback.granted;
        let changed = before != playback.positions() || limited != playback.notice.is_some();
        if changed {
            playback.notice = limited.then(|| crate::language::messages::layouts::animation_limit().into());
        }
        changed
    }

    pub(in crate::ui) fn animation_due(
        &mut self,
        now: Instant,
        assets: &mut Assets,
        proxy: &GpuProxy,
    ) -> Option<Instant> {
        let mut due = None;
        for index in 0..self.playback.granted {
            match self.playback.players[index].schedule(now, assets, proxy) {
                Ok(Some(at)) => due = Some(due.map_or(at, |earlier: Instant| earlier.min(at))),
                Ok(None) => (),
                Err(failure) => self.stop_player(index, failure),
            }
        }
        self.playback.playing = due.is_some();
        due
    }

    pub(in crate::ui) fn step(&mut self, now: Instant, assets: &mut Assets, gpu: &mut Gpu) -> bool {
        let mut changed = false;
        let mut budget = crate::ui::look_assets::PER_FRAME;
        for index in 0..self.playback.granted {
            let player = &mut self.playback.players[index];
            match player.step(now, assets, gpu, &mut budget) {
                Ok(true) => {
                    changed = true;
                    if let Some(frame) = &mut self.playback.frame
                        && gpu.change_picture(frame, player).is_err()
                    {
                        self.stop_player(index, Failure::Gpu);
                    }
                }
                Ok(false) => (),
                Err(failure) => self.stop_player(index, failure),
            }
        }
        changed
    }

    pub(super) fn stop_player(&mut self, index: usize, failure: Failure) {
        let player = &mut self.playback.players[index];
        self.failed_players.insert(player.position);
        let problem = player.stop(failure);
        self.note_problem(problem);
    }

    pub(super) fn note_problem(&mut self, problem: Said) {
        if !self.problems.contains(&problem) {
            self.problems.push(problem);
        }
    }

    pub(in crate::ui) fn problem_count(&self) -> usize {
        self.problems.len()
    }
}
