// Modified by Yori (see vendor/winit/YORI_PATCHES.md).
// Important: all XIM calls need to happen from the same thread!

pub(super) mod admission;
mod callbacks;
mod client_data;
mod context;
mod contexts;
mod inner;
mod input_method;
mod origin;
pub(super) mod sender;
pub(super) mod service;

use std::sync::mpsc::Receiver;
use std::sync::Arc;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use self::callbacks::*;
use self::context::ImeContext;
pub use self::context::ImeContextCreationError;
use self::inner::{close_im, ImeInner};
use self::input_method::PotentialInputMethods;
use super::{ffi, util, WindowId, XConnection, XError};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ImeEvent {
    Enabled,
    Start,
    Update(String, usize),
    End,
    Disabled,
}

pub type ImeReceiver = Receiver<ImeRequest>;
pub use sender::{ImeEventSender, ImeRequestSender as ImeSender};

pub fn channel(waker: calloop::ping::Ping) -> (ImeSender, ImeReceiver) {
    let (sender, receiver) = std::sync::mpsc::channel();
    (ImeSender::new(sender, waker), receiver)
}

pub struct ImeEventRecord {
    pub(super) window: ffi::Window,
    pub(super) window_id: WindowId,
    origin: origin::ContextOrigin,
    pub(super) event: ImeEvent,
}

/// Request to control XIM handler from the window.
pub enum ImeRequest {
    /// Set IME spot position for given window instance.
    Position(ffi::Window, WindowId, i16, i16),

    /// Allow IME input for the given window instance.
    Allow(ffi::Window, WindowId, bool),
}

#[derive(Debug)]
pub(crate) enum ImeCreationError {
    // Boxed to prevent large error type
    OpenFailure(Box<PotentialInputMethods>),
    SetDestroyCallbackFailed(#[allow(dead_code)] XError),
}

pub(crate) struct Ime {
    xconn: Arc<XConnection>,
    // The actual meat of this struct is boxed away, since it needs to have a fixed location in
    // memory so we can pass a pointer to it around.
    inner: Box<ImeInner>,
}

impl Ime {
    pub fn new(
        xconn: Arc<XConnection>,
        event_sender: ImeEventSender,
    ) -> Result<Self, ImeCreationError> {
        let potential_input_methods = PotentialInputMethods::new(&xconn);

        let (mut inner, client_data) = {
            let mut inner = Box::new(ImeInner::new(xconn, potential_input_methods, event_sender));
            let inner_ptr = Box::into_raw(inner);
            let client_data = inner_ptr as _;
            let destroy_callback =
                ffi::XIMCallback { client_data, callback: Some(xim_destroy_callback) };
            inner = unsafe { Box::from_raw(inner_ptr) };
            inner.destroy_callback = destroy_callback;
            (inner, client_data)
        };

        let xconn = Arc::clone(&inner.xconn);

        let input_method = inner.potential_input_methods.open_im(
            &xconn,
            Some(&|| {
                let _ = unsafe { set_instantiate_callback(&xconn, client_data) };
            }),
        );

        let is_fallback = input_method.is_fallback();
        if let Some(input_method) = input_method.ok() {
            inner.is_fallback = is_fallback;
            unsafe {
                let result = set_destroy_callback(&xconn, input_method.im, &inner)
                    .map_err(ImeCreationError::SetDestroyCallbackFailed);
                if result.is_err() {
                    let _ = close_im(&xconn, input_method.im);
                }
                result?;
            }
            inner.im = Some(input_method);
            Ok(Ime { xconn, inner })
        } else {
            Err(ImeCreationError::OpenFailure(Box::new(inner.potential_input_methods)))
        }
    }

    pub fn is_destroyed(&self) -> bool {
        self.inner.is_destroyed
    }

    pub(super) fn is_current(&self, record: &ImeEventRecord) -> bool {
        !self.is_destroyed() && self.inner.contexts.is_current(record)
    }

