//! What the app's client thread does last, as the app ends: every place its
//! dials have at a relay is given up, and the relay has read it, before the
//! thread's runtime ends, so the relay forgets those places at once rather than
//! keep them for its grace.

use yori_client::Options;

/// Run `client` with `options`, then give the places its dials have at
/// relays up, within each leave's bound.
pub(crate) async fn then_leave<F: Future<Output = ()>>(options: Options, client: impl FnOnce(Options) -> F) {
    let dials = options.dials.clone();
    client(options).await;
    dials.leave_relays().await;
}
