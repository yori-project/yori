//! The **Agents view**: a tab of this device's own
//! that lists every agent the app shows, most urgent first, one row
//! each.
//!
//! It reads the one list ([`super::agent_list::listed`]), so it never
//! disagrees with the agents section or the rail; what is here is only how
//! the view groups, orders and words that list, and which button each row
//! offers. What each button does is the workspace's
//! (`workspace/agents_view.rs`); drawing it is `ui/agents_view.rs`.

use super::agent_list::Listed;
use super::machines::MachineId;
use super::sidebar::heading;
use crate::language::messages::{agents, commands, panes, words};
use crate::language::{Message, Said, Theirs};
use std::time::Duration;
use yori_client::Role;
use yori_client::agents::{State, urgency};

/// How the view orders its rows: this device's own, kept in
/// `window-state.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "String", into = "&'static str")]
pub enum Order {
    /// Grouped by state, most urgent first (the board's).
    #[default]
    Urgency,
    /// Grouped by machine in the sidebar's order, the states inside each
    /// most urgent first.
    Machine,
}

impl Order {
    /// Its word in `window-state.json` and `state`.
    pub fn word(self) -> &'static str {
        match self {
            Order::Urgency => "urgency",
            Order::Machine => "machine",
        }
    }

    /// The order a word names; `None` for one this build doesn't know.
    pub fn from_word(word: &str) -> Option<Order> {
        match word {
            "urgency" => Some(Order::Urgency),
            "machine" => Some(Order::Machine),
            _ => None,
        }
    }

    /// Its choice's words, as the board's segmented control says them.
    pub fn label(self) -> Message {
        match self {
            Order::Urgency => agents::by_urgency(),
            Order::Machine => agents::by_machine(),
        }
    }
}

/// Read from its word in `window-state.json`: a word this build doesn't know
/// isn't one, and is kept as it was.
impl TryFrom<String> for Order {
    type Error = String;

    fn try_from(word: String) -> Result<Order, String> {
        Order::from_word(&word).ok_or(word)
    }
}

/// Written as its word.
impl From<Order> for &'static str {
    fn from(value: Order) -> &'static str {
        value.word()
    }
}

/// The one button a row offers (D26 for who may drive).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// Needs you, and you may drive it now (you drive, or nobody does):
    /// goes to its pane, focused.
    Answer,
    /// Needs you, someone else drives, and you're an Editor there: asks to
    /// drive, as the pane bar's "ask", then goes to its pane.
    AskToDrive,
    /// Needs you, someone else drives, and you're an Owner there: takes
    /// it, as the pane bar's "take", then goes to its pane.
    Take,
    /// Finished: goes to its pane, where viewing it sees the turn.
    Review,
    /// Anything else (and a Viewer's agent that needs you): goes to its pane.
    Open,
}

impl Button {
    /// Its words (the board's "Peek" is Open).
    pub fn label(self) -> Message {
        match self {
            Button::Answer => agents::answer(),
            Button::AskToDrive => commands::ask(),
            Button::Take => agents::take(),
            Button::Review => agents::review(),
            Button::Open => words::open(),
        }
    }

    /// Every button, for measuring the widest.
    pub const ALL: [Button; 5] = [Button::Answer, Button::AskToDrive, Button::Take, Button::Review, Button::Open];
}

/// Which button `a`'s row offers: by its state, who drives it and
/// this person's role there (an Owner on a machine this home owns).
pub fn button(a: &Listed) -> Button {
    match a.state {
        State::NeedsYou => {
            let free = a.driver.as_ref().is_none_or(|d| d.is_you);
            match a.role {
                // A Viewer never drives (D26): it can only look.
                Some(Role::Viewer) | None => Button::Open,
                _ if free => Button::Answer,
                Some(Role::Owner) => Button::Take,
                Some(Role::Editor) => Button::AskToDrive,
            }
        }
        State::Finished => Button::Review,
        State::Working | State::Idle | State::Exited => Button::Open,
    }
}

