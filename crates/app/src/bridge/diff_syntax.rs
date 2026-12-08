//! One side of a changed file, read and highlighted for the changes
//! view's diff: read on the repository's machine through
//! the client this app keeps of it, then highlighted on a blocking
//! thread, as a viewer's file is, so a big side never stalls a frame.

use crate::model::changes::syntax::{SideAsk, SideSyntax};
use yori_client::{Client, Error};

/// Read the side `ask` names with `client`, and highlight it.
pub(super) async fn read(client: &Client, ask: &SideAsk) -> Result<SideSyntax, Error> {
    let text = client.git_side(&ask.root, &ask.source).await?;
    let language = ask.key.language;
    tokio::task::spawn_blocking(move || SideSyntax::of(language, text))
        .await
        .map_err(|e| Error::NotAnswered(format!("highlighting it: {e}")))
}
