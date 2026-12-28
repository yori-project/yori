//! A viewer's file: read and made ready to draw, saved, and its text
//! coloured and previewed. All but the asking is on blocking threads: a big
//! file takes a while, and no window or connection waits for it.

use super::Carrier;
use crate::bridge::answers::{as_sent, unconnected};
use crate::bridge::notice::Notice;
use crate::language::messages::{files, refusals};
use crate::language::{Said, Theirs};
use crate::model::highlight::{highlight, language_of};
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::viewer::{Preview, PreviewAsk, SvgFonts, prepare};
use crate::model::workspace::files::{ViewerJob, ViewerMade, ViewerWork, ViewerWorkDone};
use crate::model::workspace::{Effect, Read, WriteError, WrittenFile};
use std::path::Path;
use yori_client::Client;
use yori_client::files::Stamp;

/// A file to save on its machine.
struct WriteRequest {
    machine: MachineId,
    pane: PaneId,
    path: String,
    bytes: Vec<u8>,
    unchanged: Option<Stamp>,
    generation: u64,
}

impl Carrier {
    /// A viewer's file read or saved, or its text worked on.
    pub(super) fn viewer_file_effect(&mut self, effect: Effect) {
        match effect {
            Effect::ReadFile { machine, pane, path, known } => self.read_file(machine, pane, path, known),
            Effect::WriteFile { machine, pane, path, bytes, unchanged, generation } => {
                self.write_file(WriteRequest { machine, pane, path, bytes, unchanged, generation })
            }
            Effect::ViewerWork(work) => self.viewer_work(work),
            _ => unreachable!("only viewer file effects reach `viewer_file_effect`"),
        }
    }

    fn read_file(&mut self, machine: MachineId, pane: PaneId, path: String, known: Option<Stamp>) {
        let (c, notify, fonts) = (self.clients.of(&machine), self.notify.clone(), self.svg_fonts.clone());
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => read(&c, path, known, fonts).await,
                None => unconnected(),
            };
            notify.send(Notice::Read { pane, result }).await;
        }));
    }

    fn write_file(&mut self, req: WriteRequest) {
        let (c, notify) = (self.clients.of(&req.machine), self.notify.clone());
        let WriteRequest { pane, path, bytes, unchanged, generation, .. } = req;
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => write(&c, path, bytes, unchanged).await,
                None => Err(WriteError { message: refusals::machine_not_connected().into(), changed_on_disk: false }),
            };
            notify.send(Notice::Written { pane, generation, result }).await;
        }));
    }

    /// Colour a viewer's text or make its preview.
    pub(super) fn viewer_work(&mut self, ViewerWork { pane, job }: ViewerWork) {
        let (notify, fonts) = (self.notify.clone(), self.svg_fonts.clone());
        self.tasks.push(tokio::spawn(async move {
            let made = match job {
                ViewerJob::Highlight { path, lines, generation } => {
                    let colour = move || highlighted(&path, &lines, generation);
                    tokio::task::spawn_blocking(colour).await.ok().flatten()
                }
                ViewerJob::Preview(ask) => Some(previewed(ask, fonts).await),
            };
            if let Some(made) = made {
                notify.send(Notice::ViewerWork(ViewerWorkDone { pane, made })).await;
            }
        }));
    }
}

/// The colours of `lines`, or none for a language with no grammar here.
fn highlighted(path: &Path, lines: &[String], generation: u64) -> Option<ViewerMade> {
    let language = language_of(path)?;
    let spans = highlight(language, lines)?;
    Some(ViewerMade::Highlighted { generation, spans, language: language.name() })
}

/// The preview `ask`ed for, or why it couldn't be made: the viewer asks for
/// no other until it hears.
async fn previewed(ask: PreviewAsk, fonts: SvgFonts) -> ViewerMade {
    let PreviewAsk { version, kind, source, side } = ask;
    let of = kind.clone();
    let made = tokio::task::spawn_blocking(move || of.render(&source, side, &fonts)).await;
    let preview: Preview = made.unwrap_or_else(|e| kind.failed(files::unprepared(Theirs::error(e.to_string())).into()));
    ViewerMade::Previewed { version, preview }
}

/// Read `path` with `client` for a viewer, and make it ready to draw;
/// nothing to make if its stamp is still `known`.
async fn read(client: &Client, path: String, known: Option<Stamp>, fonts: SvgFonts) -> Result<Read, Said> {
    let file = client.read_file_full(&path).await.map_err(as_sent)?;
    if known == Some(file.stamp) {
        return Ok(Read { file: file.path, stamp: file.stamp, doc: None });
    }
    tokio::task::spawn_blocking(move || {
        let doc = prepare(&file.path, &file.bytes, file.size, file.cut, &fonts);
        Read { file: file.path, stamp: file.stamp, doc: Some(doc) }
    })
    .await
    .map_err(|e| files::unprepared(Theirs::error(e.to_string())).into())
}

/// Write `bytes` to `path` with `client`, returning the new stamp or a typed
/// error indicating whether the daemon refused due to a stamp mismatch.
async fn write(
    client: &Client,
    path: String,
    bytes: Vec<u8>,
    unchanged: Option<Stamp>,
) -> Result<WrittenFile, WriteError> {
    match client.write_file(&path, bytes, unchanged).await {
        Ok(written) => Ok(WrittenFile { file: written.path, stamp: written.stamp, size: written.size }),
        Err(yori_client::Error::Refused(why)) => {
            let changed_on_disk = why.contains("changed since it was read");
            Err(WriteError { message: as_sent(why), changed_on_disk })
        }
        Err(err) => Err(WriteError { message: as_sent(err), changed_on_disk: false }),
    }
}
