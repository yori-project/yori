//! Adding a machine over SSH: the card runs `yori connect` in a terminal
//! of its own, follows it, answers its questions and sees how it ended.

use super::super::layout::PaneId;
use super::address::{refuse_address, refuse_name};
use super::plain_why::lower_first;
use super::{Asked, Connect, ConnectEffect, FieldId, Heard, Installing, Page, Run, RunEnd, RunStep};
use std::path::PathBuf;

impl Connect {
    /// A run that has ended: once, the machines are read again; one that
    /// added its machine closes the card, says so in the footer, and its
    /// tab is closed once its terminal has ended.
    pub(super) fn ended(&mut self, out: &mut Heard) {
        let Some(r) = self.run.as_mut() else { return };
        let Some(end) = &r.end else { return };
        if !r.refreshed {
            r.refreshed = true;
            out.refresh = true;
            if let RunEnd::Done { name, warning, .. } = end {
                self.said = Some(added_said(name, warning.as_deref()));
                if self.open {
                    out.effects.extend(self.close());
                }
            }
        }
        self.close_added_run(out);
    }

    /// A run that added its machine, its terminal ended and its file
    /// read: its tab is closed and the run forgotten.
    fn close_added_run(&mut self, out: &mut Heard) {
        let Some(r) = self.run.as_ref() else { return };
        if matches!(r.end, Some(RunEnd::Done { .. })) && r.exited.is_some() && !r.following {
            out.close = Some(r.pane);
            self.run = None;
        }
    }

    /// The SSH run's command for `dest` (called `name`, if given), or why
    /// not: `yori connect <dest> [--name <name>] [--events <file>]`, with
    /// the `yori` found, and its events file. One run at a time.
    pub fn run_command(&mut self, dest: &str, name: Option<&str>) -> Result<(Vec<String>, Option<PathBuf>), String> {
        let dest = dest.trim();
        let name = name.map(str::trim).filter(|n| !n.is_empty());
        if let Some(r) = self.run.as_ref().filter(|r| !r.is_over()) {
            let why = format!("adding {} is under way: finish or cancel it first", r.short());
            self.refused = Some(why.clone());
            return Err(why);
        }
        if let Some(why) = refuse_address(dest).or_else(|| name.and_then(refuse_name)) {
            self.refused = Some(why.clone());
            return Err(why);
        }
        self.refused = None;
        let yori = self.yori.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "yori".into());
        let mut argv = vec![yori, "connect".into(), dest.to_string()];
        if let Some(n) = name {
            argv.extend(["--name".into(), n.to_string()]);
        }
        // Add is the go-ahead and a new host key is trusted the first time:
        // it goes on by itself.
        argv.extend(["--yes".into(), "--accept-new-host-key".into()]);
        // A file of the app's own, its name this run's alone.
        let file = self
            .events_dir
            .as_ref()
            .map(|dir| dir.join(format!("connect-{}-{}.events", self.events_tag, self.next + 1)));
        if let Some(f) = &file {
            argv.extend(["--events".into(), f.display().to_string()]);
        }
        Ok((argv, file))
    }

    /// The run's terminal started in `pane` (its tab behind the card):
    /// follow it.
    pub fn started_run(
        &mut self,
        pane: PaneId,
        dest: &str,
        name: Option<&str>,
        file: Option<PathBuf>,
    ) -> Vec<ConnectEffect> {
        let id = self.fresh();
        self.pairing = self.pairing.take().filter(|p| !p.is_over());
        self.run = Some(Run {
            id,
            // Its command has `--yes` (`Connect::run_command`).
            auto: true,
            asks: None,
            pane,
            dest: dest.trim().to_string(),
            name: name.map(str::trim).filter(|n| !n.is_empty()).map(str::to_string),
            file: file.clone(),
            at: RunStep::Reach,
            summary: None,
            kind: None,
            plan: Vec::new(),
            note: None,
            restart: false,
            question: None,
            answering: None,
            end: None,
            exited: None,
            following: file.is_some(),
            returning: false,
            refreshed: false,
        });
        self.fields.remove(&FieldId::Address);
        self.editing = None;
        self.page = Page::List;
        match file {
            Some(file) => vec![ConnectEffect::Follow { run: id, file }],
            None => Vec::new(),
        }
    }

    /// The run's terminal in `pane` ended, `how`: read what's left of its
    /// events, then settle it.
    pub fn pane_ended(&mut self, pane: PaneId, how: Installing) -> Heard {
        let mut out = Heard::default();
        let Some(r) = self.run.as_mut().filter(|r| r.pane == pane && r.exited.is_none()) else { return out };
        r.exited = Some(how);
        if r.following {
            out.effects.push(ConnectEffect::Unfollow { run: r.id });
        } else {
            r.settle();
        }
        self.ended(&mut out);
        out
    }

    /// An answer to the run's question `asked`: the run's terminal and
    /// what to type into it (`y` or `n`, and Enter), or why not.
    pub fn answer_run(&mut self, asked: Asked, yes: bool) -> Result<(PaneId, Vec<u8>), String> {
        let Some(r) = self.run.as_mut().filter(|r| !r.is_over()) else {
            return Err("no machine is being added over SSH".into());
        };
        match &r.question {
            Some((q, _)) if *q == asked => {}
            _ => return Err(format!("{} isn't being asked now", asked.command())),
        }
        if r.answering.is_some() {
            return Err("answered already: waiting for it to go on".into());
        }
        r.answering = Some(asked);
        Ok((r.pane, if yes { b"y\r".to_vec() } else { b"n\r".to_vec() }))
    }

    /// The answer couldn't be typed: ask again.
    pub fn unanswered(&mut self) {
        if let Some(r) = self.run.as_mut() {
            r.answering = None;
        }
    }

    /// "Back" from a run that failed: the list again (its tab is kept).
    pub fn dismiss_run(&mut self) -> Result<(), String> {
        match &self.run {
            Some(r) if r.is_over() => {
                self.run = None;
                self.page = Page::List;
                Ok(())
            }
            Some(_) => Err("it's still under way".into()),
            None => Err("no machine is being added over SSH".into()),
        }
    }
}

/// What the footer says of a run that added its machine `name`, with its
/// warning if it has one.
fn added_said(name: &str, warning: Option<&str>) -> String {
    match warning {
        Some(w) => format!("{name} is added, but {}", lower_first(w)),
        None => format!("{name} is connected"),
    }
}
