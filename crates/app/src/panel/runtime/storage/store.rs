//! What one panel saved on this device, found by its publisher, repository
//! and id. New data is an ordinary file that only the user's account can
//! open. A panel that has an encrypted vault keeps using it.
use super::{super::signed, Directory, KEPT, MAX_FILE, Result, Snapshot, WRITE, vault};
use crate::panel::{
    object,
    package::{Package, Scope},
};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};
use zeroize::Zeroizing;

const NOTES: &str = "notes.json";
const FORMAT: u8 = 1;
const UNREADABLE: &str = "Saved data cannot be read · it was left as it is";
pub const UNCHECKED: &str = "Cannot check for saved data · check the app folder's permissions";
/// What the review page said about storage no longer holds.
pub const CHANGED: &str = "Saved data changed · review again";
/// Only another version of the app can leave both. Neither is guessed at.
const TWO_COPIES: &str = "Saved data exists twice, encrypted and not · see the private panel guide";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Plain,
    Encrypted,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Notes<S> {
    format: u8,
    /// Whose notes these are, so that a file in the wrong folder is refused.
    account: String,
    snapshot: S,
}

enum Writer {
    Plain,
    Encrypted(Box<vault::Vault>),
}

pub struct Store {
    pub(super) directory: Directory,
    account: String,
    writer: Writer,
}

impl Store {
    pub fn open(package: &Package) -> Result<(Option<Self>, Snapshot)> {
        if !package.grants.contains(&Scope::Storage) {
            return Ok((None, Snapshot::default()));
        }
        let brought = super::super::handover::notes(package)?;
        let form = form(package)?;
        if package.encrypted != (form == Form::Encrypted) {
            return Err(CHANGED);
        }
        let store = Self::locked(package, form)?;
        let snapshot = brought.map_or_else(|| store.restore(), Ok)?;
        Ok((Some(store), snapshot))
    }

    fn locked(package: &Package, form: Form) -> Result<Self> {
        let account = account(package, form);
        if form == Form::Encrypted && exists(package, Form::Plain)? {
            return Err(TWO_COPIES);
        }
        let directory = Directory::lock(folder(package, form))?;
        let writer = match form {
            Form::Plain => Writer::Plain,
            Form::Encrypted => {
                let vault = vault::Vault::unlock(&directory, &account, |_| key(&account))?;
                Writer::Encrypted(Box::new(vault))
            }
        };
        Ok(Self { directory, account, writer })
    }

    #[cfg(test)]
    pub fn encrypted(directory: Directory, account: &str, vault: vault::Vault) -> Self {
        Self { directory, account: account.into(), writer: Writer::Encrypted(Box::new(vault)) }
    }

    fn restore(&self) -> Result<Snapshot> {
        if let Writer::Encrypted(vault) = &self.writer {
            return vault.restore(&self.directory);
        }
        let Some(bytes) = self.directory.read(NOTES)? else { return Ok(Snapshot::default()) };
        let notes: Notes<Snapshot> = object::parse(&bytes).map_err(|_| UNREADABLE)?;
        if notes.format != FORMAT || notes.account != self.account {
            return Err(UNREADABLE);
        }
        notes.snapshot.opening().map_err(|_| UNREADABLE)?;
        Ok(notes.snapshot)
    }

    pub fn save(&self, snapshot: &Snapshot) -> Result<()> {
        if let Writer::Encrypted(vault) = &self.writer {
            return vault.save(&self.directory, snapshot);
        }
        let notes = Notes { format: FORMAT, account: self.account.clone(), snapshot };
        let bytes = serde_json::to_vec(&notes).map_err(|_| WRITE)?;
        if bytes.len() as u64 > MAX_FILE {
            return Err(WRITE);
        }
        self.directory.replace(NOTES, &bytes, 0o600, |_| Ok(()))
    }
}

/// Where this panel saves. A vault that was only set aside still counts, so
/// that its panel never falls back to an ordinary file. Looking creates
/// nothing, and a place that cannot be looked at is never taken for empty.
pub fn form(package: &Package) -> Result<Form> {
    let encrypted = exists(package, Form::Encrypted)? || set_aside_before(package)?;
    Ok(if encrypted { Form::Encrypted } else { Form::Plain })
}

