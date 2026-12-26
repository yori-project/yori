//! Never replace a damaged durable decision with the next network response.
use super::{Authority, CANDIDATE, CURRENT, Directory, List, Policy, read, signed};
use crate::language::{Message, messages::extensions as says};
use crate::panel::package::Approval;

const HEAD: &str = "decision.sha256";
const MIRROR: &str = "decision.json";
type Decision = (List, String);
type Result<T> = std::result::Result<T, Failure>;

#[derive(Debug, PartialEq)]
pub(in crate::panel::runtime) enum Failure {
    Busy,
    Unavailable,
    Damaged,
    Untrusted,
    Repaired,
    Interrupted,
}

impl From<Message> for Failure {
    fn from(message: Message) -> Self {
        if message == says::open_elsewhere() { Self::Busy } else { Self::Unavailable }
    }
}
impl Failure {
    pub(in crate::panel::runtime) fn status(&self) -> Approval {
        match self {
            Self::Busy => Approval::Busy,
            Self::Unavailable => Approval::Unavailable,
            Self::Damaged => Approval::Damaged,
            Self::Untrusted => Approval::Invalid,
            Self::Repaired => Approval::Repaired,
            Self::Interrupted => Approval::Interrupted,
        }
    }
}

pub(super) fn accept(dir: &Directory, root: &Authority, incoming: Option<&[u8]>) -> Result<Option<Policy>> {
    let mut previous = recover(dir, root)?;
    if let Some(bytes) = incoming {
        let next = read(bytes, root).map_err(|_| Failure::Untrusted)?;
        if next.0.issued > root.now || !advances(&next, previous.as_ref()) {
            return Err(Failure::Untrusted);
        }
        dir.replace(CANDIDATE, bytes, 0o600, |_| Ok(()))?;
        persist(dir, bytes)?;
        previous = Some(next);
    }
    Ok(previous.map(|(list, _)| Policy { list, now: root.now, offline: incoming.is_none() }))
}

fn advances((list, pin): &Decision, old: Option<&Decision>) -> bool {
    let Some((previous, hash)) = old else { return true };
    (list.generation > previous.generation || (list.generation == previous.generation && pin == hash))
        && previous.blocked.iter().all(|v| list.blocked.binary_search(v).is_ok())
}

fn recover(dir: &Directory, root: &Authority) -> Result<Option<Decision>> {
    let current = dir.read(CURRENT)?;
    let mirror = dir.read(MIRROR)?;
    let head = dir.read(HEAD)?;
    let candidate = dir.read(CANDIDATE)?;
    let copies = [current.as_deref(), mirror.as_deref(), candidate.as_deref()];
    if let Some(pin) = head.as_deref() {
        if !copies.iter().flatten().any(|b| signed::hash(b).as_bytes() == pin) {
            return Err(Failure::Damaged);
        }
    } else if mirror.is_some() {
        return Err(Failure::Damaged);
    }
    if let Some(bytes) = candidate {
        let next = verified(&bytes, root)?;
        for copy in [current, mirror].into_iter().flatten() {
            let older = verified(&copy, root)?;
            if !advances(&next, Some(&older)) {
                return Err(Failure::Damaged);
            }
        }
        if next.0.issued > root.now {
            return Err(Failure::Unavailable);
        }
        persist(dir, &bytes)?;
        return Ok(Some(next));
    }
    restore(dir, root, current, mirror, head)
}

fn restore(
    dir: &Directory,
    root: &Authority,
    current: Option<Vec<u8>>,
    mirror: Option<Vec<u8>>,
    head: Option<Vec<u8>>,
) -> Result<Option<Decision>> {
    match (current, mirror, head) {
        (None, None, None) => Ok(None),
        (Some(bytes), None, None) => {
            // Upgrade an intact pre-journal cache without trusting new input.
            let old = verified(&bytes, root)?;
            dir.replace(CANDIDATE, &bytes, 0o600, |_| Ok(()))?;
            persist(dir, &bytes)?;
            Ok(Some(old))
        }
        (current, Some(backup), Some(pin)) if signed::hash(&backup).as_bytes() == pin => {
            let saved = verified(&backup, root)?;
            if current.as_ref() != Some(&backup) {
                if current.is_some_and(|bytes| read(&bytes, root).is_ok()) {
                    return Err(Failure::Damaged);
                }
                dir.replace(CURRENT, &backup, 0o600, |_| Ok(()))?;
                return Err(Failure::Repaired);
            }
            Ok(Some(saved))
        }
        _ => Err(Failure::Damaged),
    }
}

fn verified(bytes: &[u8], root: &Authority) -> Result<Decision> {
    read(bytes, root).map_err(|_| Failure::Damaged)
}

fn persist(dir: &Directory, bytes: &[u8]) -> Result<()> {
    dir.replace(HEAD, signed::hash(bytes).as_bytes(), 0o600, |_| Ok(()))?;
    dir.replace(MIRROR, bytes, 0o600, |_| Ok(()))?;
    dir.replace(CURRENT, bytes, 0o600, |_| Ok(()))?;
    dir.remove(CANDIDATE)?;
    Ok(())
}
