//! What a portable release may take over from the native one it replaces.
//! The native store is only ever read, and nothing here acts without the
//! person's recorded choice.
use super::{
    discovery,
    storage::{
        BUSY, Directory, Result,
        store::{self, CHANGED, Form, Store, UNCHECKED},
    },
};
use crate::panel::{
    package::{Handover, Notes, Package},
    protocol::Snapshot,
};

/// The replaced native manifest, beside the installed portable one.
const REPLACED: &str = "replaced";
/// Names the copy of the earlier portable notes while a move is under way.
const ASIDE: &str = "aside";
const DAMAGED: &str = "The record of earlier notes is damaged · remove and install again to start without them";
const UNREADABLE: &str = "Earlier notes cannot be read · review to start without them";
const UNDECIDED: &str = "Choose what happens to the native panel's notes first";

/// The choices to offer before `package` opens over `installed`.
pub(super) fn offer(package: &Package, installed: Option<&Package>) -> Result<Option<Handover>> {
    let Some(old) = installed.filter(|_| package.portable()) else { return Ok(None) };
    let moving = package.moves_from(old);
    if moving {
        // The native release is still installed, so an earlier move stopped.
        put_back(&discovery::repository_index(&package.repository)?, package, None)?;
    }
    let own_notes = store::has_data(package)?;
    let native = if moving {
        Some(old.clone())
    } else if own_notes {
        None
    } else {
        kept(package)?
    };
    let native = with_data(native)?;
    if !moving && native.is_none() {
        return Ok(None);
    }
    let decrypts = native.as_ref().map_or(Ok(false), |native| decrypts(native, package))?;
    // Asked again where bringing them has a cost beyond the first answer.
    let choice = (!moving && !decrypts).then_some(Notes::Bring);
    Ok(Some(Handover { moving, native_notes: native.is_some(), decrypts, own_notes, choice }))
}

fn with_data(native: Option<Package>) -> Result<Option<Package>> {
    let Some(native) = native else { return Ok(None) };
    Ok(store::has_data(&native)?.then_some(native))
}

fn decrypts(native: &Package, package: &Package) -> Result<bool> {
    Ok(store::form(native)? == Form::Encrypted && store::form(package)? == Form::Plain)
}

/// The person has decided, whatever the review page allowed.
pub(super) fn confirmed(package: &Package, old: &Package) -> Result<()> {
    let agreed = package.handover.as_ref().is_some_and(|handover| handover.moving);
    if !package.decided() || (package.moves_from(old) && !agreed) { Err(UNDECIDED) } else { Ok(()) }
}

/// Notes may have been saved or moved since the review page was drawn.
pub(super) fn unchanged(package: &Package, installed: Option<&Package>) -> Result<()> {
    let choice = package.handover.as_ref().and_then(|handover| handover.choice);
    let now = offer(package, installed)?.map(|handover| Handover { choice, ..handover });
    if now == package.handover { Ok(()) } else { Err(CHANGED) }
}

/// The native notes to open with, when the person chose to bring them.
pub(super) fn notes(package: &Package) -> Result<Option<Snapshot>> {
    let Some(handover) = package.handover.as_ref().filter(|h| h.choice == Some(Notes::Bring)) else {
        return Ok(None);
    };
    if !handover.moving && store::has_data(package)? {
        return Ok(None);
    }
    let native = match discovery::installed(&package.repository)? {
        Some(old) if package.moves_from(&old) => Some(old),
        _ => kept(package)?,
    };
    let Some(native) = with_data(native)? else { return Ok(None) };
    if decrypts(&native, package)? && !handover.decrypts {
        return Err(CHANGED);
    }
    store::read(&native).map(Some).map_err(|why| if why == BUSY || why == UNCHECKED { why } else { UNREADABLE })
}

/// Record the choice just before `index` switches from `old` to `package`.
pub(super) fn settle(index: &Directory, package: &Package, old: Option<&Package>, store: Option<&Store>) -> Result<()> {
    let Some(old) = old else { return forget(index) };
    if !package.moves_from(old) {
        return Ok(());
    }
    if package.handover.as_ref().and_then(|h| h.choice) != Some(Notes::Bring) {
        return forget(index);
    }
    index.replace(REPLACED, old.envelope(), 0o600, |_| Ok(()))?;
    let Some(copy) = store::copy_name(package, store)? else { return index.remove(ASIDE) };
    index.replace(ASIDE, copy.as_bytes(), 0o600, |_| Ok(()))?;
    store::set_aside(package, store, &copy)
}

/// After a move that did not happen, the earlier portable notes return.
pub(super) fn put_back(index: &Directory, package: &Package, store: Option<&Store>) -> Result<()> {
    let Some(copy) = index.read(ASIDE)? else { return Ok(()) };
    store::put_back(package, store, std::str::from_utf8(&copy).map_err(|_| DAMAGED)?)?;
    index.remove(ASIDE)
}

pub(super) fn forget(index: &Directory) -> Result<()> {
    index.remove(ASIDE)?;
    index.remove(REPLACED)
}

/// The native release a confirmed move replaced. Trusted only when signed
/// by the same publisher for the same panel.
fn kept(package: &Package) -> Result<Option<Package>> {
    let Some(bytes) = discovery::repository_index(&package.repository)?.read(REPLACED)? else { return Ok(None) };
    let native = discovery::authentic(&bytes).map_err(|_| DAMAGED)?;
    Ok(package.moves_from(&native).then_some(native))
}

#[cfg(test)]
mod tests;
