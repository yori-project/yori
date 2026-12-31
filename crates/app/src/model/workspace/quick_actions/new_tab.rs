//! The tab strip's `+` new-tab menu with custom quick actions (M5v Q7, open
//! question 6): grouped `QUICK ACTIONS · <MACHINE>` over `NEW TAB` (Terminal
//! and detected catalog agents), continuous `1–9` keys skipping Terminal and
//! dimmed items, `show_detected_agents`, and `Customise quick actions…`.
//!
//! Selection is kept by identity across config reloads so a changed or
//! removed action never fires by mistake.

use super::super::Workspace;
use super::super::agents::NewTabMenu;
use super::button::QuickButton;
use super::spot::PressedAt;
use crate::model::catalog::{Entry, NUMBERED};
use crate::model::commands::Command;
use crate::model::machines::MachineId;
use crate::model::quick_actions::Surface;

/// What kind of row sits in the `+` new-tab menu.
#[derive(Debug, Clone, PartialEq)]
pub enum NewTabRowKind {
    /// A user-placed quick action.
    QuickAction(Box<QuickButton>),
    /// A new terminal tab (`⌘T`).
    Terminal,
    /// A new embedded Browser tab.
    Browser,
    /// A catalog agent installed on the menu's machine.
    Agent(Box<Entry>),
    /// Opens Settings → Quick actions on the `Tabs + menu` surface.
    Customise,
}

/// Section header shown directly above a [`NewTabRow`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewTabSection {
    /// Quick actions placed on the `+` menu for this machine.
    QuickActions,
    /// `NEW TAB` under a quick-actions group.
    NewTab,
    /// `NEW TAB ON <MACHINE>` when no quick actions sit above it.
    NewTabOn,
}

/// One row of the `+` new-tab menu, with its display name, right-hand status
/// (`1`–`9`, `"not installed"`, or empty), keycap, and section dividers.
#[derive(Debug, Clone, PartialEq)]
pub struct NewTabRow {
    /// What picking this row does.
    pub kind: NewTabRowKind,
    /// Its displayed name.
    pub name: String,
    /// What `state` reports at the right: digit `"1"`..`"9"`,
    /// `"not installed"`, or `""`.
    pub says: String,
    /// The keycap drawn at the right (`"⌘T"`, `"1"`..`"9"`, or `""`).
    pub key: String,
    /// Muted kind hint beside the name (`"snippet"`, `"panel"`, `"ext"`,
    /// `"local ext"`, `"agent"`, `"built-in"`, or `""`).
    pub hint: &'static str,
    /// Dimmed reason when unavailable.
    pub dimmed: Option<String>,
    /// True when a 1 px divider precedes this row.
    pub divided: bool,
    /// Optional uppercase section label directly above this row.
    pub section: Option<NewTabSection>,
}

/// What is selected in [`NewTabMenu`], kept by identity across reloads.
#[derive(Debug, Clone, PartialEq)]
pub enum NewTabSelection {
    /// A quick action (matched by [`QuickButton::same_as`]).
    QuickAction(Box<QuickButton>),
    /// The `Terminal` row (initial default when the menu opens).
    Terminal,
    /// The `Browser` row.
    Browser,
    /// A detected catalog agent, by its catalog id.
    Agent(String),
    /// The `Customise quick actions…` footer row.
    Customise,
}

impl NewTabRow {
    /// Whether `sel` names this row (and, for a quick action, still runs the
    /// same command/target).
    pub fn matches(&self, sel: &NewTabSelection) -> bool {
        match (&self.kind, sel) {
            (NewTabRowKind::QuickAction(a), NewTabSelection::QuickAction(b)) => a.same_as(b),
            (NewTabRowKind::Terminal, NewTabSelection::Terminal) => true,
            (NewTabRowKind::Browser, NewTabSelection::Browser) => true,
            (NewTabRowKind::Agent(e), NewTabSelection::Agent(id)) => e.id == *id,
            (NewTabRowKind::Customise, NewTabSelection::Customise) => true,
            _ => false,
        }
    }

    /// This row as a selection token.
    pub fn as_selection(&self) -> NewTabSelection {
        match &self.kind {
            NewTabRowKind::QuickAction(b) => NewTabSelection::QuickAction(b.clone()),
            NewTabRowKind::Terminal => NewTabSelection::Terminal,
            NewTabRowKind::Browser => NewTabSelection::Browser,
            NewTabRowKind::Agent(e) => NewTabSelection::Agent(e.id.clone()),
            NewTabRowKind::Customise => NewTabSelection::Customise,
        }
    }

    /// Stable fingerprint verifying clicks against reloads (M1).
    pub fn fingerprint(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        match &self.kind {
            NewTabRowKind::QuickAction(b) => {
                0u8.hash(&mut h);
                b.fingerprint().hash(&mut h);
            }
            NewTabRowKind::Terminal => 1u8.hash(&mut h),
            NewTabRowKind::Browser => 4u8.hash(&mut h),
            NewTabRowKind::Agent(e) => {
                2u8.hash(&mut h);
                e.id.hash(&mut h);
            }
            NewTabRowKind::Customise => 3u8.hash(&mut h),
        }
        h.finish()
    }
}

