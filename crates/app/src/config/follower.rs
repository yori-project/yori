//! The config thread's work: read the folder again whenever it changes, and
//! write what the window asks.

use super::confirming::Confirming;
use super::{
    Last, Notice, Request, action_icons, languages, layouts, load, quick_actions, settings_file, snippets, watch,
};
use crate::model::keymap::Platform;
use crate::paths::Paths;
use std::ops::ControlFlow;
use std::sync::mpsc;
use std::time::Instant;

/// What the thread works with.
pub(super) struct Follower<N> {
    pub paths: Paths,
    pub platform: Platform,
    pub last: Last,
    pub watcher: watch::Watcher,
    pub confirming: Confirming,
    pub notify: N,
}

impl<N: Fn(Notice)> Follower<N> {
    /// Read the folder whenever it changes and do what is asked, until the
    /// app quits.
    pub fn run(mut self, requests: &mpsc::Receiver<Request>) {
        // Once at the start: the files to watch (kqueue watches each
        // file), and anything changed since the launch read them.
        self.reload();
        loop {
            let again_at = self.confirming.read_again_at();
            match self.watcher.wait(again_at) {
                watch::Woke::Changed => self.reload(),
                watch::Woke::Asked if again_at.is_some_and(|at| at <= Instant::now()) => self.confirm(),
                watch::Woke::Asked => {}
                watch::Woke::Stop => return,
            }
            if self.answer(requests).is_break() {
                return;
            }
        }
    }

    /// Do everything the window has asked for, reading again at most once
    /// for however many times it asked to. Breaks once the window is gone.
    fn answer(&mut self, requests: &mpsc::Receiver<Request>) -> ControlFlow<()> {
        let mut reloaded = false;
        loop {
            match requests.try_recv() {
                Ok(request) => self.handle_request(request, &mut reloaded),
                Err(mpsc::TryRecvError::Empty) => return ControlFlow::Continue(()),
                Err(mpsc::TryRecvError::Disconnected) => return ControlFlow::Break(()),
            }
        }
    }

    fn handle_request(&mut self, request: Request, reloaded: &mut bool) {
        match request {
            Request::Set { id, key, value } => {
                let saved = settings_file::set(&self.paths.config.join("settings.toml"), &key, &value);
                if saved.is_ok() {
                    self.reload();
                    *reloaded = true;
                }
                (self.notify)(Notice::Saved { id, result: saved });
            }
            Request::Snippets(change) => {
                self.show_after(Notice::SnippetsChanged(snippets::change(&self.paths.config, &change)), reloaded)
            }
            Request::LanguageFile(tag) => {
                self.show_after(Notice::LanguageFile(languages::file_to_edit(&self.paths.config, &tag)), reloaded);
            }
            Request::QuickActions(change) => {
                self.show_after(
                    Notice::QuickActionsChanged(quick_actions::change(&self.paths.config, &change)),
                    reloaded,
                );
            }
            Request::AddIcon(path) => {
                let added = action_icons::add(&self.paths.config, &path, &self.last.action_icons);
                self.show_after(Notice::IconAdded(added), reloaded);
            }
            Request::WriteLayout(file) => {
                let result = layouts::write(&self.paths.config, &file);
                // Adopt the verified bytes before a reload can treat this
                // window's own write as an external edit.
                (self.notify)(Notice::LayoutWritten(file.id, result));
                self.reload();
                *reloaded = true;
            }
            Request::RunLayoutWrite(work) => self.run_layout_write(work, reloaded),
            Request::UseLayouts(names) => {
                self.last.layouts.use_only(names);
                self.reload();
                *reloaded = true;
            }
            Request::Reload if !*reloaded => {
                self.reload();
                *reloaded = true;
            }
            Request::Reload => {}
        }
    }

    fn run_layout_write(&mut self, work: layouts::LayoutWriteWork, reloaded: &mut bool) {
        let (saved, finish) = work(&self.paths.config);
        if saved {
            self.reload();
            *reloaded = true;
        }
        (self.notify)(Notice::LayoutWriteDone(finish));
    }

    fn show_after(&mut self, notice: Notice, reloaded: &mut bool) {
        self.reload();
        *reloaded = true;
        (self.notify)(notice);
    }

    /// Read `settings.toml` again for the usage reports it leaves out. An
    /// app nobody is using draws nothing for it: the window is told of them
    /// alone, unless something else in the file isn't as it was.
    fn confirm(&mut self) {
        let (read, _) = settings_file::load(&self.paths.config, &self.last.settings, &mut Vec::new());
        if read != self.last.settings {
            return self.reload();
        }
        let confirmed = self.confirming.applies(read.usage_reports, Instant::now());
        self.last.settings.usage_reports = confirmed;
        (self.notify)(Notice::UsageReports(confirmed));
    }

    /// Read the folder again and tell the window.
    fn reload(&mut self) {
        let mut loaded = load(&self.paths, self.platform, &self.last);
        let usage_reports = &mut loaded.settings.usage_reports;
        *usage_reports = self.confirming.applies(*usage_reports, Instant::now());
        self.last = loaded.last();
        self.watcher.watch_files(&self.paths.config, &loaded);
        (self.notify)(Notice::Loaded(Box::new(loaded)));
    }
}

impl super::Config {
    /// Run a validated layout write on the config worker thread, reloading
    /// before invoking the returned completion callback on the UI thread.
    pub(crate) fn run_layout_write(&self, work: layouts::LayoutWriteWork) -> Result<(), crate::language::Said> {
        self.requests
            .try_send(Request::RunLayoutWrite(work))
            .map_err(|_| crate::language::Said::from(crate::language::messages::config::too_many_changes()))?;
        self.waker.wake();
        Ok(())
    }
}
