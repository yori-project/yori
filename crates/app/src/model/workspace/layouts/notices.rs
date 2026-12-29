//! Quiet lines remembered separately from each window’s current pick.
use super::{WindowId, Workspace, names, says};

impl Workspace {
    /// Only a deliberate pick gets this line, never a reload or a launch.
    pub(super) fn warn_on_pick(&mut self, window: WindowId, name: &str) {
        use crate::model::blocks::Block;
        let Some(placement) = self.placement_of(window) else { return };
        let line = if self.layouts.warned.iter().any(|old| names::same(old, name)) {
            None
        } else if placement.in_view().is_empty() {
            Some(says::hidden_presence())
        } else if !placement.shows_block(Block::Tabs) {
            Some(says::hidden_mic())
        } else {
            None
        };
        let Some(view) = self.windows.get_mut(&window) else { return };
        view.layout.check_contrast = true;
        view.layout_notice = line.map(Into::into);
        if view.layout_notice.is_some() {
            self.layouts.warned.push(name.into());
        }
    }
    pub(crate) fn warn_contrast(&mut self) -> bool {
        if !self.win().layout.check_contrast {
            return false;
        }
        let name = self.win().layout.showing();
        if self.layouts.low_contrast.iter().any(|old| names::same(old, name)) {
            return false;
        }
        self.layouts.low_contrast.push(name.to_owned());
        self.layout_changed = true;
        let view = self.win_mut();
        let notices = view.layout_notice.take().into_iter().chain([says::low_contrast().into()]);
        view.layout_notice = crate::language::Said::line(notices);
        true
    }
}
