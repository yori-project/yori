//! Presence (client.md, Presence): who is in a session,
//! as people rather than connections, each with their **member colour**
//! and **avatar** (product.md), and who looks at a terminal now.
//!
//! A person is a device key: one avatar however many connections they
//! have (the app and a `yori attach` window). A connection on a
//! machine's own socket proves no key: it is that machine's owner, and
//! takes the machine's device key. A colour is a palette entry of
//! the theme's `[members]`, picked by the fingerprint alone, so every
//! client of a session works it out the same, with nothing on the wire;
//! where two people of one session pick the same, the one whose
//! fingerprint sorts later takes the next free one. An avatar is one
//! initial, two only where two people of the session would show the same
//! one. Who looks is a client's report: it decides nothing.

use super::machines::MachineId;
use crate::language::messages::{panes, words};
use crate::language::{Said, Theirs};
use crate::model::machines::SessionView;
use crate::model::role_words::role_word;
use std::collections::BTreeMap;
use yori_client::{Fingerprint, Member, Role};

/// How many member colours a theme has.
pub const COLOURS: usize = 8;

/// The most avatars a pane bar or a session row draws; the rest are "+N".
pub const DRAWN: usize = 3;

/// The palette entry `fingerprint` picks by itself: its 16 hex digits as
/// a number, modulo [`COLOURS`].
pub fn pick(fingerprint: &Fingerprint) -> usize {
    let hex = fingerprint.to_string().replace(' ', "");
    (u64::from_str_radix(&hex, 16).unwrap_or(0) % COLOURS as u64) as usize
}

/// Each person's palette entry among `people` (the fingerprints of one
/// session's people, in any order, repeats allowed): taken in the order
/// their fingerprints sort, each takes the entry it picks, or the next
/// free one after it when that is taken. Past [`COLOURS`] people,
/// nothing is free: a person then keeps their own pick.
pub fn colours(people: impl IntoIterator<Item = Fingerprint>) -> BTreeMap<Fingerprint, usize> {
    let mut sorted: Vec<Fingerprint> = people.into_iter().collect();
    sorted.sort();
    sorted.dedup();
    let mut taken = [false; COLOURS];
    let mut out = BTreeMap::new();
    for fp in sorted {
        let own = pick(&fp);
        let free = (0..COLOURS).map(|step| (own + step) % COLOURS).find(|i| !taken[*i]);
        let entry = free.unwrap_or(own);
        taken[entry] = true;
        out.insert(fp, entry);
    }
    out
}

/// The key a member's connection is, as presence counts people: the one
/// it proved, or on a machine's own socket the machine's (`machine`).
pub fn key_of(member: &Member, machine: &MachineId) -> Option<Fingerprint> {
    member.fingerprint.or_else(|| Fingerprint::parse(machine.as_str()))
}

/// A name's one-letter initial: its first letter or digit, upper case.
pub fn initial(name: &str) -> String {
    name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into())
}

/// A name's two-letter initials: the first letters of its first two
/// words, split at spaces, `-`, `_` and `.` (`mia-thinkpad` is `MT`); a
/// name of one word, its first two letters (`kai` is `KA`).
pub fn two_initials(name: &str) -> String {
    let words: Vec<&str> = name.split([' ', '-', '_', '.']).filter(|w| w.chars().any(char::is_alphanumeric)).collect();
    let letters: String = match words.as_slice() {
        [first, second, ..] => [first, second].iter().filter_map(|w| w.chars().find(|c| c.is_alphanumeric())).collect(),
        [only] => only.chars().filter(|c| c.is_alphanumeric()).take(2).collect(),
        [] => String::new(),
    };
    if letters.is_empty() { "?".into() } else { letters.to_uppercase() }
}

