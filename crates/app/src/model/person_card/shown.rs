//! What a person card says and offers, worked out from what the daemon
//! told: the session's listing, who has access (an Owner's), the chat's
//! roles, and who looks at a terminal. Nothing is guessed (D27), nothing
//! kept: a card says it again each time it is drawn.

use super::Drawn;
use crate::language::messages::{panes, sharing, words};
use crate::language::{Said, Theirs};
use crate::model::machines::{MachineId, SessionView};
use crate::model::presence;
use crate::model::role_words::role_word;
use crate::model::share::{Access, doing_of};
use yori_client::{Fingerprint, Member, Role};

/// What decides a card's words and buttons besides whom it shows.
pub struct Facts<'a> {
    /// The session's machine's name.
    pub machine_name: &'a str,
    /// The session's name.
    pub session_name: &'a str,
    /// This home is an Owner of the session's machine (its grant).
    pub viewer_owns: bool,
    /// The session as its machine last listed it; `None` once it isn't.
    pub listing: Option<&'a SessionView>,
    /// Who has access, as last read: an Owner's only, `None` until read.
    pub access: Option<&'a Access>,
    /// The role the session's chat gives each key it knows.
    pub chat_roles: Vec<(Fingerprint, Role)>,
    /// The connections looking at the terminal of the pane bar it was
    /// drawn in, now.
    pub looking: &'a [Member],
    /// Why the machine can't be asked now, in words.
    pub unreachable: Option<Said>,
}

/// What a card says and offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// "kai", "you", "studio".
    pub name: Said,
    /// Their initials, as the avatar clicked has them.
    pub initials: String,
    /// Their colour, as the avatar clicked has it.
    pub colour: usize,
    /// "editor · here · watching", "studio · owner · here · driving
    /// api/1", "no access to api now".
    pub line: Said,
    /// "key 4f2c…a91e".
    pub key: Said,
    /// The session's name, as the card says it.
    pub session: String,
    /// Its buttons.
    pub controls: Controls,
}

/// A card's buttons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Controls {
    /// None: an owner, you, or anyone a member looks at.
    None,
    /// An Owner's view of a member of the session: the role choice and
    /// Remove.
    Member {
        /// Their role in the session, as who has access says.
        role: Role,
        /// Why they take no click now: the machine can't be asked.
        dimmed: Option<Said>,
    },
}

/// What the daemon's facts give as someone's role in the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Known {
    /// One of the machine's owners.
    Owner,
    /// A member's grant in the session, as who has access says (an
    /// Owner's view): the role choice applies.
    Granted(Role),
    /// A role as the listing or the chat says it.
    Listed(Role),
    /// An Owner's view: who has access gives them no role here.
    NoAccess,
    /// A member's view: no fact gives them a role.
    NoRole,
    /// An Owner's view before who has access is read: no role said yet.
    Unread,
}

/// What `drawn`'s card says and offers, by `facts`.
pub fn shown(drawn: &Drawn, facts: &Facts) -> Shown {
    let known = known(drawn, facts);
    let name = match (drawn.you, drawn.owners) {
        (true, _) => panes::you().into(),
        (false, true) => Theirs::name(facts.machine_name).into(),
        (false, false) => Theirs::name(&drawn.name).into(),
    };
    let controls = match known {
        Known::Granted(role) if facts.viewer_owns && !drawn.you && !drawn.owners => {
            Controls::Member { role, dimmed: facts.unreachable.clone() }
        }
        _ => Controls::None,
    };
    Shown {
        name,
        initials: drawn.initials.clone(),
        colour: drawn.colour,
        line: line(drawn, facts, known),
        key: sharing::key(Theirs::id(drawn.key.short())).into(),
        session: facts.session_name.to_string(),
        controls,
    }
}

/// Their role, in the order the daemon's facts decide it: the machine's
/// own key and the owners drawn as one are owners (its own socket's grant;
/// members are never owners); for an Owner, who has access once read;
/// else the listing, then the chat.
fn known(drawn: &Drawn, facts: &Facts) -> Known {
    if drawn.owners || machine_key(&drawn.machine) == Some(drawn.key) {
        return Known::Owner;
    }
    if let Some(access) = facts.access.filter(|_| facts.viewer_owns) {
        if access.trusted.devices.iter().any(|d| d.fingerprint == drawn.key) {
            return Known::Owner;
        }
        return match access.role_in(&drawn.key, &drawn.session) {
            Some(Role::Owner) => Known::Owner,
            Some(role) => Known::Granted(role),
            None => Known::NoAccess,
        };
    }
    let listed = listed_role(drawn, facts.listing);
    let chat = facts.chat_roles.iter().find(|(k, _)| *k == drawn.key).map(|(_, r)| *r);
    match (listed.or(chat), facts.viewer_owns) {
        (Some(Role::Owner), _) => Known::Owner,
        (Some(role), _) => Known::Listed(role),
        (None, true) => Known::Unread,
        (None, false) => Known::NoRole,
    }
}

/// The machine's own key: a connection on its own socket is its owner.
fn machine_key(machine: &MachineId) -> Option<Fingerprint> {
    Fingerprint::parse(machine.as_str())
}

/// The highest role the listing gives any connection of theirs.
fn listed_role(drawn: &Drawn, listing: Option<&SessionView>) -> Option<Role> {
    let listing = listing?;
    let mine = |m: &&Member| presence::key_of(m, &drawn.machine) == Some(drawn.key);
    let members = listing.terminals.iter().flat_map(|t| t.watchers.iter().chain(t.driver.iter()));
    members.filter(mine).map(|m| m.role).max()
}

/// The card's line: their role, whether they're here, and whether they
/// look at the pane bar's terminal it was opened from.
fn line(drawn: &Drawn, facts: &Facts, known: Known) -> Said {
    let session = || Theirs::name(facts.session_name);
    let role: Option<Said> = match known {
        Known::NoAccess => return sharing::no_access(session()).into(),
        Known::NoRole => return sharing::no_role(session()).into(),
        Known::Owner if drawn.owners => Some(role_word(Role::Owner).into()),
        Known::Owner => Some(words::joined(Theirs::name(facts.machine_name), role_word(Role::Owner)).into()),
        Known::Granted(role) | Known::Listed(role) => Some(role_word(role).into()),
        Known::Unread => None,
    };
    let theirs = |m: &Member| match drawn.owners {
        true => m.role == Role::Owner,
        false => presence::key_of(m, &drawn.machine) == Some(drawn.key),
    };
    let doing = doing_of(facts.listing, theirs);
    let line = role.map_or_else(|| doing.clone(), |role| words::joined(role, doing.clone()).into());
    if drawn.looking_in.is_some() && facts.looking.iter().any(theirs) {
        return words::joined(line, sharing::looking()).into();
    }
    line
}