    // This pattern is used for various methods here:
    // Ok(_) indicates that nothing went wrong internally
    // Ok(true) indicates that the action was actually performed
    // Ok(false) indicates that the action is not presently applicable
    pub fn create_context(
        &mut self,
        window: ffi::Window,
        window_id: WindowId,
        with_ime: bool,
    ) -> Result<bool, ImeContextCreationError> {
        let context = if self.is_destroyed() {
            // Create empty entry in map, so that when IME is rebuilt, this window has a context.
            None
        } else {
            let im = self.inner.im.as_ref().unwrap();

            let context = unsafe {
                ImeContext::new(
                    &self.inner.xconn,
                    im,
                    window,
                    window_id,
                    None,
                    self.inner.event_sender.clone(),
                    with_ime,
                )?
            };

            let event = if context.is_allowed() { ImeEvent::Enabled } else { ImeEvent::Disabled };
            context.send_event(event);

            Some(context)
        };

        if let Some(replaced) = self.inner.contexts.insert(window, window_id, context) {
            if let Some(old_context) = replaced.context {
                unsafe {
                    let _ = self.inner.destroy_ic_if_necessary(old_context.ic);
                }
            }
        }
        Ok(!self.is_destroyed())
    }

    pub fn get_context(&self, window: ffi::Window, window_id: WindowId) -> Option<ffi::XIC> {
        if self.is_destroyed() {
            return None;
        }
        self.inner
            .contexts
            .get(&window)
            .filter(|entry| entry.window_id == window_id)
            .and_then(|entry| entry.context.as_ref())
            .map(|c| c.ic)
    }

