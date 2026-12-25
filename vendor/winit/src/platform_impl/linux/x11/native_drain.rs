use super::event_processor::EventProcessor;
use super::ime::admission::{self, NativeDrain, Progress};
use super::ime::service::Budget;
use super::{EventLoop, RootAEL};
use crate::event::{Event, WindowEvent};
use std::mem::MaybeUninit;
use x11_dl::xlib::XEvent;

pub(super) fn run<Message, Callback>(event_loop: &mut EventLoop<Message>, callback: &mut Callback)
where
    Callback: FnMut(Event<Message>, &RootAEL),
{
    admission::drain(&mut Drain { event_loop, callback });
}

struct Drain<'scope, Message: 'static, Callback> {
    event_loop: &'scope mut EventLoop<Message>,
    callback: &'scope mut Callback,
}

impl<Message, Callback> NativeDrain for Drain<'_, Message, Callback>
where
    Callback: FnMut(Event<Message>, &RootAEL),
{
    type Event = XEvent;

    fn exiting(&self) -> bool {
        self.event_loop.exiting()
    }

    fn service(&mut self, budget: &mut Budget) -> Progress {
        let callback = &mut self.callback;
        self.event_loop.event_processor.service_ime(budget, &mut |target, event| {
            emit(target, event, callback);
        })
    }

    fn dequeue(&mut self) -> Option<XEvent> {
        let mut event = MaybeUninit::uninit();
        if unsafe { self.event_loop.event_processor.poll_one_event(event.as_mut_ptr()) } {
            Some(unsafe { event.assume_init() })
        } else {
            None
        }
    }

    fn dispatch(&mut self, mut event: XEvent) {
        let callback = &mut self.callback;
        self.event_loop.event_processor.process_event(&mut event, |target, event| {
            emit(target, event, callback);
        });
    }

    fn wake(&self) {
        self.event_loop.waker.ping();
    }
}

fn emit<Message, Callback>(target: &RootAEL, event: Event<Message>, callback: &mut Callback)
where
    Callback: FnMut(Event<Message>, &RootAEL),
{
    if let Event::WindowEvent { window_id: crate::window::WindowId(window), event: WindowEvent::RedrawRequested } =
        event
    {
        let target = EventProcessor::window_target(target);
        target.redraw_sender.send(window).unwrap();
    } else {
        callback(event, target);
    }
}
