use super::{EventProcessor, RootAEL};
use crate::event::{Event, Ime, WindowEvent};
use crate::platform_impl::platform::x11::ime::admission::Progress;
use crate::platform_impl::platform::x11::ime::service::{Budget, Work};
use crate::platform_impl::platform::x11::ime::{ImeEvent, ImeEventRecord, ImeRequest};

impl EventProcessor {
    pub(crate) fn service_ime<Message: 'static, Handler>(
        &mut self,
        budget: &mut Budget,
        callback: &mut Handler,
    ) -> Progress
    where
        Handler: FnMut(&RootAEL, Event<Message>),
    {
        loop {
            if Self::window_target(&self.target).exiting() {
                return Progress::Exited;
            }
            let work = self.ime_service.next(budget);
            match work {
                Work::Request(request) => self.apply_ime_request(request),
                Work::Callback(record) => self.deliver_ime_callback(record, callback),
                Work::Quiescent => return Progress::Quiescent,
                Work::Yield => return Progress::Yield,
            }
        }
    }

    fn apply_ime_request(&mut self, request: ImeRequest) {
        let active_window = self.active_window;
        let target = Self::window_target_mut(&mut self.target);
        let Some(ime) = target.ime.as_mut() else {
            return;
        };
        match request {
            ImeRequest::Position(window, window_id, position_x, position_y) => {
                ime.get_mut().send_xim_spot(window, window_id, position_x, position_y)
            },
            ImeRequest::Allow(window, window_id, allowed) => {
                if ime.get_mut().set_ime_allowed(window, window_id, allowed)
                    && active_window == Some((window as _, crate::window::WindowId(window_id)))
                {
                    self.is_composing = false;
                }
            },
        }
    }

    fn deliver_ime_callback<Message: 'static, Handler>(
        &mut self,
        record: ImeEventRecord,
        callback: &mut Handler,
    ) where
        Handler: FnMut(&RootAEL, Event<Message>),
    {
        // E1: discard callbacks from destroyed or replaced input contexts before mutating state.
        let is_current = Self::window_target(&self.target)
            .ime
            .as_ref()
            .is_some_and(|ime| ime.borrow().is_current(&record));
        if !is_current {
            return;
        }
        let window_id = crate::window::WindowId(record.window_id);
        let event = match record.event {
            ImeEvent::Enabled => {
                self.is_composing = false;
                WindowEvent::Ime(Ime::Enabled)
            },
            ImeEvent::Start => {
                self.is_composing = true;
                WindowEvent::Ime(Ime::Preedit("".to_owned(), None))
            },
            ImeEvent::Update(text, position) if self.is_composing => {
                WindowEvent::Ime(Ime::Preedit(text, Some((position, position))))
            },
            ImeEvent::End => {
                self.is_composing = false;
                WindowEvent::Ime(Ime::Preedit(String::new(), None))
            },
            ImeEvent::Disabled => {
                self.is_composing = false;
                WindowEvent::Ime(Ime::Disabled)
            },
            _ => return,
        };
        callback(&self.target, Event::WindowEvent { window_id, event });
    }
}