/// Who a row says (the board's words): who started it ("started by
/// you", "kai's agent"), or for a helper whose ("helper of refactor
/// auth", its parent's line), then who drives ("you
/// drive", "kai drives") and who else watches ("kai, mia watching"), each
/// part after " · ". `None` when nothing is known of any.
pub fn who(a: &Listed) -> Option<Said> {
    let parts = [started_words(a), driver_words(a), watching_words(&other_watchers(a))];
    Said::line(parts.into_iter().flatten().map(Said::from))
}

/// Who started `a`, or for a helper whose it is.
fn started_words(a: &Listed) -> Option<Message> {
    if let Some(parent) = &a.helper_of {
        return Some(agents::helper_of(Theirs::name(parent)));
    }
    match &a.started_by {
        Some(p) if p.is_you => Some(agents::started_by_you()),
        Some(p) if !p.name.is_empty() => Some(agents::agent_of(Theirs::name(&p.name))),
        _ => None,
    }
}

/// Who drives `a`.
fn driver_words(a: &Listed) -> Option<Message> {
    match &a.driver {
        Some(d) if d.is_you => Some(panes::you_drive()),
        Some(d) if !d.name.is_empty() => Some(panes::drives(Theirs::name(&d.name))),
        _ => None,
    }
}

/// Everyone else who watches `a`: not you, not the driver, each person once
/// (one person may watch from several connections).
fn other_watchers(a: &Listed) -> Vec<&str> {
    let mut others: Vec<&str> = Vec::new();
    for m in &a.watchers {
        let driver = a.driver.as_ref().is_some_and(|d| d.name == m.name && d.fingerprint == m.fingerprint);
        if m.is_you || driver || m.name.is_empty() || others.contains(&m.name.as_str()) {
            continue;
        }
        others.push(&m.name);
    }
    others
}

/// Who else watches, the first two by name.
fn watching_words(others: &[&str]) -> Option<Message> {
    let names = Said::list(others.iter().take(2).map(|name| Theirs::name(*name).into()))?;
    Some(match others.len() {
        0..=2 => agents::watching(names),
        all => agents::watching_more(names, all as u64 - 2),
    })
}

/// How long a row has been in its state, as the board's mono "2m": under
/// a minute "<1m", then minutes ("14m"), then hours and minutes ("1h 5m",
/// "3h"), then days ("2d"). It moves on once a minute at most.
pub fn age(held: Duration) -> Message {
    let n = |n: u64| Theirs::number(n);
    let m = held.as_secs() / 60;
    match m {
        0 => words::for_under_a_minute(),
        1..60 => words::for_whole_minutes(n(m)),
        60..1440 if m.is_multiple_of(60) => words::for_whole_hours(n(m / 60)),
        60..1440 => words::for_hours(n(m / 60), n(m % 60)),
        _ => words::for_days(n(m / 1440)),
    }
}

/// How long until [`age`] says something else for an agent held `held`:
/// the next whole minute.
pub fn until_next_age(held: Duration) -> Duration {
    let into = held.as_millis() % 60_000;
    Duration::from_millis((60_000 - into) as u64)
}

/// One row of the view, with what it says.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The agent, as the one list has it.
    pub agent: Listed,
    /// Who: [`who`].
    pub who: Option<Said>,
    /// How long in this state, where that is known: [`age`].
    pub age: Option<Message>,
    /// Its button.
    pub button: Button,
}

impl Row {
    fn of(agent: Listed) -> Row {
        let age = agent.held.filter(|_| agent.state != State::Exited).map(age);
        Row { who: who(&agent), age, button: button(&agent), agent }
    }
}

/// What a group is of.
#[derive(Debug, Clone, PartialEq)]
pub enum Heading {
    /// A state ("Needs you"), by urgency.
    State(State),
    /// A machine, by machine: its id and name here.
    Machine(MachineId, String),
}

