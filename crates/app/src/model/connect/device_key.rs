//! Advanced: a pasted device key and its address, which this home dials from then on.

use super::address::{refuse_address, refuse_name};
use super::plain_why::short_host;
use super::{Connect, ConnectEffect, FieldId};

/// A pasted device key being added, or how that went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Added {
    /// Asked; the daemon hasn't answered.
    Adding,
    /// This home dials it now.
    Done(String),
    /// Refused, and why.
    Failed(String),
}
impl Connect {
    /// The pasted key's Add, or why not.
    pub fn add(&mut self) -> Result<Vec<ConnectEffect>, String> {
        if self.added == Some(Added::Adding) {
            return Err("adding it already: waiting for the daemon".into());
        }
        let key = self.field(FieldId::Key).trim().to_string();
        let address = self.field(FieldId::KeyAddress).trim().to_string();
        let name = self.field(FieldId::KeyName).trim().to_string();
        let why = if key.is_empty() {
            Some("paste its device key first (`yori key` prints it there)".to_string())
        } else if address.is_empty() {
            Some("where is it? type its address (a host, with a port if it isn't 4710)".to_string())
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
