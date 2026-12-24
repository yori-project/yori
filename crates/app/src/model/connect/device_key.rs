//! Advanced: a pasted device key and its address, which this home dials from then on.

use super::address::{refuse_address, refuse_name};
use super::plain_why::short_host;
use super::{Connect, ConnectEffect, FieldId};
use crate::language::messages::connect;
use crate::language::{Said, Theirs};

/// What prints a device's key.
pub const KEY_COMMAND: &str = "yori key";

/// Where a daemon listens unless its settings say otherwise.
const DEFAULT_PORT: u16 = 4710;

/// A pasted device key being added, or how that went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Added {
    /// Asked; the daemon hasn't answered.
    Adding,
    /// This home dials it now.
    Done(Said),
    /// Refused, and why.
    Failed(Said),
}
impl Connect {
    /// The pasted key's Add, or why not.
    pub fn add(&mut self) -> Result<Vec<ConnectEffect>, Said> {
        if self.added == Some(Added::Adding) {
            return Err(connect::adding_already().into());
        }
        let key = self.field(FieldId::Key).trim().to_string();
        let address = self.field(FieldId::KeyAddress).trim().to_string();
        let name = self.field(FieldId::KeyName).trim().to_string();
        let why = if key.is_empty() {
            Some(connect::key_first(Theirs::code(KEY_COMMAND)).into())
        } else if address.is_empty() {
            Some(connect::key_address_first(Theirs::number(DEFAULT_PORT)).into())
        } else {
            refuse_address(&address).or_else(|| refuse_name(&name))
        };
        if let Some(why) = why {
            self.refused = Some(why.clone());
            return Err(why);
        }
        self.refused = None;
        // Called after its host when no name is given (`build.example.com` is `build`).
        let host = short_host(&address);
        let fallback = host.split('.').next().filter(|h| !h.is_empty()).unwrap_or("machine");
        let name = if name.is_empty() { fallback.to_string() } else { name };
        self.added = Some(Added::Adding);
        Ok(vec![ConnectEffect::Add { key, name, addresses: vec![address] }])
    }
}
