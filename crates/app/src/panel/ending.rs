//! After a panel stops: reopen the release that was kept, remove the plugin
//! or let everything go.
use super::{
    Delivery, Field, Hit, Panel, Stage,
    package::Installed,
    session::{Session, Start, Work},
};

impl Panel {
    /// The installed release that stayed when its update could not open.
    pub fn kept_release(&self) -> Option<&Installed> {
        let package = self.package().filter(|package| !package.installed())?;
        if self.recovery.is_some() { None } else { package.previous.as_ref() }
    }

    pub(super) fn confirm(&mut self, hit: Hit, deliver: impl Fn(Delivery) -> bool + Send + 'static) {
        match hit {
            Hit::ConfirmRemoval if self.bad_index() => self.clear_index(deliver),
            Hit::ConfirmRemoval if self.recovery.is_some() => self.clear(),
            Hit::ConfirmRemoval => self.remove(deliver),
            Hit::Cancel => self.keep(),
            Hit::Hide => {
                self.visible = false;
                self.removing = false;
            }
            _ => {}
        }
    }

    /// Decide against a removal.
    pub(super) fn keep(&mut self) {
        self.removing = false;
        if matches!(self.stage, Stage::RemoveInstalled) {
            self.clear();
        }
    }

    /// Nothing is running, under review or waiting to be recovered.
    pub(super) fn clear(&mut self) {
        self.stage = Stage::Closed;
        self.removing = false;
        self.access = false;
        self.recovery = None;
        self.package = None;
        self.problem = None;
        self.repository.clear();
        self.visible = self.browser.open;
        self.select(self.browser.open.then_some(Field::Surface));
    }

    pub(super) fn remove(&mut self, deliver: impl Fn(Delivery) -> bool + Send + 'static) {
        self.removing = false;
        self.problem = None;
        self.stage = match (std::mem::take(&mut self.stage), self.package().cloned()) {
            (Stage::Ready(session, view), _) => {
                // A removal that fails says so beside the draft.
                self.recovery = Some(view);
                session.submit(Work::Remove)
            }
            (Stage::Stopped(_) | Stage::Review | Stage::RemoveInstalled, Some(package)) => {
                Session::start(package, Start::Remove, &mut self.last_worker, deliver)
            }
            (stage, _) => stage,
        }
    }
}
