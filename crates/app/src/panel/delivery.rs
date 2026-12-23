use super::*;

/// What the window does once a reply has changed its panel.
#[derive(Debug, PartialEq)]
pub(crate) enum Aftermath {
    /// The extension opened: it goes beside the panes.
    LeaveSettings,
    /// What is installed changed.
    Refresh,
    /// The extension asked for by name has its page open.
    Review,
    /// It failed where no page shows it.
    Say(&'static str),
}

pub(super) const REMOVED: &str = "panel removed";

impl Panel {
    pub fn receive(&mut self, delivery: Delivery) -> Option<Aftermath> {
        if self.browser.loading.as_ref().is_some_and(|id| Arc::ptr_eq(id, &delivery.instance)) {
            self.browser.loading = None;
            self.browser.catalog = match delivery.result {
                Ok(Response::Catalog(c)) => *c,
                Err(why) => browser::Catalog { status: Some(why), ..Default::default() },
                _ => return None,
            };
            self.browser.reset();
            self.generation += 1;
            return self.browser.find_wanted().then_some(Aftermath::Review);
        }
        let matches = match &self.stage {
            Stage::Checking(id) => Arc::ptr_eq(id, &delivery.instance),
            Stage::Pending(s) | Stage::Ready(s, _) => Arc::ptr_eq(&s.instance, &delivery.instance),
            _ => false,
        };
        if !matches {
            return None;
        }
        self.generation += 1;
        self.drag = None;
        self.transfer = None;
        self.access = false;
        if self.recovery.is_none() {
            self.page = Page::default();
        }
        let unsent = self.rejected_edit.take();
        let aftermath = self.accept(delivery.result);
        if matches!(&self.stage, Stage::Ready(_,view) if view.inputs().next().is_some()) {
            self.rejected_edit = unsent;
        }
        if self.browser.open {
            self.select(Some(Field::Surface))
        }
        aftermath
    }
    fn accept(&mut self, reply: Result<Response, &'static str>) -> Option<Aftermath> {
        match reply {
            Err(REMOVED) => return self.cleared(),
            Err(why) => {
                self.problem = None;
                self.removing = false;
                if let Stage::Ready(_, view) = std::mem::take(&mut self.stage) {
                    self.recovery = Some(view)
                }
                self.stage = Stage::Stopped(why);
                if self.setting_up() && !self.browser.open {
                    self.clear();
                    return Some(Aftermath::Say(why));
                }
            }
            Ok(Response::Cleared) if matches!(self.stage, Stage::Checking(_)) => return self.cleared(),
            Ok(Response::Review(package)) if matches!(self.stage, Stage::Checking(_)) => {
                self.package = Some(package);
                self.stage = Stage::Review;
                if self.focus.is_some() {
                    self.restore_focus();
                }
            }
            Ok(Response::View(view)) if matches!(self.stage, Stage::Pending(_)) => {
                let Stage::Pending(session) = std::mem::take(&mut self.stage) else { return None };
                self.record_installation();
                let opened = self.recovery.take().is_none();
                self.stage = Stage::Ready(session, view);
                self.resume_editing();
                if opened {
                    return self.opened();
                }
            }
            _ => {}
        }
        None
    }

    fn cleared(&mut self) -> Option<Aftermath> {
        self.clear();
        self.browser.open.then_some(Aftermath::Refresh)
    }

    /// A new extension comes up beside the panes, and has the keys if the
    /// person waited for it.
    fn opened(&mut self) -> Option<Aftermath> {
        let waited = self.browser.open;
        if waited {
            self.exit_browser();
            self.show();
        }
        self.visible = true;
        waited.then_some(Aftermath::LeaveSettings)
    }

    /// The runtime installs a release before it sends a first view.
    fn record_installation(&mut self) {
        if let Some(package) = self.package.as_mut().filter(|package| !package.installed()) {
            let package = Arc::make_mut(package);
            package.previous = Some(Installed::of(package));
        }
    }
}
