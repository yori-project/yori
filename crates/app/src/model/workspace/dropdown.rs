//! A window keeps one settings drop-down open until a pick, Escape,
//! a click outside, or a change of tab. Changing section keeps it open.

use super::super::layouts::{YORI, names};
use super::super::settings::Settings;
use super::snippets::SnippetDropdown;
use super::{Section, Workspace};
use crate::language::messages::settings;
use crate::language::{Message, Said, Theirs};
use serde_json::{Value, json};

/// How many rows a drop-down list shows at once; the rest scroll.
pub const DROPDOWN_ROWS: usize = 10;

/// One of the settings tab's rows choosing a sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundRow {
    /// The bell's (`bell_sound`).
    Bell,
    /// An agent's when it needs you (`needs_you_sound`).
    NeedsYou,
    /// An agent's when its turn ends (`finished_sound`).
    Finished,
}

impl SoundRow {
    /// Every sound row, in the settings tab's order.
    pub const ALL: [SoundRow; 3] = [SoundRow::Bell, SoundRow::NeedsYou, SoundRow::Finished];

    /// The setting it writes.
    pub fn key(self) -> &'static str {
        match self {
            SoundRow::Bell => "bell_sound",
            SoundRow::NeedsYou => "needs_you_sound",
            SoundRow::Finished => "finished_sound",
        }
    }

    /// Its name in the settings tab.
    pub fn name(self) -> Message {
        match self {
            SoundRow::Bell => settings::bell_sound(),
            SoundRow::NeedsYou => settings::needs_you_sound(),
            SoundRow::Finished => settings::finished_sound(),
        }
    }
}

/// The row a drop-down list belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropdownRow {
    /// The layout shown in this window.
    Layout,
    /// Echo voice (`echo_voice`).
    Voice,
    /// Microphone input device (`mic_device`).
    MicDevice,
    /// One of the sound rows.
    Sound(SoundRow),
    /// One of the snippet form's: its pick is the draft's, not a setting.
    Snippet(SnippetDropdown),
    /// The quick action form's target dropdown.
    QuickActionTarget,
}

impl DropdownRow {
    /// The setting it writes; `state`'s name for one that writes none.
    pub fn key(self) -> &'static str {
        match self {
            DropdownRow::Layout => "layout",
            DropdownRow::Voice => "echo_voice",
            DropdownRow::MicDevice => "mic_device",
            DropdownRow::Sound(row) => row.key(),
            DropdownRow::Snippet(row) => row.key(),
            DropdownRow::QuickActionTarget => "quick_action_target",
        }
    }

    /// Its name in the settings tab: its button says "<name>: <shown>",
    /// and each of its list's rows "<name> option: <choice>".
    pub fn name(self) -> Message {
        match self {
            DropdownRow::Layout => settings::layout(),
            DropdownRow::Voice => settings::voice(),
            DropdownRow::MicDevice => settings::mic_device(),
            DropdownRow::Sound(row) => row.name(),
            DropdownRow::Snippet(row) => row.name(),
            DropdownRow::QuickActionTarget => crate::language::messages::snippets::target(),
        }
    }
}

/// A window's open drop-down list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropdown {
    /// Whose list it is.
    pub row: DropdownRow,
    /// The row the arrow keys are on.
    pub selected: usize,
    /// The first row shown.
    pub top: usize,
    /// Changing choices invalidate the open list before a row can change meaning.
    offered: Option<Vec<String>>,
}

/// What the sound rows' lists offer and show.
#[derive(Debug, Default)]
pub struct SoundChoices {
    /// The system sounds, sorted, each once, as the window found them
    /// when the app opened.
    system: Vec<String>,
    /// Each sound row's setting as the file says it, whatever the Sounds
    /// switch says: `None` for off.
    bell: Option<String>,
    needs_you: Option<String>,
    finished: Option<String>,
}

impl SoundChoices {
    /// Take each sound row's setting from `settings`.
    pub fn follow(&mut self, settings: &Settings) {
        self.bell = settings.bell_sound.clone();
        self.needs_you = settings.needs_you_sound.clone();
        self.finished = settings.finished_sound.clone();
    }

    /// The sound `row` has set, `None` for off.
    fn set(&self, row: SoundRow) -> Option<&str> {
        match row {
            SoundRow::Bell => self.bell.as_deref(),
            SoundRow::NeedsYou => self.needs_you.as_deref(),
            SoundRow::Finished => self.finished.as_deref(),
        }
    }
}

/// What a row's list offers, borrowed from the model where it can be: each
/// choice a `(value, name)`, `first`, then `listed`, then the value set by
/// its own name if it is none of those, so a value set by hand, or no
/// longer installed, still shows and stays picked.
pub struct Choices<'a> {
    first: (&'static str, Said),
    listed: Listed<'a>,
    /// The value set, when it is none of the others.
    extra: Option<&'a str>,
}

