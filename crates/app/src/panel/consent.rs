use super::*;

#[derive(PartialEq)]
pub(crate) struct Transfer {
    pub source: String,
    pub action: Action,
    pub generation: u64,
}
impl Panel {
    pub fn bad_index(&self) -> bool {
        #[cfg(any(
            all(target_os = "linux", target_arch = "x86_64"),
            all(target_os = "macos", target_arch = "aarch64")
        ))]
        if matches!(self.stage, Stage::Stopped(super::runtime::BAD_CACHE)) {
            return true;
        }
        false
    }
    pub(super) fn clear_index(&mut self, deliver: impl Fn(Delivery) -> bool + Send + 'static) {
        self.removing = false;
        #[cfg(any(
            all(target_os = "linux", target_arch = "x86_64"),
            all(target_os = "macos", target_arch = "aarch64")
        ))]
        self.review_task(deliver, |url| super::runtime::clear_index(url).map(|()| Response::Cleared));
        #[cfg(not(any(
            all(target_os = "linux", target_arch = "x86_64"),
            all(target_os = "macos", target_arch = "aarch64")
        )))]
        let _ = deliver;
    }
    pub(super) fn inspect(&mut self, url: String, deliver: impl Fn(Delivery) -> bool + Send + 'static) {
        let Some(url) = package::canonical_repository(&url) else {
            self.problem = Some("Enter https://github.com/owner/repo");
            return;
        };
        self.repository = url;
        self.review_task(deliver, |url| inspect(url).map(|p| Response::Review(Arc::new(p))));
    }
    pub(super) fn review_task(
        &mut self,
        deliver: impl Fn(Delivery) -> bool + Send + 'static,
        task: impl FnOnce(&str) -> Result<Response, &'static str> + Send + 'static,
    ) {
        let url = self.repository.clone();
        let instance = Arc::new(());
        self.stage = Stage::Checking(instance.clone());
        if std::thread::Builder::new()
            .name("panel-review".into())
            .spawn(move || {
                let result = task(&url);
                deliver(Delivery { instance, result });
            })
            .is_err()
        {
            self.stage = Stage::Stopped("Cannot start review");
        }
    }
    pub fn allowed(&self, scope: Scope) -> bool {
        self.package().is_some_and(|p| p.grants.contains(&scope))
    }
    pub(super) fn consent_hit(&mut self, hit: Hit) -> bool {
        match hit {
            Hit::Access if matches!(self.stage, Stage::Ready(..)) => {
                self.access = !self.access;
                self.restore_focus();
            }
            Hit::Scope(scope) => self.permission(scope),
            Hit::Notes(choice) if matches!(self.stage, Stage::Review) => self.choose_notes(choice),
            Hit::Remove => {
                self.access = false;
                self.removing = true;
            }
            Hit::Hide => return false,
            _ => return self.access,
        }
        true
    }
    /// Choosing again takes the choice back.
    fn choose_notes(&mut self, choice: Notes) {
        let Some(package) = self.package.as_mut() else { return };
        if let Some(handover) = &mut Arc::make_mut(package).handover {
            handover.choice = if handover.choice == Some(choice) { None } else { Some(choice) };
        }
    }
    fn permission(&mut self, scope: Scope) {
        let Some(package) = self.package.as_mut() else {
            return;
        };
        if !package.scopes.contains(&scope) {
            return;
        }
        match &self.stage {
            Stage::Review => {
                let grants = &mut Arc::make_mut(package).grants;
                if !grants.remove(&scope) {
                    grants.insert(scope);
                }
            }
            Stage::Ready(s, _) if self.access => {
                let revoked = Arc::make_mut(package).grants.remove(&scope);
                if revoked && scope == Scope::Storage && !s.send(Work::RevokeStorage) {
                    self.problem = Some("Storage stopped · keep a copy of your draft");
                }
            }
            _ => {}
        }
    }
}
#[cfg(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64")))]
use super::runtime::inspect;
#[cfg(not(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64"))))]
fn inspect(_: &str) -> Result<Package, &'static str> {
    Err("Unsupported platform")
}
