use crate::event_loop::EventLoopClosed;
use calloop::ping::Ping;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use tracing::warn;

pub(crate) struct WakeSender<Value> {
    pub(super) sender: Sender<Value>,
    pub(super) waker: Ping,
}

impl<Value> Clone for WakeSender<Value> {
    fn clone(&self) -> Self {
        Self { sender: self.sender.clone(), waker: self.waker.clone() }
    }
}

impl<Value> WakeSender<Value> {
    pub(super) fn send(&self, value: Value) -> Result<(), EventLoopClosed<Value>> {
        let result = self.sender.send(value).map_err(|error| EventLoopClosed(error.0));
        if result.is_ok() {
            self.waker.ping();
        }
        result
    }
}

pub(super) struct PeekableReceiver<Value> {
    receiver: Receiver<Value>,
    first: Option<Value>,
}

impl<Value> PeekableReceiver<Value> {
    pub(super) fn from_recv(receiver: Receiver<Value>) -> Self {
        Self { receiver, first: None }
    }

    pub(super) fn has_incoming(&mut self) -> bool {
        if self.first.is_some() {
            return true;
        }
        match self.receiver.try_recv() {
            Ok(value) => {
                self.first = Some(value);
                true
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                warn!("Channel was disconnected when checking incoming");
                false
            }
        }
    }

    pub(super) fn try_recv(&mut self) -> Result<Value, TryRecvError> {
        if let Some(first) = self.first.take() {
            return Ok(first);
        }
        self.receiver.try_recv()
    }
}