/// The choices a list has between its first and the value set.
pub(super) enum Listed<'a> {
    /// The voices, `(identifier, name)`.
    Voices(&'a [(String, String)]),
    /// The system sounds, each its own name.
    Sounds(&'a [String]),
    /// Choices made for the list, `(value, name)`.
    Made(Vec<(String, Said)>),
}

impl<'a> Listed<'a> {
    fn len(&self) -> usize {
        match self {
            Listed::Voices(voices) => voices.len(),
            Listed::Sounds(sounds) => sounds.len(),
            Listed::Made(choices) => choices.len(),
        }
    }

    fn get(&self, index: usize) -> Option<(&str, Said)> {
        match self {
            Listed::Voices(voices) => voices.get(index).map(|(id, name)| (id.as_str(), Theirs::name(name).into())),
            Listed::Sounds(sounds) => sounds.get(index).map(|name| (name.as_str(), Theirs::name(name).into())),
            Listed::Made(choices) => choices.get(index).map(|(value, name)| (value.as_str(), name.clone())),
        }
    }

    fn position(&self, value: &str) -> Option<usize> {
        match self {
            Listed::Voices(voices) => voices.iter().position(|(id, _)| id == value),
            Listed::Sounds(sounds) => sounds.iter().position(|name| name == value),
            Listed::Made(choices) => choices.iter().position(|(made, _)| made == value),
        }
    }
}

impl<'a> Choices<'a> {
    /// `first`, then `listed`, then `set` if it is none of those.
    pub(super) fn new(first: (&'static str, Message), listed: Listed<'a>, set: &'a str) -> Choices<'a> {
        let known = set == first.0 || listed.position(set).is_some();
        Choices { first: (first.0, first.1.into()), listed, extra: (!known).then_some(set) }
    }

    /// How many choices there are.
    pub fn count(&self) -> usize {
        1 + self.listed.len() + usize::from(self.extra.is_some())
    }

    /// Choice `index`, `(value, name)`.
    pub fn get(&self, index: usize) -> Option<(&str, Said)> {
        let listed = self.listed.len();
        match index {
            0 => Some(self.first.clone()),
            i if i <= listed => self.listed.get(i - 1),
            i if i == listed + 1 => self.extra.map(|value| (value, Theirs::name(value).into())),
            _ => None,
        }
    }

    /// Where `value` is among the choices.
    pub fn position(&self, value: &str) -> Option<usize> {
        if value == self.first.0 {
            return Some(0);
        }
        match self.listed.position(value) {
            Some(i) => Some(i + 1),
            None => (self.extra == Some(value)).then_some(self.listed.len() + 1),
        }
    }

    /// Every choice, in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, Said)> + '_ {
        (0..self.count()).filter_map(|i| self.get(i))
    }
}

/// The values `row`'s list offers, where they may change while it is open.
fn offered(row: DropdownRow, choices: &Choices<'_>) -> Option<Vec<String>> {
    matches!(row, DropdownRow::Layout | DropdownRow::Snippet(_) | DropdownRow::QuickActionTarget)
        .then(|| choices.iter().map(|(value, _)| value.to_string()).collect())
}

/// Scroll `list` so its selected row, of `n`, is among those shown.
fn keep_in_view(list: &mut Dropdown, n: usize) {
    if list.selected < list.top {
        list.top = list.selected;
    } else if list.selected >= list.top + DROPDOWN_ROWS {
        list.top = list.selected + 1 - DROPDOWN_ROWS;
    }
    list.top = list.top.min(n.saturating_sub(DROPDOWN_ROWS));
}

impl Workspace {
    /// Say which system sounds the sound rows offer: kept sorted (letters
    /// before case), each once, and never `off`, which names no sound.
    pub fn set_system_sounds(&mut self, mut sounds: Vec<String>) {
        sounds.retain(|name| name != "off");
        sounds.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b)));
        sounds.dedup();
        self.sounds.choices.system = sounds;
    }

    /// The system sounds the sound rows offer.
    pub fn system_sounds(&self) -> &[String] {
        &self.sounds.choices.system
    }

    /// What `row`'s list offers, in its order.
    pub fn dropdown_choices(&self, row: DropdownRow) -> Choices<'_> {
        let set = self.dropdown_set(row);
        match row {
            DropdownRow::Layout => {
                let choices = self.layout_names().skip(1).map(|id| (id.into(), names::display(id))).collect();
                Choices { first: (YORI, names::display(YORI)), listed: Listed::Made(choices), extra: None }
            }
            DropdownRow::Voice => {
                Choices::new(("system", settings::choice_system()), Listed::Voices(self.echo.voices()), set)
            }
            DropdownRow::MicDevice => {
                Choices::new(("system", settings::choice_system()), Listed::Voices(self.mic.devices()), set)
            }
            DropdownRow::Sound(_) => {
                Choices::new(("off", settings::choice_off()), Listed::Sounds(&self.sounds.choices.system), set)
            }
            DropdownRow::Snippet(row) => self.snippet_choices(row, set),
            DropdownRow::QuickActionTarget => self.quick_action_target_choices(set),
        }
    }

    /// The value `row` has set: `system` for the system's voice, `off`
    /// for no sound, nothing for a snippet that names none.
    pub fn dropdown_set(&self, row: DropdownRow) -> &str {
        match row {
            DropdownRow::Layout => self.win().layout.showing(),
            DropdownRow::Voice => self.echo.voice.as_deref().unwrap_or("system"),
            DropdownRow::MicDevice => self.mic.device.as_deref().unwrap_or("system"),
            DropdownRow::Sound(sound) => self.sounds.choices.set(sound).unwrap_or("off"),
            DropdownRow::Snippet(row) => self.snippet_choice(row),
            DropdownRow::QuickActionTarget => self.quick_action_target_choice(),
        }
    }

    /// The name of the value `row` has set, as its button says it.
    pub fn dropdown_shows(&self, row: DropdownRow) -> Said {
        let set = self.dropdown_set(row);
        if row == DropdownRow::Layout {
            return names::display(set);
        }
        let choices = self.dropdown_choices(row);
        choices.position(set).and_then(|i| choices.get(i)).map_or_else(|| Theirs::name(set).into(), |(_, name)| name)
    }

    /// `row`'s button clicked: its list opens on the value set (the first
    /// row when none matches), closing any other list and the pane and
    /// new-tab menus; open already, it closes.
    pub fn toggle_dropdown(&mut self, row: DropdownRow) {
        if self.win_mut().dropdown.take().is_some_and(|open| open.row == row) {
            return;
        }
        let choices = self.dropdown_choices(row);
        let selected = choices.position(self.dropdown_set(row)).unwrap_or(0);
        let mut list = Dropdown { row, selected, top: 0, offered: offered(row, &choices) };
        keep_in_view(&mut list, choices.count());
        let win = self.win_mut();
        win.pane_menu = None;
        win.new_tab_menu = None;
        win.dropdown = Some(list);
    }

    /// Move the open list's selection by `by` rows, held at its ends,
    /// scrolling to keep it in view.
    pub fn dropdown_step(&mut self, by: isize) {
        let Some(row) = self.win().dropdown.as_ref().map(|list| list.row) else { return };
        let n = self.dropdown_choices(row).count();
        let Some(list) = self.win_mut().dropdown.as_mut() else { return };
        list.selected = (list.selected as isize + by).clamp(0, n as isize - 1) as usize;
        keep_in_view(list, n);
    }

    /// Scroll the open list by `rows` (the wheel), held within what there is.
    pub fn dropdown_scroll(&mut self, rows: isize) {
        let Some(row) = self.win().dropdown.as_ref().map(|list| list.row) else { return };
        let most = self.dropdown_choices(row).count().saturating_sub(DROPDOWN_ROWS) as isize;
        let Some(list) = self.win_mut().dropdown.as_mut() else { return };
        list.top = (list.top as isize + rows).clamp(0, most) as usize;
    }

    /// Pick the open list's row `index` (the selected one, for `None`):
    /// the list closes, and its row and the value picked are returned for
    /// the window to write (and preview).
    pub fn dropdown_pick(&mut self, index: Option<usize>) -> Option<(DropdownRow, String)> {
        let list = self.win_mut().dropdown.take()?;
        if self.is_stale(&list) {
            return None;
        }
        let choices = self.dropdown_choices(list.row);
        let (value, _) = choices.get(index.unwrap_or(list.selected))?;
        Some((list.row, value.to_string()))
    }

    /// A form closed or the list no longer offers the same values in order.
    fn is_stale(&self, list: &Dropdown) -> bool {
        let available = match list.row {
            DropdownRow::Layout => true,
            DropdownRow::Snippet(_) => self.settings_section == Section::Snippets && self.snippets.draft.is_some(),
            DropdownRow::QuickActionTarget => {
                self.settings_section == Section::QuickActions
                    && self.quick_actions.draft.as_ref().is_some_and(|d| !d.does.is_group())
            }
            _ => return false,
        };
        !available || list.offered != offered(list.row, &self.dropdown_choices(list.row))
    }

    /// Close stale lists and those whose settings tab is hidden.
    pub fn close_hidden_dropdowns(&mut self) {
        let stale: Vec<_> = self
            .windows
            .iter()
            .filter_map(|(&window, view)| {
                let list = view.dropdown.as_ref()?;
                let focused = self
                    .settings_tab
                    .is_some_and(|pane| self.layout.active_in(window).is_some_and(|t| t.root.contains(pane)));
                let layouts = list.row == DropdownRow::Layout
                    && self.settings_section == Section::Layouts
                    && self.has_settings(window);
                (self.is_stale(list) || !(focused || layouts)).then_some(window)
            })
            .collect();
        for window in stale {
            self.change_view(window, |view| view.dropdown = None);
        }
    }

    /// `state`'s `dropdown`: the open list's row, the names it offers, the
    /// row the keys are on, the first shown and how many show at once;
    /// null while none is open.
    pub fn dropdown_json(&self) -> Value {
        let Some(list) = &self.win().dropdown else { return Value::Null };
        let choices = self.dropdown_choices(list.row);
        json!({
            "row": list.row.key(),
            "items": choices.iter().map(|(_, name)| self.languages.show(&name).text().to_string()).collect::<Vec<_>>(),
            "selected": list.selected,
            "top": list.top,
            "rows": choices.count().min(DROPDOWN_ROWS),
        })
    }
}

#[cfg(test)]
mod tests;