/// One group of rows, headed "TITLE · count".
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// What it groups.
    pub heading: Heading,
    /// Its rows, in order.
    pub rows: Vec<Row>,
}

impl Group {
    /// Its title in plain case (drawn in capitals): the state's heading,
    /// as the agents section has it, or the machine's name.
    pub fn title(&self) -> Said {
        match &self.heading {
            Heading::State(s) => heading(*s),
            Heading::Machine(_, name) => Theirs::name(name).into(),
        }
    }
}

/// Everything the view shows, from the one list.
#[derive(Debug, Clone, PartialEq)]
pub struct Listing {
    /// The groups, each with rows, in order.
    pub groups: Vec<Group>,
    /// What it says instead when it lists nothing.
    pub empty: Option<Message>,
}

/// The view's groups for `agents` (the one list, in the sidebar's order),
/// in `order`, only this person's with `mine_only`: each group only
/// when it has rows; in a group most urgent first, and in a state the one
/// in it longest first ([`urgency`]), else as listed.
pub fn listing(agents: Vec<Listed>, order: Order, mine_only: bool) -> Listing {
    let any = !agents.is_empty();
    let mut rows: Vec<Row> = agents.into_iter().filter(|a| !mine_only || a.mine()).map(Row::of).collect();
    // Machines as the sidebar has them: the order the list first names
    // them in, before the rows are sorted.
    let mut machines: Vec<(MachineId, String)> = Vec::new();
    for r in &rows {
        if !machines.iter().any(|(m, _)| *m == r.agent.machine) {
            machines.push((r.agent.machine.clone(), r.agent.machine_name.clone()));
        }
    }
    // Stable: equals keep the sidebar's order.
    rows.sort_by_key(|r| urgency(r.agent.state, r.agent.held.unwrap_or_default()));
    let groups: Vec<Group> = match order {
        Order::Urgency => State::ALL
            .into_iter()
            .map(|state| Group {
                heading: Heading::State(state),
                rows: rows.iter().filter(|r| r.agent.state == state).cloned().collect(),
            })
            .filter(|g| !g.rows.is_empty())
            .collect(),
        Order::Machine => machines
            .into_iter()
            .map(|(m, name)| Group {
                rows: rows.iter().filter(|r| r.agent.machine == m).cloned().collect(),
                heading: Heading::Machine(m, name),
            })
            .collect(),
    };
    let empty = groups.is_empty().then(|| if any && mine_only { agents::none_yours() } else { agents::none() });
    Listing { groups, empty }
}

/// What a narrow view leaves out of its rows: who first, then how
/// long. Every row drops the same, so the columns stay lined up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dropped {
    /// Who is left out.
    pub who: bool,
    /// How long is left out.
    pub age: bool,
}

/// The least room a row's line (and where under it) keeps before the row
/// drops who, then how long.
pub const LINE_MIN: f32 = 200.0;
/// Who's column: at least this wide (the board's `min-width: 150px`)...
pub const WHO_MIN: f32 = 150.0;
/// ...and at most this, its words cut to fit.
pub const WHO_MAX: f32 = 260.0;
/// How long's column (the board's `min-width: 56px`).
pub const AGE_W: f32 = 56.0;
/// Between a row's parts (the board's `gap: 14px`).
pub const GAP: f32 = 14.0;

/// What a row `inside` wide (inside its padding) leaves out, its fixed
/// parts (the dot, the mark, the button and their gaps) `fixed` wide and
/// its who column `who` wide: who goes once the line would have less than
/// [`LINE_MIN`], then how long.
pub fn dropped(inside: f32, fixed: f32, who: f32) -> Dropped {
    let line = inside - fixed;
    if line - (who + GAP) - (AGE_W + GAP) >= LINE_MIN {
        Dropped::default()
    } else if line - (AGE_W + GAP) >= LINE_MIN {
        Dropped { who: true, age: false }
    } else {
        Dropped { who: true, age: true }
    }
}

#[cfg(test)]
mod tests;