/// Each person's initials among `people` (key and name; one session's):
/// one letter, two only for those whose letter another person shows too.
pub fn initials(people: &[(Fingerprint, String)]) -> BTreeMap<Fingerprint, String> {
    let mut out = BTreeMap::new();
    for (key, name) in people {
        let letter = initial(name);
        let shared = people.iter().any(|(k, n)| k != key && initial(n) == letter);
        out.insert(*key, if shared { two_initials(name) } else { letter });
    }
    out
}

/// One person as presence draws them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Avatar {
    /// Their name: what the session's machine's trust store calls their
    /// key, or the name said on its own socket; empty if neither gives one.
    pub name: String,
    /// Their initials.
    pub initials: String,
    /// Their key (a machine's own socket: the machine's).
    pub key: Option<Fingerprint>,
    /// Their colour: an entry of the theme's `[members]`.
    pub colour: usize,
    /// Their role in the session (said in words only).
    pub role: Role,
    /// This home's own key: you.
    pub you: bool,
    /// They look at this terminal now (any of their connections does).
    pub looking: bool,
}

/// Someone as a sentence names them: "someone" if nothing gives a name.
pub fn called(name: &str) -> Said {
    if name.is_empty() { panes::someone().into() } else { Theirs::name(name).into() }
}

impl Avatar {
    /// What its tooltip says: `kai · editor · 4f2c…a91e`, and
    /// `laptop (you) · owner · …` for you.
    pub fn tooltip(&self) -> Said {
        let name = called(&self.name);
        let name = if self.you { panes::name_you(name).into() } else { name };
        let person = words::joined(name, role_word(self.role));
        match &self.key {
            Some(key) => words::joined(person, Theirs::id(key.short())).into(),
            None => person.into(),
        }
    }
}

/// What a "+N"'s tooltip says of the people `past` the avatars drawn:
/// "and mia, you".
pub fn and_more(past: &[Avatar]) -> Said {
    let name = |a: &Avatar| if a.you { panes::you().into() } else { called(&a.name) };
    panes::and_more(Said::list(past.iter().map(name)).expect("someone past those drawn")).into()
}

/// Who is in `session` on `machine`, by key, with the name its first
/// connection there has: everyone watching or driving any of its
/// terminals, as its listing says, in the order they joined.
pub fn session_people(session: &SessionView, machine: &MachineId) -> Vec<(Fingerprint, String)> {
    let mut out: Vec<(Fingerprint, String)> = Vec::new();
    for t in &session.terminals {
        for m in t.watchers.iter().chain(t.driver.iter()) {
            if let Some(key) = key_of(m, machine)
                && !out.iter().any(|(k, _)| *k == key)
            {
                out.push((key, m.name.clone()));
            }
        }
    }
    out
}

/// The people among `members` (connections, in the order they joined),
/// one avatar per key, those of this home (`local`, or `is_you`) last as
/// one: each with their colour and initials as `session` (everyone in
/// the session: [`session_people`]) has them, and whether any of their
/// connections is among `looking`.
pub fn avatars(
    members: &[Member],
    looking: &[Member],
    session: &[(Fingerprint, String)],
    machine: &MachineId,
    local: &MachineId,
) -> Vec<Avatar> {
    let mut everyone: Vec<(Fingerprint, String)> = session.to_vec();
    for m in members {
        if let Some(key) = key_of(m, machine)
            && !everyone.iter().any(|(k, _)| *k == key)
        {
            everyone.push((key, m.name.clone()));
        }
    }
    let colours = colours(everyone.iter().map(|(k, _)| *k));
    let initials = initials(&everyone);
    let is_you = |m: &Member| m.is_you || key_of(m, machine).is_some_and(|k| &MachineId::of(&k) == local);
    let mut others: Vec<Avatar> = Vec::new();
    let mut you: Option<Avatar> = None;
    for m in members {
        let key = key_of(m, machine);
        let looks = looking.iter().any(|l| l.id == m.id);
        let mine = is_you(m);
        // Two with neither a key nor a name may be two people.
        let same_person = |a: &Avatar| a.key == key && (key.is_some() || (a.name == m.name && !m.name.is_empty()));
        let same = |a: &Avatar| if mine { a.you } else { !a.you && same_person(a) };
        let found = if mine { you.as_mut() } else { others.iter_mut().find(|a| same(a)) };
        if let Some(a) = found {
            a.looking |= looks;
            a.role = a.role.max(m.role);
            continue;
        }
        let avatar = Avatar {
            name: m.name.clone(),
            initials: key.and_then(|k| initials.get(&k).cloned()).unwrap_or_else(|| initial(&m.name)),
            key,
            colour: key.and_then(|k| colours.get(&k).copied()).unwrap_or(0),
            role: m.role,
            you: mine,
            looking: looks,
        };
        if mine {
            you = Some(avatar);
        } else {
            others.push(avatar);
        }
    }
    others.extend(you);
    others
}

