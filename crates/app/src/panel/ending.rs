//! After a panel stops: go back, reopen the release that was kept or remove
//! the plugin.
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
        if matches!(self.stage, Stage::RemoveInstalled) && matches!(hit, Hit::Cancel | Hit::Hide) {
            self.retry();
            self.browser.open = true;
            self.select(Some(Field::Surface));
            return;
        }
        match hit {
            Hit::ConfirmRemoval if self.bad_index() => self.clear_index(deliver),
            Hit::ConfirmRemoval if self.recovery.is_some() => self.retry(),
            Hit::ConfirmRemoval => self.remove(deliver),
            Hit::Cancel => self.removing = false,
            Hit::Hide => {
                self.visible = false;
                self.removing = false;
            }
            _ => {}
        }
    }

    pub(super) fn request_retry(&mut self) {
        if self.recovery.is_some() {
            self.removing = true;
        } else if matches!(self.stage, Stage::Stopped(_) | Stage::Review) {
            self.retry();
        }
    }

    pub(super) fn retry(&mut self) {
        self.removing = false;
        self.recovery = None;
        self.package = None;
        let url = self.repository.clone();
        self.stage = Stage::Install(url);
        self.problem = None;
        self.select(Some(Field::Repository));
    }

    pub(super) fn remove(&mut self, deliver: impl Fn(Delivery) -> bool + Send + 'static) {
        self.removing = false;
        self.problem = None;
        self.stage = match (std::mem::take(&mut self.stage), self.package().cloned()) {
            (Stage::Ready(session, _), _) => session.submit(Work::Remove),
            (Stage::Stopped(_) | Stage::Review | Stage::RemoveInstalled, Some(package)) => {
                Session::start(package, Start::Remove, &mut self.last_worker, deliver)
            }
            (stage, _) => stage,
        }
    }
}
