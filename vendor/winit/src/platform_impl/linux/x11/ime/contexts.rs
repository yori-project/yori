use std::collections::HashMap;

use super::context::ImeContext;
use super::{ffi, ImeEventRecord, WindowId};

pub(super) struct ContextEntry {
    pub(super) window_id: WindowId,
    pub(super) context: Option<ImeContext>,
}

#[derive(Default)]
pub(crate) struct Contexts {
    entries: HashMap<ffi::Window, ContextEntry>,
}

impl Contexts {
    pub(super) fn is_current(&self, record: &ImeEventRecord) -> bool {
        self.entries.get(&record.window).is_some_and(|entry| {
            entry.window_id == record.window_id
                && entry
                    .context
                    .as_ref()
                    .is_some_and(|context| context.origin().same_context(&record.origin))
        })
    }

    pub(super) fn insert(
        &mut self,
        window: ffi::Window,
        window_id: WindowId,
        context: Option<ImeContext>,
    ) -> Option<ContextEntry> {
        self.entries.insert(window, ContextEntry { window_id, context })
    }

    pub(super) fn remove_matching(
        &mut self,
        window: &ffi::Window,
        window_id: WindowId,
    ) -> Option<ContextEntry> {
        let matches = self.entries.get(window).is_some_and(|entry| entry.window_id == window_id);
        if matches { self.entries.remove(window) } else { None }
    }

    pub(super) fn get(&self, window: &ffi::Window) -> Option<&ContextEntry> {
        self.entries.get(window)
    }

    pub(super) fn get_mut(&mut self, window: &ffi::Window) -> Option<&mut ContextEntry> {
        self.entries.get_mut(window)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (&ffi::Window, &ContextEntry)> {
        self.entries.iter()
    }

    pub(super) fn values(&self) -> impl Iterator<Item = &Option<ImeContext>> {
        self.entries.values().map(|entry| &entry.context)
    }
}
