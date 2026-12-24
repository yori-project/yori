use super::Source;
use crate::model::layout::{PaneId, WindowId};
use crate::model::machines::Place;
use std::fmt;
use std::path::PathBuf;
use yori_client::{Size, Started};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    pub window: WindowId,
    pub generation: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Brief(pub String);

impl fmt::Debug for Brief {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Brief").field("bytes", &self.0.len()).finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub key: Key,
    pub request: Request,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Observe(Source),
    Start { executable: PathBuf, arguments: Vec<String>, size: Size, keep: bool },
    Paste(Brief),
    Forget,
}

#[derive(Debug)]
pub struct Answer {
    pub key: Key,
    pub outcome: Outcome,
}

#[derive(Debug)]
pub enum Outcome {
    Invalidated,
    Observed(Result<(), Failure>),
    Started(Result<Started, Failure>),
    Pasted(Result<u32, Failure>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    Refused(String),
    Uncertain,
}

impl Failure {
    pub fn message(&self) -> String {
        match self {
            Self::Refused(why) => format!("handover refused: {why}"),
            Self::Uncertain => "outcome uncertain: an agent may have started or bytes been sent; don't repeat".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    pub pane: PaneId,
    pub place: Place,
    pub terminal: yori_client::TerminalId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    Inspecting,
    Unavailable,
    Editing,
    Starting(PaneId),
    Destination(Destination),
    Sending(Destination),
    Sent(Destination),
    Uncertain,
}

impl Phase {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Inspecting => "checking-source",
            Self::Unavailable => "unavailable",
            Self::Editing => "editing",
            Self::Starting(_) => "starting",
            Self::Destination(_) => "review-destination",
            Self::Sending(_) => "sending",
            Self::Sent(_) => "bytes-sent",
            Self::Uncertain => "uncertain",
        }
    }

    pub fn busy(&self) -> bool {
        matches!(self, Self::Inspecting | Self::Starting(_) | Self::Sending(_))
    }
}
