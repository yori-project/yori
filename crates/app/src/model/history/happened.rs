//! What a history entry says, from the daemon's values (who, how, which
//! terminal), as `yori history` prints it: `yori_client::history::words` has
//! the same sentences in English alone, and a test holds the two together.
//! They differ in one thing: the command sets the thousands of a count apart
//! ("1,000 entries"), which each language does its own way, so here a count
//! is its digits alone.

mod control;

use crate::language::messages::{history, panes};
use crate::language::{Message, Said, Theirs};
use crate::model::presence::called;
use crate::model::role_words::{a_role, role_word};
use yori_client::{Happened, InviteEnd, Person, Role, peer_text};

/// What `happened`, as one line without its time: "kai took control of
/// api/1 from laptop".
pub fn line(happened: &Happened) -> Message {
    match happened {
        Happened::Joined { .. } | Happened::Left { .. } | Happened::Role { .. } => membership(happened),
        Happened::InviteMade { by, role, seconds, .. } => code_made(by, *role, *seconds),
        Happened::InviteUsed { by, role, .. } => history::let_in(person(by), a_role(*role)),
        Happened::InviteEnded { how, by, .. } => code_ended(how, by.as_ref()),
        Happened::Control { address, moved, .. } => control::line(&terminal(address), moved),
        Happened::HelperStarted { .. }
        | Happened::TypedInto { .. }
        | Happened::TakenPrivate { .. }
        | Happened::MicUsed { .. } => orchestration(happened),
        Happened::Dropped { entries } => history::dropped(*entries),
        Happened::TypingDropped { entries } => history::typing_dropped(*entries),
        Happened::SessionEnded => history::session_ended(),
        Happened::TerminalStarted { .. }
        | Happened::TerminalEnded { .. }
        | Happened::TerminalLost { .. }
        | Happened::TerminalRemoved { .. }
        | Happened::TerminalKept { .. } => terminal_life(happened),
    }
}

/// Someone, by their name on the session's machine.
fn person(who: &Person) -> Said {
    called(&peer_text(&who.name))
}

/// A terminal, by its address.
fn terminal(address: &str) -> Theirs {
    Theirs::address(peer_text(address))
}

// Each family below is asked by `line` for its own entries only: any other
// is a mistake there, and says so.

/// Who joined or left a session, and how their role changed.
fn membership(happened: &Happened) -> Message {
    match happened {
        Happened::Joined { who, role, invite: None } => history::joined(person(who), a_role(*role)),
        Happened::Joined { who, role, invite: Some(_) } => history::joined_with_code(person(who), a_role(*role)),
        Happened::Left { who } => history::left(person(who)),
        Happened::Role { who, was, now, by } => role_changed(who, *was, *now, by.as_ref()),
        _ => unreachable!("not a member's entry: {happened:?}"),
    }
}

/// How `who`'s role `was` changed to what it is `now`, and `by` whom.
fn role_changed(who: &Person, was: Option<Role>, now: Option<Role>, by: Option<&Person>) -> Message {
    match (now, by) {
        (Some(role), Some(by)) => history::made_role(person(by), person(who), a_role(role)),
        (Some(role), None) => history::has_role(person(who), a_role(role)),
        (None, Some(by)) if by.name == who.name => history::gave_up_access(person(who)),
        (None, Some(by)) => match was {
            Some(role) => history::removed_role(person(by), person(who), role_word(role)),
            None => history::removed(person(by), person(who)),
        },
        (None, None) => history::lost_access(person(who)),
    }
}

/// A key code made, and what it is for.
fn code_made(by: &Person, role: Role, seconds: u32) -> Message {
    let time = lasts(seconds);
    match role {
        Role::Viewer => history::code_to_watch(person(by), time),
        _ => history::code_to_drive(person(by), time),
    }
}

/// How long a key code works: "10 min", "1 h", "45 s".
fn lasts(seconds: u32) -> Message {
    match seconds {
        s if s >= 3600 && s % 3600 == 0 => history::hours(u64::from(s / 3600)),
        s if s >= 60 && s % 60 == 0 => history::minutes(u64::from(s / 60)),
        s => history::seconds(u64::from(s)),
    }
}

