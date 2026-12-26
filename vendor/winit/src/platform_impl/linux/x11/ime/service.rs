use super::super::channel::PeekableReceiver;
use std::sync::mpsc::Receiver;

const WORK_LIMIT: usize = 64;

pub(crate) struct Service<Request, Callback> {
    requests: PeekableReceiver<Request>,
    callbacks: PeekableReceiver<Callback>,
    phase: Phase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Requests,
    Callbacks,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Work<Request, Callback> {
    Request(Request),
    Callback(Callback),
    Quiescent,
    Yield,
}

pub(crate) struct Budget(usize);

impl Budget {
    pub(crate) fn new() -> Self {
        Self(WORK_LIMIT)
    }

    fn take(&mut self) -> bool {
        if self.0 == 0 {
            return false;
        }
        self.0 -= 1;
        true
    }
}

impl<Request, Callback> Service<Request, Callback> {
    pub(crate) fn new(requests: Receiver<Request>, callbacks: Receiver<Callback>) -> Self {
        Self {
            requests: PeekableReceiver::from_recv(requests),
            callbacks: PeekableReceiver::from_recv(callbacks),
            phase: Phase::Requests,
        }
    }

    pub(crate) fn has_pending(&mut self) -> bool {
        self.requests.has_incoming() || self.callbacks.has_incoming()
    }

    pub(crate) fn next(&mut self, budget: &mut Budget) -> Work<Request, Callback> {
        loop {
            if self.phase == Phase::Requests {
                if self.requests.has_incoming() {
                    if !budget.take() {
                        self.phase = Phase::Callbacks;
                        return Work::Yield;
                    }
                    return Work::Request(self.requests.try_recv().ok().unwrap());
                }
                self.phase = Phase::Callbacks;
            }
            if self.callbacks.has_incoming() {
                if !budget.take() {
                    self.phase = Phase::Requests;
                    return Work::Yield;
                }
                return Work::Callback(self.callbacks.try_recv().ok().unwrap());
            }
            self.phase = Phase::Requests;
            if !self.requests.has_incoming() {
                return Work::Quiescent;
            }
        }
    }
}
