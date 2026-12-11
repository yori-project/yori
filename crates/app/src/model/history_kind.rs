//! What kind of thing a history entry records, as the tag beside it in a
//! history tab says it: who has
//! access, an invite, who drives or types, a terminal, or the session
//! itself. Read from the entry's own kind, never from its words.

use yori_client::Happened;

/// The tag's word for `what`.
pub fn kind(what: &Happened) -> &'static str {
    match what {
        Happened::Joined { .. } | Happened::Left { .. } | Happened::Role { .. } | Happened::TakenPrivate { .. } => {
            "access"
        }
        Happened::InviteMade { .. } | Happened::InviteUsed { .. } | Happened::InviteEnded { .. } => "invite",
        Happened::Control { .. } | Happened::TypedInto { .. } | Happened::TypingDropped { .. } => "drive",
        Happened::TerminalStarted { .. }
        | Happened::TerminalEnded { .. }
        | Happened::TerminalLost { .. }
        | Happened::TerminalRemoved { .. }
        | Happened::TerminalKept { .. }
        | Happened::HelperStarted { .. } => "terminal",
        Happened::Dropped { .. } | Happened::SessionEnded => "session",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yori_client::Person;

    #[test]
    fn each_entry_is_tagged_by_its_own_kind() {
        let who = Person { name: "kai".into(), fingerprint: None, is_you: false, is_this_device: false };
        assert_eq!(kind(&Happened::Left { who: who.clone() }), "access");
        assert_eq!(kind(&Happened::Dropped { entries: 3 }), "session");
        assert_eq!(kind(&Happened::SessionEnded), "session");
    }
}
