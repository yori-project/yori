//! Only the UI owns the displayed texture. A partially uploaded replacement
//! cannot be sampled. A paused window neither requests nor polls frames.
use super::super::{Assets, Failure, GpuProxy, Key, MAX_STUCK, Texture, Upload, WAIT};
use super::{
    Cadence, Clock,
    reader::{Next, Reader, Request},
};
use crate::model::look::Plays;
use crate::ui::gpu::Gpu;
use std::{sync::Arc, time::Instant};

pub(in crate::ui) struct Player {
    pub tile: bool,
    pub position: usize,
    pub plays: Plays,
    key: Key,
    current: Arc<Texture>,
    state: State,
}

enum State {
    First,
    Running(Box<Running>),
    Finished,
}

struct Running {
    reader: Reader,
    clock: Clock,
    deadline: Instant,
    next: Option<Next>,
    upload: Option<Upload>,
}

impl Player {
    pub fn new(picture: &crate::model::look::Picture, key: Key, first: Arc<Texture>) -> Self {
        Self {
            position: picture.position,
            plays: picture.plays,
            tile: picture.fit == crate::model::look::Fit::Tile,
            key,
            current: first,
            state: State::First,
        }
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.current.view
    }

    pub fn stop(&mut self, failure: Failure) -> crate::language::Said {
        self.state = State::Finished;
        failure.said(&self.key.source.path)
    }

    pub fn pause(&mut self, now: Instant) {
        if let State::Running(active) = &mut self.state {
            active.clock.pause(now);
            active.reader.pause();
        }
    }

    pub fn schedule(
        &mut self,
        now: Instant,
        assets: &mut Assets,
        proxy: &GpuProxy,
    ) -> Result<Option<Instant>, Failure> {
        if matches!(self.state, State::First) {
            self.state = State::Running(Box::new(self.start(now, assets, proxy)?));
        }
        let State::Running(active) = &mut self.state else { return Ok(None) };
        active.clock.resume(now);
        if active.next.is_none() {
            let due = active.clock.due().ok_or(Failure::Invalid)?;
            let Some(reply) = active.reader.poll(now, due) else { return active.wait(now, assets) };
            let Some(next) = reply? else {
                self.state = State::Finished;
                return Ok(None);
            };
            active.next = Some(next);
        }
        Ok(active.clock.due())
    }

    fn start(&self, now: Instant, assets: &mut Assets, proxy: &GpuProxy) -> Result<Running, Failure> {
        let mut cadence = Cadence::default();
        let delay = self.current.delay.and_then(|d| cadence.after(d)).ok_or(Failure::Invalid)?;
        let request =
            Request { key: self.key.clone(), stamp: self.current.stamp.clone(), side: self.current.side, cadence };
        let proxy = proxy.clone();
        let wake = move || {
            crate::ui::event_loop::send(&proxy, crate::ui::UserEvent::Animation);
        };
        let reader = Reader::start(request, wake, assets.decoder_guard()?)?;
        let mut clock = Clock::default();
        clock.shown(now, delay);
        Ok(Running { reader, clock, deadline: now + WAIT, next: None, upload: None })
    }

    pub fn step(&mut self, now: Instant, assets: &mut Assets, gpu: &Gpu, budget: &mut u32) -> Result<bool, Failure> {
        let State::Running(active) = &mut self.state else { return Ok(false) };
        if active.clock.due().is_none_or(|due| due > now) || *budget == 0 {
            return Ok(false);
        }
        let Some(next) = &active.next else { return Ok(false) };
        let upload = match &mut active.upload {
            Some(upload) => upload,
            None => active.upload.insert(assets.begin_upload(gpu, &next.batch)?),
        };
        let Some(texture) = upload.band(gpu, &next.batch, budget)? else { return Ok(false) };
        self.current = Arc::new(texture);
        active.clock.shown(now, next.delay);
        active.upload = None;
        active.next = None;
        active.deadline = now + WAIT;
        active.reader.advance()?;
        Ok(true)
    }
}

impl Running {
    fn wait(&mut self, now: Instant, assets: &mut Assets) -> Result<Option<Instant>, Failure> {
        if now >= self.deadline {
            assets.stuck = assets.stuck.saturating_add(1);
            return Err(if assets.stuck >= MAX_STUCK { Failure::Stopped } else { Failure::Slow });
        }
        if let Some(at) = self.clock.due().filter(|at| *at > now) {
            return Ok(Some(at.min(self.deadline)));
        }
        Ok(Some(self.deadline))
    }
}