impl Workspace {
    /// All rows of the `+` new-tab menu on `machine`, in display order.
    pub fn new_tab_rows(&self, machine: &MachineId) -> Vec<NewTabRow> {
        let mut next_digit: usize = 1;
        let mut rows = self.quick_action_new_tab_rows(machine, &mut next_digit);
        let has_quick = !rows.is_empty();
        rows.push(self.terminal_new_tab_row(has_quick));
        rows.push(self.browser_new_tab_row());
        rows.extend(self.detected_agent_new_tab_rows(machine, &mut next_digit));
        rows.push(customise_new_tab_row());
        rows
    }

    fn quick_action_new_tab_rows(&self, machine: &MachineId, next_digit: &mut usize) -> Vec<NewTabRow> {
        let here = machine == self.machines.local_id();
        let placed = self.quick_buttons(Surface::NewTabMenu, &PressedAt::NewTabMenu(machine.clone()));
        placed
            .into_iter()
            .enumerate()
            .map(|(i, button)| {
                let (says, key) = quick_row_key(&button, next_digit);
                let hint = button.kind_hint(here);
                let dimmed = button.dimmed.as_ref().map(|d| d.why.clone());
                NewTabRow {
                    name: button.name.clone(),
                    kind: NewTabRowKind::QuickAction(Box::new(button)),
                    says,
                    key,
                    hint,
                    dimmed,
                    divided: false,
                    section: (i == 0).then_some(NewTabSection::QuickActions),
                }
            })
            .collect()
    }

    fn terminal_new_tab_row(&self, has_quick: bool) -> NewTabRow {
        let term_key = self.keymap.label(Command::NewTab).unwrap_or_default();
        let section = if has_quick { NewTabSection::NewTab } else { NewTabSection::NewTabOn };
        NewTabRow {
            kind: NewTabRowKind::Terminal,
            name: "Terminal".into(),
            says: String::new(),
            key: term_key,
            hint: "",
            dimmed: None,
            divided: has_quick,
            section: Some(section),
        }
    }

    fn browser_new_tab_row(&self) -> NewTabRow {
        let key = self.keymap.label(Command::NewBrowser).unwrap_or_default();
        NewTabRow {
            kind: NewTabRowKind::Browser,
            name: "Browser".into(),
            says: String::new(),
            key,
            hint: "",
            dimmed: None,
            divided: false,
            section: None,
        }
    }

    fn detected_agent_new_tab_rows(&self, machine: &MachineId, next_digit: &mut usize) -> Vec<NewTabRow> {
        if !self.quick_actions.file.surfaces.show_detected_agents {
            return Vec::new();
        }
        let Some(installed) = self.installs.of(machine) else { return Vec::new() };
        self.catalog
            .agents()
            .filter(|e| installed.has(e))
            .map(|entry| {
                let (says, key) = take_digit(next_digit);
                NewTabRow {
                    kind: NewTabRowKind::Agent(Box::new(entry.clone())),
                    name: entry.name.clone(),
                    says,
                    key,
                    hint: "",
                    dimmed: None,
                    divided: false,
                    section: None,
                }
            })
            .collect()
    }

    /// Which index in `rows` is currently selected in `menu`.
    pub fn new_tab_selected_index(menu: &NewTabMenu, rows: &[NewTabRow]) -> Option<usize> {
        let sel = menu.selected.as_ref()?;
        rows.iter().position(|r| r.matches(sel))
    }

    /// Re-check the open `+` menu after a config reload: keep the same row
    /// selected by identity, or clear selection if it went or changed.
    pub fn settle_new_tab_menu(&mut self) {
        let Some(menu) = self.win().new_tab_menu.clone() else { return };
        let rows = self.new_tab_rows(&menu.machine);
        let kept = Self::new_tab_selected_index(&menu, &rows).map(|i| rows[i].as_selection());
        let mut flyout = menu.flyout.clone();
        self.settle_flyout(&mut flyout, &PressedAt::NewTabMenu(menu.machine));
        if let Some(open) = self.win_mut().new_tab_menu.as_mut() {
            open.selected = kept;
            open.flyout = flyout;
        }
    }

    /// Pick the `+` menu row numbered `digit` (1–9). Ignores digits with no
    /// matching row (menu stays open).
    pub fn new_tab_menu_pick_digit(&mut self, digit: usize) -> Result<(), String> {
        let Some(machine) = self.win().new_tab_menu.as_ref().map(|m| m.machine.clone()) else { return Ok(()) };
        let rows = self.new_tab_rows(&machine);
        let wanted = digit.to_string();
        let Some(index) = rows.iter().position(|r| r.says == wanted) else {
            return Err("there's no such item in the menu".into());
        };
        self.new_tab_menu_pick_row(Some(index))
    }

