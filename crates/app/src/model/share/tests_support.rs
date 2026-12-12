//! Test support: a preview of a removal, which only the client crate makes,
//! from a daemon the test plays.

use yori_client::{Fingerprint, SessionId, Untrusting};

/// What removing `name` (`who`) from `session` ends, as a daemon the test
/// plays previews it: only the client crate makes one.
pub async fn previewed(name: &str, who: Fingerprint, session: &SessionId) -> Untrusting {
    use yori_client::fake::proto::{self, ClientMsg, ServerMsg, Untrusted};
    let hex = who.to_string().replace(' ', "");
    let bytes = u64::from_str_radix(&hex, 16).unwrap().to_be_bytes();
    let (client, mut daemon) = yori_client::fake::client(proto::PROTOCOL_VERSION, 1).await.unwrap();
    let answer = async {
        loop {
            let (channel, ClientMsg::Untrust { id, .. }) = daemon.next().await else { continue };
            let untrusted = Untrusted {
                name: name.into(),
                fingerprint: proto::Fingerprint(bytes),
                key: [2; 32],
                entirely: false,
                sessions: vec![session.as_str().to_string()],
                disconnected: 0,
                watching: vec![],
                driving: vec![],
            };
            daemon.send(channel, &ServerMsg::Untrusted { id, untrusted }).await;
            return;
        }
    };
    let (preview, ()) = tokio::join!(client.untrust_preview(&hex, Some(session)), answer);
    preview.unwrap()
}