    pub fn remove_context_if_matches(
        &mut self,
        window: ffi::Window,
        window_id: WindowId,
    ) -> Result<bool, XError> {
        if let Some(entry) = self.inner.contexts.remove_matching(&window, window_id) {
            if let Some(context) = entry.context {
                unsafe {
                    self.inner.destroy_ic_if_necessary(context.ic)?;
                }
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn focus(&mut self, window: ffi::Window, window_id: WindowId) -> Result<bool, XError> {
        if self.is_destroyed() {
            return Ok(false);
        }
        if let Some(context) = self
            .inner
            .contexts
            .get_mut(&window)
            .filter(|entry| entry.window_id == window_id)
            .and_then(|e| e.context.as_mut())
        {
            context.focus(&self.xconn).map(|_| true)
        } else {
            Ok(false)
        }
    }

    pub fn unfocus(&mut self, window: ffi::Window, window_id: WindowId) -> Result<bool, XError> {
        if self.is_destroyed() {
            return Ok(false);
        }
        if let Some(context) = self
            .inner
            .contexts
            .get_mut(&window)
            .filter(|entry| entry.window_id == window_id)
            .and_then(|e| e.context.as_mut())
        {
            context.unfocus(&self.xconn).map(|_| true)
        } else {
            Ok(false)
        }
    }

    pub fn send_xim_spot(&mut self, window: ffi::Window, window_id: WindowId, x: i16, y: i16) {
        if self.is_destroyed() {
            return;
        }
        if let Some(entry) = self.inner.contexts.get_mut(&window) {
            if entry.window_id == window_id {
                if let Some(context) = entry.context.as_mut() {
                    context.set_spot(&self.xconn, x as _, y as _);
                }
            }
        }
    }

    pub fn set_ime_allowed(&mut self, window: ffi::Window, window_id: WindowId, allowed: bool) -> bool {
        if self.is_destroyed() {
            return false;
        }

        let Some(entry) = self.inner.contexts.get(&window) else {
            return false;
        };
        if entry.window_id != window_id {
            return false;
        }
        if let Some(context) = entry.context.as_ref() {
            if allowed == context.is_allowed() {
                return false;
            }
        }

        // Remove context for that window.
        let _ = self.remove_context_if_matches(window, window_id);

        // Create new context supporting IME input.
        let _ = self.create_context(window, window_id, allowed);
        true
    }

    pub fn is_ime_allowed(&self, window: ffi::Window, window_id: WindowId) -> bool {
        if self.is_destroyed() {
            false
        } else {
            self.inner
                .contexts
                .get(&window)
                .filter(|entry| entry.window_id == window_id)
                .and_then(|entry| entry.context.as_ref())
                .is_some_and(ImeContext::is_allowed)
        }
    }
}

impl Drop for Ime {
    fn drop(&mut self) {
        unsafe {
            let _ = self.inner.destroy_all_contexts_if_necessary();
            let _ = self.inner.close_im_if_necessary();
        }
    }
}

#[cfg(test)]
mod lifetime_tests {
    use super::admission::{self, NativeDrain, Progress};
    use super::contexts::Contexts;
    use super::origin::ContextOrigin;
    use super::service::{Budget, Service, Work};
    use super::{ImeEvent, ImeEventRecord, ImeRequest, WindowId};
    use std::collections::VecDeque;
    use std::sync::mpsc;

    #[test]
    fn next_window_id_is_strictly_monotonic_and_nonzero() {
        let a = crate::window::next_window_id();
        let b = crate::window::next_window_id();
        let c = crate::window::next_window_id();
        assert!(a > 0);
        assert!(b > a);
        assert!(c > b);
        assert_ne!(WindowId(a), WindowId::dummy());
    }

    #[test]
    fn stale_xim_record_for_reused_xid_is_rejected() {
        let mut contexts = Contexts::default();
        let raw_xid = 0x42;
        let old_id = WindowId(crate::window::next_window_id());
        let new_id = WindowId(crate::window::next_window_id());
        assert_ne!(old_id, new_id);

        contexts.insert(raw_xid, old_id, None);
        let stale = ImeEventRecord {
            window: raw_xid,
            window_id: old_id,
            origin: ContextOrigin::new(),
            event: ImeEvent::Update("stale".into(), 5),
        };
        // Window B reuses the exact same raw XID with a fresh creation WindowId.
        contexts.insert(raw_xid, new_id, None);
        assert!(!contexts.is_current(&stale));
        // Removing A's stale XID does not remove B's context entry.
        assert!(contexts.remove_matching(&raw_xid, old_id).is_none());
        assert_eq!(contexts.get(&raw_xid).map(|e| e.window_id), Some(new_id));
    }

    #[test]
    fn service_drains_ime_enable_before_native_key_dispatch() {
        let (req_tx, req_rx) = mpsc::channel();
        let (evt_tx, evt_rx) = mpsc::channel();
        let wid = WindowId(crate::window::next_window_id());
        req_tx.send(ImeRequest::Allow(0x99, wid, true)).unwrap();
        evt_tx
            .send(ImeEventRecord {
                window: 0x99,
                window_id: wid,
                origin: ContextOrigin::new(),
                event: ImeEvent::Enabled,
            })
            .unwrap();

        struct Harness {
            service: Service<ImeRequest, ImeEventRecord>,
            native: VecDeque<&'static str>,
            log: Vec<&'static str>,
        }
        impl NativeDrain for Harness {
            type Event = &'static str;
            fn exiting(&self) -> bool {
                false
            }
            fn service(&mut self, budget: &mut Budget) -> Progress {
                loop {
                    match self.service.next(budget) {
                        Work::Request(_) => self.log.push("ime_request"),
                        Work::Callback(_) => self.log.push("ime_callback"),
                        Work::Quiescent => return Progress::Quiescent,
                        Work::Yield => return Progress::Yield,
                    }
                }
            }
            fn dequeue(&mut self) -> Option<Self::Event> {
                self.native.pop_front()
            }
            fn dispatch(&mut self, event: Self::Event) {
                self.log.push(event);
            }
            fn wake(&self) {}
        }

        let mut harness = Harness {
            service: Service::new(req_rx, evt_rx),
            native: VecDeque::from(["native_key_n"]),
            log: Vec::new(),
        };
        admission::drain(&mut harness);
        assert_eq!(harness.log, vec!["ime_request", "ime_callback", "native_key_n"]);
    }
}
