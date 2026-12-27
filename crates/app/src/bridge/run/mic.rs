//! Carrying out microphone effects in [`Carrier`]: starting/stopping a
//! terminal's [`yori_client::mic::MicSession`] and closing idle `yori-mic/1`
//! transports when the global mic is toggled OFF.

use super::Carrier;
use crate::bridge::answers::as_sent;
use crate::bridge::notice::Notice;
use crate::bridge::{PaneCall, call};
use crate::model::mic::{MicEffect, MicStartedInfo};

impl Carrier {
    pub(super) async fn mic_effect(&mut self, effect: MicEffect) {
        match effect {
            MicEffect::Start { pane, .. } => self.start_mic(pane),
            MicEffect::Stop { pane } => {
                self.mic.clear_pane(pane);
                call(&self.panes, pane, PaneCall::MicStop).await;
            }
            MicEffect::CloseAll => self.close_all_mic(),
        }
    }

    fn start_mic(&mut self, pane: crate::model::layout::PaneId) {
        let generation = self.mic.begin_start();
        let Some(tx) = self.panes.get(&pane).cloned() else {
            let notify = self.notify.clone();
            let why = crate::language::Said::AsSent("terminal is not attached".into());
            self.tasks.push(tokio::spawn(async move {
                notify.send(Notice::MicStarted(pane, Err(why))).await;
            }));
            return;
        };
        let active = self.mic.clone();
        let notify = self.notify.clone();
        self.tasks.push(tokio::spawn(async move {
            let (reply_tx, reply_rx) = tokio::sync::oneshot::channel();
            let result = if tx.send(PaneCall::MicStart(reply_tx)).await.is_err() {
                Err(crate::language::Said::AsSent("terminal attachment closed".into()))
            } else {
                match reply_rx.await {
                    Ok(Ok(session)) => {
                        let info = MicStartedInfo {
                            alsa_pulse_plugin: session.alsa_pulse_plugin(),
                            shared_machine_editors: session.shared_machine_editors(),
                        };
                        if !active.set_if_current(generation, pane, session) {
                            let _ = tx.send(PaneCall::MicStop).await;
                            return;
                        }
                        Ok(info)
                    }
                    Ok(Err(e)) => Err(as_sent(e)),
                    Err(_) => Err(crate::language::Said::AsSent("microphone start cancelled".into())),
                }
            };
            notify.send(Notice::MicStarted(pane, result)).await;
        }));
    }

    fn close_all_mic(&mut self) {
        self.mic.clear_all();
        let clients: Vec<_> = self
            .clients
            .machines
            .values()
            .filter_map(|k| k.client.clone())
            .chain(self.clients.client.clone())
            .collect();
        self.tasks.push(tokio::spawn(async move {
            for client in clients {
                client.close_mic_transport().await;
            }
        }));
    }
}
