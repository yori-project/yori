//! What the app's client thread does last, as the app ends: every place its
//! dials have at a relay is given up, and the relay has read it, before the
//! thread's runtime ends, so the relay forgets those places at once rather than
//! keep them for its grace.

use std::time::Duration;
use yori_client::Options;

/// The longest a quit waits for that: more than a relay's answer takes. Only a
/// place just being moved to another connection takes longer to give up; the
/// relay then keeps it for its grace, as for an app that ended by itself.
pub(crate) const LEAVES_WITHIN: Duration = Duration::from_secs(3);

/// Run `client` with `options`, then give the places its dials have at
/// relays up, within [`LEAVES_WITHIN`].
pub(crate) async fn then_leave<F: Future<Output = ()>>(options: Options, client: impl FnOnce(Options) -> F) {
    let dials = options.dials.clone();
    client(options).await;
    if tokio::time::timeout(LEAVES_WITHIN, dials.leave_relays()).await.is_err() {
        eprintln!("yori-app: a relay hadn't let go of this app's place as it ended");
    }
}
