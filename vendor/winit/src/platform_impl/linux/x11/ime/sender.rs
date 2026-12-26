use super::super::channel::WakeSender;
use super::{ImeEventRecord, ImeRequest};
use calloop::ping::Ping;
use std::sync::mpsc::{SendError, Sender};

pub type ImeEventSender = ImeQueueSender<ImeEventRecord>;
pub type ImeRequestSender = ImeQueueSender<ImeRequest>;

pub(crate) struct ImeQueueSender<Value> {
    sender: WakeSender<Value>,
}

impl<Value> Clone for ImeQueueSender<Value> {
    fn clone(&self) -> Self {
        Self { sender: self.sender.clone() }
    }
}

impl<Value> ImeQueueSender<Value> {
    pub(crate) fn new(sender: Sender<Value>, waker: Ping) -> Self {
        Self { sender: WakeSender { sender, waker } }
    }

    pub(crate) fn send(&self, value: Value) -> Result<(), SendError<Value>> {
        self.sender.send(value).map_err(|failure| SendError(failure.0))
    }
}
