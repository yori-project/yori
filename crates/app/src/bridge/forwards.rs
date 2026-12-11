//! Forwards, asked of this device's daemon: it holds every forward, opens
//! and stops them, and words its own refusals (D27). The window is told
//! the forwards it holds, now and at each change, and what came of each
//! one asked for; nothing here keeps, guesses or times anything.

use super::{Notice, Notify};
use crate::model::forwards::{ForwardsEffect, ForwardsNotice};
use std::sync::Arc;
use tokio::task::JoinHandle;
use yori_client::Client;

/// Carry out `effect` with `here`, this device's own client: a forward is
/// always this device's daemon's, whichever machine's port it is.
pub(super) fn run(effect: ForwardsEffect, here: &Arc<Client>, notify: &Notify, tasks: &mut Vec<JoinHandle<()>>) {
    let (here, notify) = (here.clone(), notify.clone());
    tasks.push(tokio::spawn(async move {
        let answer = match effect {
            ForwardsEffect::Open { machine, port, asker } => {
                let result = here.forward(machine.as_str(), port, None).await.map_err(|e| e.to_string());
                ForwardsNotice::Opened { machine, port, asker, result }
            }
            ForwardsEffect::Stop { machine, port, asker } => {
                let result = here.stop_forward(machine.as_str(), port).await.map_err(|e| e.to_string());
                ForwardsNotice::Stopped { machine, port, asker, result }
            }
        };
        notify.send(Notice::Forwards(answer)).await;
    }));
}

/// Say the forwards `client`'s daemon holds, now and each time they
/// change, until the client has shut down; then that none are told.
/// While the client runs, what is told is the client crate's list as it
/// stands, which it keeps through a reconnect: a daemon that stops leaves
/// the forwards it last told until the list says otherwise.
pub(super) async fn told(client: Arc<Client>, notify: Notify) {
    let mut list = client.forward_list();
    let mut told = list.now();
    loop {
        notify.send(Notice::Forwards(ForwardsNotice::Told(told))).await;
        match list.next().await {
            Some(next) => told = next,
            None => break,
        }
    }
    notify.send(Notice::Forwards(ForwardsNotice::Told(None))).await;
}
