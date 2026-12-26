use super::origin::ContextOrigin;
use super::{ffi, ImeEvent, ImeEventRecord, ImeEventSender, WindowId};

pub(super) struct ImeContextClientData {
    pub(super) window: ffi::Window,
    pub(super) window_id: WindowId,
    pub(super) origin: ContextOrigin,
    event_sender: ImeEventSender,
    pub(super) text: Vec<char>,
    pub(super) cursor_pos: usize,
}

impl ImeContextClientData {
    pub(super) fn new(
        window: ffi::Window,
        window_id: WindowId,
        event_sender: ImeEventSender,
    ) -> Self {
        Self {
            window,
            window_id,
            origin: ContextOrigin::new(),
            event_sender,
            text: Vec::new(),
            cursor_pos: 0,
        }
    }

    pub(super) fn send_event(&self, event: ImeEvent) {
        let _ = self.event_sender.send(ImeEventRecord {
            window: self.window,
            window_id: self.window_id,
            origin: self.origin.clone(),
            event,
        });
    }
}
