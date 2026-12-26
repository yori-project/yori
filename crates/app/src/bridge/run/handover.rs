use super::Carrier;
use crate::bridge::{Notice, Notify};
use crate::model::handover::Source;
use crate::model::handover::protocol::{Answer, Call, Failure, Key, Outcome, Request};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::mpsc;
use yori_client::agent_handover::{
    HandoverCommand, HandoverError, HandoverRefusal, HandoverSource, HandoverSourceRequest, HandoverTarget,
    ReviewedBrief, StartHandover,
};

#[cfg(test)]
mod tests;
use yori_client::Client;

pub(super) type Drafts = HashMap<Key, mpsc::Sender<Request>>;

impl Carrier {
    pub(super) async fn handover(&mut self, call: Call) {
        let Call { key, request } = call;
        match request {
            Request::Observe(source) => {
                self.handovers.remove(&key);
                let Some(client) = self.clients.of(&source.place.machine) else {
                    refuse(&self.notify, key, &Request::Observe(source)).await;
                    return;
                };
                let (sender, requests) = mpsc::channel(1);
                self.handovers.insert(key, sender);
                let draft = CheckedDraft { client, key, notify: self.notify.clone(), source: None, target: None };
                self.tasks.push(tokio::spawn(draft.run(source, requests)));
            }
            Request::Forget => {
                self.handovers.remove(&key);
            }
            request => {
                if let Some(sender) = self.handovers.get(&key) {
                    if let Err(error) = sender.send(request).await {
                        refuse(&self.notify, key, &error.0).await;
                    }
                } else {
                    refuse(&self.notify, key, &request).await;
                }
            }
        }
    }
}

struct CheckedDraft {
    client: Arc<Client>,
    key: Key,
    notify: Notify,
    source: Option<HandoverSource>,
    target: Option<HandoverTarget>,
}

impl CheckedDraft {
    async fn run(mut self, source: Source, mut requests: mpsc::Receiver<Request>) {
        let mut connection = self.client.connection();
        let observed_link = connection.now();
        let request =
            HandoverSourceRequest { session: source.place.session, terminal: source.terminal, folder: source.folder };
        let result = match self.client.observe_handover_source(request).await {
            Ok(source) => {
                self.source = Some(source);
                Ok(())
            }
            Err(error) => Err(observation_failure(error)),
        };
        self.tell(Outcome::Observed(result)).await;
        loop {
            if connection.now() != observed_link {
                self.tell(Outcome::Invalidated).await;
                return;
            }
            tokio::select! {
                changed = connection.next() => {
                    if changed != Some(observed_link) {
                        self.tell(Outcome::Invalidated).await;
                        return;
                    }
                }
                request = requests.recv() => {
                    let Some(request) = request else { return };
                    self.request(request).await;
                }
            }
        }
    }

    async fn request(&mut self, request: Request) {
        match request {
            Request::Start { executable, arguments, size, keep } => {
                let Some(source) = self.source.take() else {
                    self.tell(Outcome::Started(Err(Failure::Refused("check the source again before starting".into()))))
                        .await;
                    return;
                };
                self.start(StartHandover { source, command: HandoverCommand { executable, arguments }, size, keep })
                    .await;
            }
            Request::Paste(brief) => self.paste(brief.0).await,
            Request::Forget | Request::Observe(_) => unreachable!("only start and paste reach a draft actor"),
        }
    }

    async fn start(&mut self, request: StartHandover) {
        let result = match self.client.start_handover(request).await {
            Ok(started) => {
                self.target = Some(started.target);
                Ok(started.started)
            }
            Err(error) => Err(failure(error)),
        };
        self.tell(Outcome::Started(result)).await;
    }

    async fn paste(&mut self, text: String) {
        let result = self.checked_paste(text).await;
        self.tell(Outcome::Pasted(result)).await;
    }

    async fn checked_paste(&mut self, text: String) -> Result<u32, Failure> {
        let brief = ReviewedBrief::new(text).map_err(refusal)?;
        let target = self.target.take().ok_or_else(|| Failure::Refused("no unused checked destination".into()))?;
        match self.client.paste_handover(&target, brief).await {
            Ok(receipt) => Ok(receipt.bytes_written),
            Err(HandoverError::Refused(reason)) => {
                self.target = Some(target);
                Err(refusal(reason))
            }
            Err(error) => Err(failure(error)),
        }
    }

    async fn tell(&self, outcome: Outcome) {
        self.notify.send(Notice::Handover(Answer { key: self.key, outcome })).await;
    }
}

fn observation_failure(error: HandoverError) -> Failure {
    match error {
        HandoverError::Refused(reason) => refusal(reason),
        _ => Failure::Refused("the source check couldn't complete; recheck before starting".into()),
    }
}

fn failure(error: HandoverError) -> Failure {
    match error {
        HandoverError::Refused(reason) => refusal(reason),
        HandoverError::StartUncertain | HandoverError::PasteIncomplete { .. } | HandoverError::Transport(_) => {
            Failure::Uncertain
        }
    }
}

fn refusal(reason: HandoverRefusal) -> Failure {
    Failure::Refused(refusal_text(reason).into())
}

fn refusal_text(reason: HandoverRefusal) -> &'static str {
    const MESSAGES: &[(HandoverRefusal, &str)] = &[
        (HandoverRefusal::Unsupported, "the daemon or holder lacks checked handover support"),
        (HandoverRefusal::NotOwner, "handover is available only to a machine owner"),
        (HandoverRefusal::SourceUnavailable, "the source terminal is no longer running or reachable"),
        (HandoverRefusal::SourceChanged, "the source terminal changed; recheck before starting"),
        (HandoverRefusal::Shared, "handover is available only in a private session you own"),
        (HandoverRefusal::StarterNotOwner, "the source session was not started by a machine owner"),
        (HandoverRefusal::FolderChanged, "the source folder changed; recheck before starting"),
        (HandoverRefusal::CommandChanged, "the chosen agent executable changed; recheck installed agents"),
        (HandoverRefusal::InvalidRequest, "the handover request exceeded its limits"),
        (HandoverRefusal::TargetUnavailable, "the destination terminal is no longer available"),
        (HandoverRefusal::InputUnavailable, "the destination terminal isn't ready for bracketed paste"),
        (HandoverRefusal::AlreadyAttempted, "a paste was already attempted for this destination"),
        (HandoverRefusal::Restarting, "the daemon is restarting; try again once it reconnects"),
        (HandoverRefusal::StartFailed, "the agent couldn't be started"),
    ];
    MESSAGES
        .iter()
        .find_map(|(variant, message)| (*variant == reason).then_some(*message))
        .unwrap_or("handover was refused by the daemon")
}

async fn refuse(notify: &Notify, key: Key, request: &Request) {
    let failure = Failure::Refused("the checked operation is unavailable; recheck the source".into());
    let outcome = match request {
        Request::Observe(_) => Outcome::Observed(Err(failure)),
        Request::Start { .. } => Outcome::Started(Err(failure)),
        Request::Paste(_) => Outcome::Pasted(Err(failure)),
        Request::Forget => return,
    };
    notify.send(Notice::Handover(Answer { key, outcome })).await;
}