/// How a key code ended, and who ended it.
fn code_ended(how: &InviteEnd, by: Option<&Person>) -> Message {
    match how {
        InviteEnd::Revoked => match by {
            Some(by) => history::code_revoked_by(person(by)),
            None => history::code_revoked(),
        },
        InviteEnd::Expired => history::code_expired(),
        InviteEnd::Failed => history::code_failed(),
        InviteEnd::SessionEnded => history::code_session_ended(),
        InviteEnd::Used { by } => history::code_used(Theirs::name(peer_text(by))),
        InviteEnd::Said(why) => history::code_ended_because(Said::AsSent(peer_text(why))),
        // Never in a history: the reader's own connection, not the invite.
        InviteEnd::Disconnected => history::code_ended(),
    }
}

/// A terminal started, ended, lost, removed or kept.
fn terminal_life(happened: &Happened) -> Message {
    match happened {
        Happened::TerminalStarted { address, by, command, .. } => started(address, by.as_ref(), command),
        Happened::TerminalEnded { address, code, by, .. } => ended(address, *code, by.as_ref()),
        Happened::TerminalLost { address, .. } => history::lost(terminal(address)),
        Happened::TerminalRemoved { address, by: Some(by), .. } => {
            history::terminal_removed_by(person(by), terminal(address))
        }
        Happened::TerminalRemoved { address, by: None, .. } => history::terminal_removed(terminal(address)),
        Happened::TerminalKept { address, keep: true, by, .. } => history::kept(person(by), terminal(address)),
        Happened::TerminalKept { address, keep: false, by, .. } => history::not_kept(person(by), terminal(address)),
        _ => unreachable!("not a terminal's entry: {happened:?}"),
    }
}

/// Who started a terminal, and with what; or that it came back, kept.
fn started(address: &str, by: Option<&Person>, command: &str) -> Message {
    let command = peer_text(command);
    match by {
        Some(by) if command.is_empty() => history::started(person(by), terminal(address)),
        Some(by) => history::started_with(person(by), terminal(address), Theirs::code(command)),
        None => history::came_back(terminal(address)),
    }
}

/// A terminal's program ended: by whom, when a person ended it, and its
/// exit code, when it had one.
fn ended(address: &str, code: Option<u32>, by: Option<&Person>) -> Message {
    let terminal = terminal(address);
    match (by, code) {
        (Some(by), Some(code)) => history::ended_by_with(person(by), terminal, Theirs::number(code)),
        (Some(by), None) => history::ended_by(person(by), terminal),
        (None, Some(code)) => history::ended_with(terminal, Theirs::number(code)),
        (None, None) => history::ended_by_signal(terminal),
    }
}

/// A helper started, typing into a terminal as an agent does, or a terminal
/// moved to a private session.
fn orchestration(happened: &Happened) -> Message {
    match happened {
        Happened::HelperStarted { address, parent_address, by, .. } => {
            history::helper_started(terminal(parent_address), person(by), terminal(address))
        }
        Happened::TypedInto { address, by, from_address, times, .. } => {
            let typed = match from_address {
                Some(from) => history::typed_from(terminal(from), person(by), terminal(address)),
                None => history::typed_as_agent(person(by), terminal(address)),
            };
            if *times > 1 { history::times(typed, *times) } else { typed }
        }
        Happened::TakenPrivate { address, to, by, .. } => {
            history::taken_private(person(by), terminal(address), terminal(to))
        }
        Happened::MicUsed { address, by, times, .. } => {
            let used = history::mic_used(person(by), terminal(address));
            if *times > 1 { history::times(used, *times) } else { used }
        }
        _ => unreachable!("not an orchestration entry: {happened:?}"),
    }
}

/// What kind of thing an entry records, as the tag beside it says: who has
/// access, an invite, who drives or types, a terminal, or the session itself.
pub fn kind(happened: &Happened) -> Message {
    match happened {
        Happened::Joined { .. } | Happened::Left { .. } | Happened::Role { .. } | Happened::TakenPrivate { .. } => {
            history::kind_access()
        }
        Happened::InviteMade { .. } | Happened::InviteUsed { .. } | Happened::InviteEnded { .. } => {
            history::kind_invite()
        }
        Happened::Control { .. }
        | Happened::TypedInto { .. }
        | Happened::TypingDropped { .. }
        | Happened::MicUsed { .. } => history::kind_drive(),
        Happened::TerminalStarted { .. }
        | Happened::TerminalEnded { .. }
        | Happened::TerminalLost { .. }
        | Happened::TerminalRemoved { .. }
        | Happened::TerminalKept { .. }
        | Happened::HelperStarted { .. } => panes::terminal(),
        Happened::Dropped { .. } | Happened::SessionEnded => history::kind_session(),
    }
}

#[cfg(test)]
mod tests;
