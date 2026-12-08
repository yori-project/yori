//! What a machine's daemon offers, as the bridge tells the model when
//! the machine is reached: only the features the app asks about.

use crate::model::machine_features::ASKED;
use yori_client::{Client, Feature};

/// What a machine's daemon offers of what the app asks whether it can,
/// as it said when it was reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offers(Vec<Feature>);

impl Offers {
    /// What `client`'s daemon said it can do.
    pub(super) fn of(client: &Client) -> Offers {
        Offers(ASKED.into_iter().filter(|feature| client.can(*feature)).collect())
    }

    /// Whether the daemon said it can do `feature`; one the app doesn't
    /// ask about is never offered.
    pub fn can(&self, feature: Feature) -> bool {
        self.0.contains(&feature)
    }
}
