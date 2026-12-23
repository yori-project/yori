use super::*;
impl Panel {
    pub fn receive(&mut self, delivery: Delivery) {
        if self.browser.loading.as_ref().is_some_and(|id| Arc::ptr_eq(id, &delivery.instance)) {
            self.browser.loading = None;
            self.browser.catalog = match delivery.result {
                Ok(Response::Catalog(c)) => *c,
                Err(why) => browser::Catalog { status: Some(why), ..Default::default() },
                _ => return,
            };
            self.browser.reset();
            self.generation += 1;
            return;
        }
        let matches = match &self.stage {
            Stage::Checking(id) => Arc::ptr_eq(id, &delivery.instance),
            Stage::Pending(s) | Stage::Ready(s, _) => Arc::ptr_eq(&s.instance, &delivery.instance),
            _ => false,
        };
        if !matches {
            return;
        }
        self.generation += 1;
        self.drag = None;
        self.transfer = None;
        self.access = false;
        if self.recovery.is_none() {
            self.page = Page::default();
        }
        let unsent = self.rejected_edit.take();
        self.accept(delivery.result);
        if matches!(&self.stage, Stage::Ready(_,view) if view.inputs().next().is_some()) {
            self.rejected_edit = unsent;
        }
        if self.browser.open {
            self.select(Some(Field::Surface))
        }
    }
    fn accept(&mut self, reply: Result<Response, &'static str>) {
        match reply {
            Err(why) => {
                self.problem = None;
                self.removing = false;
                if let Stage::Ready(_, view) = std::mem::take(&mut self.stage) {
                    self.recovery = Some(view)
                }
                self.stage = Stage::Stopped(why);
            }
            Ok(Response::Cleared) if matches!(self.stage, Stage::Checking(_)) => self.retry(),
            Ok(Response::Review(package)) if matches!(self.stage, Stage::Checking(_)) => {
                self.package = Some(package);
                self.stage = Stage::Review;
                if self.focus.is_some() {
                    self.restore_focus();
                }
            }
            Ok(Response::View(view)) if matches!(self.stage, Stage::Pending(_)) => {
                let Stage::Pending(session) = std::mem::take(&mut self.stage) else { return };
                self.record_installation();
                self.recovery = None;
                self.stage = Stage::Ready(session, view);
                self.resume_editing();
            }
            _ => {}
        }
    }

    /// The runtime installs a release before it sends a first view.
    fn record_installation(&mut self) {
        if let Some(package) = self.package.as_mut().filter(|package| !package.installed()) {
            let package = Arc::make_mut(package);
            package.previous = Some(Installed::of(package));
        }
    }
}
