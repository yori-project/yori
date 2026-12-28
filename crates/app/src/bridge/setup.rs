//! Setting a machine up, asked of its daemon: how its steps stand, now and at
//! each change, what one would write, and an owner's answers.

use super::answers::as_sent;
use super::{Notice, Notify};
use crate::language::Said;
use crate::language::messages::setup;
use crate::model::machines::MachineId;
use crate::model::setup::{SetupEffect, SetupNotice, Told};
use yori_client::{Client, Error};

/// Say how `machine`'s setup stands until its client shuts down or this device
/// may not ask. An older daemon is said to be one, and asked again when the
/// client next connects: it may have been updated.
pub(super) async fn told(client: &Client, machine: MachineId, notify: Notify) {
    let mut connection = client.connection();
    let tell = |told: Told| notify.send(Notice::Setup(SetupNotice::Told { machine: machine.clone(), told }));
    loop {
        match client.watch_setup().await {
            Ok(mut news) => {
                while let Some(steps) = news.next().await {
                    tell(Told::Steps(steps)).await;
                }
                return;
            }
            Err(Error::Closed | Error::Refused(_) | Error::NotTrusted(_)) => return,
            Err(Error::Unsupported(_)) => tell(Told::Older).await,
            Err(why) => tracing::debug!("a machine's setup isn't known yet: {why}"),
        }
        if connection.next().await.is_none() {
            return;
        }
    }
}

/// Carry out `effect`; what the daemon then does is told by [`told`].
pub(super) async fn run(client: &Client, effect: SetupEffect) -> Option<SetupNotice> {
    match effect {
        SetupEffect::Answer { machine, answers } => {
            let why = client.answer_setup(answers, Vec::new()).await.err()?;
            Some(SetupNotice::Refused { machine, why: said(why) })
        }
        SetupEffect::Plan { machine, steps } => {
            let mut parts = Vec::new();
            for step in steps {
                match client.setup_plan(step).await {
                    Ok(planned) => parts.extend(planned),
                    Err(why) => return Some(SetupNotice::Planned { machine, result: Err(said(why)) }),
                }
            }
            Some(SetupNotice::Planned { machine, result: Ok(parts) })
        }
        SetupEffect::LookAgain { .. } => {
            let _ = client.watch_setup().await;
            None
        }
    }
}

fn said(why: Error) -> Said {
    match why {
        Error::SetupChanged => setup::step_changed().into(),
        why => as_sent(why),
    }
}
