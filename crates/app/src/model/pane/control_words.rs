//! What is said when control of a pane's terminal moves or an ask ends.

use crate::language::messages::panes;
use crate::language::{Said, Theirs};
use yori_client::{ControlNews, Person};

/// Whoever is called `name`, or "someone" for one the daemon didn't name.
pub fn called(name: Option<&str>) -> Said {
    match name.filter(|name| !name.is_empty()) {
        Some(name) => Theirs::name(name).into(),
        None => panes::someone().into(),
    }
}

/// The terminal at `address`, or "this terminal" before it has one.
fn terminal(address: Option<&str>) -> Said {
    address.map_or_else(|| panes::this_terminal().into(), |address| Theirs::address(address).into())
}

/// `news` of the terminal at `address`, for the person it is about.
pub(super) fn control_news(news: &ControlNews, address: Option<&str>) -> Said {
    let who = |person: &Option<Person>| called(person.as_ref().map(|p| p.name.as_str()));
    match news {
        ControlNews::Took { by } => panes::took_control(who(by)),
        ControlNews::HandedYou { by } => panes::handed_you(called(Some(&by.name))),
        ControlNews::HandedBack { by } => panes::handed_back(who(by)),
        ControlNews::MadeViewer { by: Some(by), .. } => panes::made_viewer(called(Some(&by.name)), terminal(address)),
        ControlNews::MadeViewer { by: None, by_an_owner: true } => {
            panes::made_viewer(panes::an_owner(), terminal(address))
        }
        ControlNews::MadeViewer { by: None, by_an_owner: false } => panes::viewer_now(terminal(address)),
        ControlNews::NobodyDrives => panes::nobody_drives_now(terminal(address)),
        ControlNews::TurnedDown { by } => panes::said_not_now(who(by)),
        ControlNews::Unanswered { driver } => panes::no_answer(who(driver)),
        ControlNews::AskMoved { to } => panes::ask_moved(called(Some(&to.name))),
        ControlNews::AskerUnanswered { by } => panes::ask_ended(called(Some(&by.name))),
    }
    .into()
}