/// Whether this panel ever saved, even if it was then emptied.
pub fn has_data(package: &Package) -> Result<bool> {
    Ok(exists(package, Form::Encrypted)? || exists(package, Form::Plain)?)
}

fn exists(package: &Package, form: Form) -> Result<bool> {
    present(folder(package, form).join(file(form)).symlink_metadata()).map(|found| found.is_some())
}

fn set_aside_before(package: &Package) -> Result<bool> {
    let Some(entries) = present(fs::read_dir(folder(package, Form::Encrypted)))? else { return Ok(false) };
    let kept = format!("{}{KEPT}", vault::STATE);
    for entry in entries {
        if entry.map_err(|_| UNCHECKED)?.file_name().to_string_lossy().starts_with(&kept) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn present<T>(found: io::Result<T>) -> Result<Option<T>> {
    match found {
        Ok(found) => Ok(Some(found)),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(UNCHECKED),
    }
}

fn file(form: Form) -> &'static str {
    match form {
        Form::Plain => NOTES,
        Form::Encrypted => vault::STATE,
    }
}

pub fn folder(package: &Package, form: Form) -> PathBuf {
    let owner = if crate::panel::fixture() { "fixture" } else { "panel" };
    let kind = match form {
        Form::Plain => "data",
        Form::Encrypted => "vault",
    };
    crate::paths::Paths::from_env().app_home.join(format!("{owner}-{kind}-{}", account(package, form)))
}

/// Vaults are found and sealed by an account that, for a native panel,
/// leaves out its id. An ordinary file always belongs to one id.
fn account(package: &Package, form: Form) -> String {
    match form {
        Form::Plain => package.data_account(),
        Form::Encrypted => package.account().to_owned(),
    }
}

/// The key of a vault that exists. A missing one is never replaced.
fn key(account: &str) -> Result<Zeroizing<Vec<u8>>> {
    #[cfg(feature = "harness")]
    if crate::panel::fixture() {
        return Ok(Zeroizing::new(vec![42; 32]));
    }
    #[cfg(target_os = "macos")]
    return super::super::mac::key(account, true);
    #[cfg(target_os = "linux")]
    {
        let _ = account;
        Err("Encrypted data opens only on the Mac that saved it")
    }
}

/// Another release's last saved data. Its store is left as it is.
pub fn read(package: &Package) -> Result<Snapshot> {
    Store::locked(package, form(package)?)?.restore()
}

/// The name for a copy of this panel's own data, if it has any. `store` is
/// its open store, which holds the lock.
pub fn copy_name(package: &Package, store: Option<&Store>) -> Result<Option<String>> {
    if !has_data(package)? {
        return Ok(None);
    }
    let name = file(form(package)?);
    let bytes = with_folder(package, store, |folder| folder.read(name))?;
    Ok(bytes.map(|bytes| format!("{name}{KEPT}{}", signed::hash(&bytes))))
}

/// Make this panel's own data the copy `copy`, so that other data can take
/// its place.
pub fn set_aside(package: &Package, store: Option<&Store>, copy: &str) -> Result<()> {
    let name = file(form(package)?);
    with_folder(package, store, |folder| folder.rename(name, copy))
}

/// Undo [`set_aside`], unless there is data in its place.
pub fn put_back(package: &Package, store: Option<&Store>, copy: &str) -> Result<()> {
    let name = file(form(package)?);
    let hash = copy.strip_prefix(name).and_then(|rest| rest.strip_prefix(KEPT));
    if !hash.is_some_and(signed::pin) {
        return Err(UNREADABLE);
    }
    if has_data(package)? {
        return Ok(());
    }
    with_folder(package, store, |folder| match folder.read(copy)? {
        Some(_) => folder.rename(copy, name),
        None => Ok(()),
    })
}

fn with_folder<T>(package: &Package, store: Option<&Store>, act: impl FnOnce(&Directory) -> Result<T>) -> Result<T> {
    match store {
        Some(store) => act(&store.directory),
        None => act(&Directory::lock(folder(package, form(package)?))?),
    }
}

#[cfg(test)]
mod tests;