/// The others in `session` on `machine` (not you: this home, `local`),
/// one avatar per person, in the order they joined: a session row's in
/// the sidebar, as the Workspace board draws "K" and "M".
pub fn others_in(session: &SessionView, machine: &MachineId, local: &MachineId) -> Vec<Avatar> {
    let members: Vec<Member> =
        session.terminals.iter().flat_map(|t| t.watchers.iter().chain(t.driver.iter())).cloned().collect();
    let people = session_people(session, machine);
    avatars(&members, &[], &people, machine, local).into_iter().filter(|a| !a.you).collect()
}

/// The owner of a machine that shares a session with you, as its row
/// under "Shared with you" draws them (the board's "K"): the
/// machine's name and key, in the colour that key has in `session`
/// (when its listing is known).
pub fn owner_of(name: &str, machine: &MachineId, session: Option<&SessionView>) -> Option<Avatar> {
    let key = Fingerprint::parse(machine.as_str())?;
    let people = session.map(|s| session_people(s, machine)).unwrap_or_default();
    Some(Avatar {
        name: name.to_string(),
        initials: initial(name),
        key: Some(key),
        colour: colour_of(&key, &people),
        role: Role::Owner,
        you: false,
        looking: false,
    })
}

/// The colour of the person with `key` in a session of `session`'s people.
pub fn colour_of(key: &Fingerprint, session: &[(Fingerprint, String)]) -> usize {
    let mut keys: Vec<Fingerprint> = session.iter().map(|(k, _)| *k).collect();
    keys.push(*key);
    colours(keys).get(key).copied().unwrap_or_else(|| pick(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fp(n: u64) -> Fingerprint {
        Fingerprint::parse(&format!("{n:016x}")).unwrap()
    }

    #[test]
    fn the_same_fingerprint_picks_the_same_colour_never_past_the_palette() {
        assert_eq!(pick(&fp(0)), 0);
        assert_eq!(pick(&fp(13)), 5);
        assert_eq!(pick(&fp(0xffff_ffff_ffff_ffff)), 7);
        for n in 0..64 {
            assert_eq!(pick(&fp(n)), (n % 8) as usize);
            assert_eq!(colours([fp(n)]), BTreeMap::from([(fp(n), (n % 8) as usize)]), "alone, its own pick");
        }
    }

    #[test]
    fn a_collision_is_resolved_the_same_whatever_the_order_of_arrival() {
        // 3, 11 and 19 all pick 3; 4 picks 4.
        let people = [fp(19), fp(3), fp(4), fp(11)];
        let want = BTreeMap::from([(fp(3), 3), (fp(4), 4), (fp(11), 5), (fp(19), 6)]);
        // Every order of arrival, repeats too, works out the same.
        let mut orders = vec![people.to_vec()];
        for i in 0..people.len() {
            let mut o = people.to_vec();
            o.rotate_left(i);
            o.reverse();
            orders.push(o.clone());
            o.push(o[0]);
            orders.push(o);
        }
        for order in orders {
            assert_eq!(colours(order.clone()), want, "{order:?}");
        }
        // A colour moves only when someone with the same one arrives: 11
        // and 19 keep theirs while 4 is there or not.
        assert_eq!(colours([fp(3), fp(11)]), BTreeMap::from([(fp(3), 3), (fp(11), 4)]));
        assert_eq!(colours([fp(4), fp(12)]), BTreeMap::from([(fp(4), 4), (fp(12), 5)]));
        // Eight people take all eight; a ninth keeps its own pick.
        let eight: Vec<Fingerprint> = (0..8).map(|n| fp(n * 8)).collect();
        let all = colours(eight.clone());
        let mut used: Vec<usize> = all.values().copied().collect();
        used.sort();
        assert_eq!(used, (0..8).collect::<Vec<_>>());
        let mut nine = eight;
        nine.push(fp(77));
        assert_eq!(colours(nine)[&fp(77)], 5);
    }

    #[test]
    fn one_initial_two_only_where_two_people_would_show_the_same() {
        assert_eq!(initial("kai"), "K");
        assert_eq!(initial("-mia"), "M");
        assert_eq!(initial(""), "?");
        assert_eq!(two_initials("mia-thinkpad"), "MT");
        assert_eq!(two_initials("Kai Moreno"), "KM");
        assert_eq!(two_initials("matt_h.laptop"), "MH");
        assert_eq!(two_initials("kai"), "KA");
        assert_eq!(two_initials("--"), "?");
        let people = vec![
            (fp(1), "kai".to_string()),
            (fp(2), "mia-thinkpad".to_string()),
            (fp(3), "matt laptop".to_string()),
            (fp(4), "laptop".to_string()),
        ];
        let got = initials(&people);
        assert_eq!(got[&fp(1)], "K");
        assert_eq!(got[&fp(2)], "MT");
        assert_eq!(got[&fp(3)], "ML");
        assert_eq!(got[&fp(4)], "L");
    }

    fn member(id: u64, name: &str, key: Option<u64>, you: bool) -> Member {
        Member {
            id: yori_client::MemberId::for_tests(id),
            name: name.into(),
            fingerprint: key.map(fp),
            role: if you { Role::Owner } else { Role::Editor },
            is_you: you,
            counted_as: None,
            this_connection: false,
        }
    }

    #[test]
    fn one_avatar_per_key_you_last_and_looking_if_any_of_their_connections_is() {
        let machine = MachineId::of(&fp(100));
        let local = MachineId::of(&fp(7));
        let members = vec![
            member(1, "laptop", Some(7), true),
            member(2, "kai", Some(13), false),
            member(3, "kai", Some(13), false),
            member(4, "bob", None, false),
        ];
        let looking = vec![member(3, "kai", Some(13), false)];
        let session = vec![(fp(13), "kai".to_string())];
        let got = avatars(&members, &looking, &session, &machine, &local);
        let names: Vec<&str> = got.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["kai", "bob", "laptop"], "kai's two connections are one, you last");
        assert!(got[0].looking && !got[1].looking && !got[2].looking);
        // Bob is on the machine's own socket: its key, and its colour.
        assert_eq!(got[1].key, Some(fp(100)));
        assert_eq!(got[0].colour, colour_of(&fp(13), &session));
        assert!(got[2].you);
        assert_eq!(got[0].tooltip().in_english(), "kai · editor · 0000…000d");
        assert_eq!(got[2].tooltip().in_english(), "laptop (you) · owner · 0000…0007");
        let unnamed = Avatar { name: String::new(), ..got[0].clone() };
        assert_eq!(unnamed.tooltip().in_english(), "someone · editor · 0000…000d");
        // The colours are the session's: different people, different colours here.
        let distinct: std::collections::BTreeSet<usize> = got.iter().map(|a| a.colour).collect();
        assert_eq!(distinct.len(), 3, "{got:?}");
    }
}
