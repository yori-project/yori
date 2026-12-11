//! What `layout.json` keeps of the windows, and taking it back in.

use super::super::super::layout::{MAX_WINDOWS, TabId, WindowId};
use super::super::super::machines::{MachineId, Place};
use super::super::super::persist::{Saved, SavedAppWindow, SavedTabRef};
use super::super::tabs::is_provisional;
use super::super::{SIDEBAR_MAX, SIDEBAR_MIN, Workspace};
use super::window_state::WindowState;
use yori_client::{SessionId, TabId as STabId};
use yori_proto::keeping::OtherKeys;

impl Workspace {
    /// Every window as `layout.json` keeps it, back to front.
    pub(in super::super) fn saved_windows(&self) -> Vec<SavedAppWindow> {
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
                    tabs: self.layout.tabs_in(w).iter().filter_map(|t| self.saved_tab_ref(t.id)).collect(),
                    selected: self.saved_selected(w),
                    other: OtherKeys::default(),
                })
            })
            .collect()
    }

    /// Tab `tab` as `layout.json` names it, if it is a session's.
    pub(in super::super) fn saved_tab_ref(&self, tab: TabId) -> Option<SavedTabRef> {
        let (place, stab) = self.strip.tab_keys.get(&tab)?;
        (!is_provisional(place)).then(|| SavedTabRef {
            machine: place.machine.as_str().to_string(),
            session: place.session.as_str().to_string(),
            tab: stab.to_string(),
            other: OtherKeys::default(),
        })
    }

    /// The tab `window` shows, as `layout.json` keeps it: none while it
    /// showed a kept tab (a later release's) and the person hasn't shown
    /// another there since the restore, so the write keeps the kept one.
    pub(in super::super) fn saved_selected(&self, window: WindowId) -> Option<SavedTabRef> {
        let shown = self.layout.active_in(window).map(|t| t.id);
        let kept = self.strip.kept_selected.get(&window).is_some_and(|instead| !self.restored || *instead == shown);
        if kept {
            return None;
        }
        self.saved_tab_ref(shown?)
    }

    /// The restore is done: each window that showed a kept tab keeps it as
    /// its tab shown while it shows what it shows now.
    pub(in super::super) fn settle_kept_selections(&mut self) {
        let windows: Vec<WindowId> = self.strip.kept_selected.keys().copied().collect();
        for w in windows {
            let shown = self.layout.active_in(w).map(|t| t.id);
            self.strip.kept_selected.insert(w, shown);
        }
    }

    /// Whether `t` names a tab a later release added that `layout.json`
    /// keeps.
    fn names_kept(&self, t: &SavedTabRef) -> bool {
        let place = Place::new(MachineId::new(t.machine.clone()), SessionId::new(t.session.clone()));
        self.strip.kept.get(&place).is_some_and(|k| k.ids.contains(&t.tab))
    }

    /// Take in `saved`'s windows (format 3): each opens, back to front, the
    /// front one current; each tab goes back to the window it was in once
    /// drawn, and each window shows the tab it showed. A window none of
    /// whose tabs come back closes once the restore is done.
    pub(in super::super) fn restore_windows(&mut self, saved: &Saved) {
        let windows: Vec<(WindowId, &SavedAppWindow)> =
            saved.windows.iter().filter_map(|s| Some((WindowId::parse(&s.id)?, s))).take(MAX_WINDOWS).collect();
        if windows.is_empty() {
            // Format 2's one window.
            if saved.selected.as_ref().is_some_and(|t| self.names_kept(t)) {
                self.strip.kept_selected.insert(self.layout.current(), None);
            }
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
            if s.selected.as_ref().is_some_and(|t| self.names_kept(t)) {
                self.strip.kept_selected.insert(*id, None);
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
