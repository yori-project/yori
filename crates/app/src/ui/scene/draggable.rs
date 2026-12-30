//! Which targets are dragged.

use super::Target;

impl Target {
    /// Whether pressing on it and moving drags it somewhere (shows hand cursor).
    pub fn draggable(&self) -> bool {
        super::super::layout_editor::block(self).is_some()
            || matches!(self, Target::QuickActionsSettings(hit) if hit.draggable())
            || matches!(
                self,
                Target::Tab(..)
                    | Target::GroupLabel(_)
                    | Target::Pin { .. }
                    | Target::Group { .. }
                    | Target::Machine(_)
                    | Target::Entry { .. }
            )
    }
}
