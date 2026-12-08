//! What `layout.json` keeps of the windows, and taking it back in.

use super::super::super::layout::{MAX_WINDOWS, TabId, WindowId};
use super::super::super::machines::{MachineId, Place};
use super::super::tabs::is_provisional;
use super::super::{SIDEBAR_MAX, SIDEBAR_MIN, Workspace};
use super::window_state::WindowState;
use yori_client::{SessionId, TabId as STabId};

impl Workspace {
    /// Every window as `layout.json` keeps it, back to front.
    pub(in super::super) fn saved_windows(&self) -> Vec<super::super::super::persist::SavedAppWindow> {
        use super::super::super::persist::{SavedAppWindow, SavedTabRef};
        let tab_ref = |tab: TabId| -> Option<SavedTabRef> {
            let (place, stab) = self.strip.tab_keys.get(&tab)?;
            (!is_provisional(place)).then(|| SavedTabRef {
                machine: place.machine.as_str().to_string(),
                session: place.session.as_str().to_string(),
                tab: stab.to_string(),
            })
        };
        let mut order: Vec<WindowId> = self.layout.recent().to_vec();
        order.reverse();
        order
            .into_iter()
            .filter_map(|w| {
                let v = self.view_of(w)?;
                Some(SavedAppWindow {
                    id: w.to_string(),
                    width: v.window.0,
                    height: v.window.1,
                    x: v.window_position.map(|p| p.0),
                    y: v.window_position.map(|p| p.1),
                    full_screen: v.full_screen,
                    sidebar_width: v.sidebar_width,
                    sidebar_visible: v.sidebar_visible,
                    tabs: self.layout.tabs_in(w).iter().filter_map(|t| tab_ref(t.id)).collect(),
                    selected: self.layout.active_in(w).and_then(|t| tab_ref(t.id)),
                })
            })
            .collect()
    }

    /// Take in `saved`'s windows (format 3): each opens, back to front, the
    /// front one current; each tab goes back to the window it was in once
    /// drawn, and each window shows the tab it showed. A window none of
    /// whose tabs come back closes once the restore is done.
    pub(in super::super) fn restore_windows(&mut self, saved: &super::super::super::persist::Saved) {
        let windows: Vec<(WindowId, &super::super::super::persist::SavedAppWindow)> =
            saved.windows.iter().filter_map(|s| Some((WindowId::parse(&s.id)?, s))).take(MAX_WINDOWS).collect();
        if windows.is_empty() {
            return;
        }
        let place = |m: &str, s: &str| Place::new(MachineId::new(m.to_string()), SessionId::new(s.to_string()));
        // The first launch's window takes the place of the first saved one,
        // so the bound counts only the windows saved.
        let first = self.layout.current();
        let base = self.windows.remove(&first).unwrap_or_else(WindowState::blank);
        for (n, (id, s)) in windows.iter().enumerate() {
            if n == 0 {
                self.layout.rename_window(first, *id);
            } else if !self.layout.open_window(*id) {
                continue;
            }
            let mut state = WindowState::opened_from(&base);
            state.window = (s.width.max(640.0), s.height.max(400.0));
            state.window_position = s.x.zip(s.y);
            state.sidebar_visible = s.sidebar_visible;
            state.sidebar_width = s.sidebar_width.clamp(SIDEBAR_MIN, SIDEBAR_MAX);
            state.full_screen = s.full_screen;
            self.windows.insert(*id, state);
            for t in &s.tabs {
                if let Some(tab) = STabId::parse(&t.tab) {
                    self.strip.windows.insert((place(&t.machine, &t.session), tab), *id);
                }
            }
            if let Some(t) = &s.selected
                && let Some(tab) = STabId::parse(&t.tab)
            {
                self.strip.window_selected.push((*id, place(&t.machine, &t.session), tab));
            }
            self.layout.touch(*id);
        }
        if let Some((front, _)) = windows.last() {
            self.enter(*front);
        }
        // The front window's selected tab is the strip's.
        self.strip.selected = windows
            .last()
            .and_then(|(_, s)| s.selected.as_ref())
            .and_then(|t| Some((place(&t.machine, &t.session), STabId::parse(&t.tab)?)));
    }
}