    /// Pick row `checked` (or the selected row when `None`) of the `+` menu,
    /// refusing if the row changed on a reload (M1).
    pub fn new_tab_menu_pick_checked(
        &mut self,
        checked: Option<(usize, u64)>,
        row_rect: Option<crate::model::layout::Rect>,
    ) -> Result<(), String> {
        let Some(menu) = self.win().new_tab_menu.clone() else { return Ok(()) };
        let rows = self.new_tab_rows(&menu.machine);
        let picked = match checked {
            Some((i, fp)) => {
                let Some(row) = rows.get(i).filter(|r| r.fingerprint() == fp) else {
                    let why = "that quick action changed meanwhile".to_string();
                    self.say(crate::language::Said::AsSent(why.clone()));
                    return Err(why);
                };
                Some(row.clone())
            }
            None => Self::new_tab_selected_index(&menu, &rows).and_then(|i| rows.get(i).cloned()),
        };
        let Some(row) = picked else { return Ok(()) };
        if let Some(why) = &row.dimmed {
            self.say(crate::language::Said::AsSent(why.clone()));
            return Err(why.clone());
        }
        if self.open_group_row_flyout(&row, &menu.machine, row_rect) {
            return Ok(());
        }
        self.win_mut().new_tab_menu = None;
        self.dispatch_new_tab_row(row.kind, menu.machine)
    }

    /// Pick row `index` (or the selected row when `None`) of the `+` menu.
    pub fn new_tab_menu_pick_row(&mut self, index: Option<usize>) -> Result<(), String> {
        let checked = index.and_then(|i| {
            let m = self.win().new_tab_menu.as_ref()?;
            let rows = self.new_tab_rows(&m.machine);
            rows.get(i).map(|r| (i, r.fingerprint()))
        });
        if index.is_some() && checked.is_none() {
            return Ok(());
        }
        self.new_tab_menu_pick_checked(checked, None)
    }

    fn open_group_row_flyout(
        &mut self,
        row: &NewTabRow,
        machine: &MachineId,
        row_rect: Option<crate::model::layout::Rect>,
    ) -> bool {
        let NewTabRowKind::QuickAction(b) = &row.kind else { return false };
        if !b.does.is_group() {
            return false;
        }
        if let crate::model::quick_actions::Placed::Action(id) = &b.placed {
            let items = self.group_buttons(id, &PressedAt::NewTabMenu(machine.clone()));
            if let Some(open) = self.win_mut().new_tab_menu.as_mut() {
                let rect = row_rect
                    .or_else(|| open.flyout.as_ref().map(|f| f.row_rect))
                    .unwrap_or_else(|| crate::model::layout::Rect::new(0.0, 0.0, 0.0, 0.0));
                open.flyout = Some(super::flyout::GroupFlyout {
                    id: id.clone(),
                    row_rect: rect,
                    selected: items.into_iter().next(),
                });
            }
        }
        true
    }

    fn dispatch_new_tab_row(&mut self, kind: NewTabRowKind, machine: MachineId) -> Result<(), String> {
        match kind {
            NewTabRowKind::QuickAction(b) => {
                let res = self.run_quick_action(&b.placed, &PressedAt::NewTabMenu(machine)).map(|_| ());
                if let Err(why) = &res {
                    self.say(crate::language::Said::AsSent(why.clone()));
                }
                res
            }
            NewTabRowKind::Terminal => {
                if self.new_tab_machine().as_ref() != Some(&machine) {
                    let said: crate::language::Said =
                        crate::language::messages::sandbox::target_machine_changed().into();
                    self.say(said.clone());
                    return Err(self.languages.show(&said).text().to_owned());
                }
                self.run(Command::NewTab, &[]).map_err(|why| self.languages.show(&why).text().to_owned())
            }
            NewTabRowKind::Browser => {
                self.open_browser_tab(None);
                Ok(())
            }
            NewTabRowKind::Agent(e) => {
                if self.new_tab_machine().as_ref() != Some(&machine) {
                    let said: crate::language::Said =
                        crate::language::messages::sandbox::target_machine_changed().into();
                    self.say(said.clone());
                    return Err(self.languages.show(&said).text().to_owned());
                }
                let res = self.start_agent(&e.id);
                if let Err(why) = &res {
                    self.win_mut().message = Some(why.clone());
                }
                res.map_err(|why| self.languages.show(&why).text().to_owned())
            }
            NewTabRowKind::Customise => {
                self.open_quick_actions_settings(Surface::NewTabMenu);
                Ok(())
            }
        }
    }
}

fn quick_row_key(button: &QuickButton, next_digit: &mut usize) -> (String, String) {
    if button.does.is_group() {
        return (String::new(), String::new());
    }
    match &button.dimmed {
        Some(d) if d.not_installed => ("not installed".to_string(), String::new()),
        Some(_) => (String::new(), String::new()),
        None => take_digit(next_digit),
    }
}

fn take_digit(next_digit: &mut usize) -> (String, String) {
    if *next_digit <= NUMBERED {
        let d = next_digit.to_string();
        *next_digit += 1;
        (d.clone(), d)
    } else {
        (String::new(), String::new())
    }
}

fn customise_new_tab_row() -> NewTabRow {
    NewTabRow {
        kind: NewTabRowKind::Customise,
        name: "Customise quick actions…".into(),
        says: String::new(),
        key: String::new(),
        hint: "",
        dimmed: None,
        divided: true,
        section: None,
    }
}
