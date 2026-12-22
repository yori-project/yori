//! Native controls and a private worker belong to the app window.
mod manifest;
mod object;
pub(crate) mod package;
pub(crate) mod protocol;
#[cfg(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64")))]
pub(crate) mod runtime;
mod session;
pub(crate) use session::Workers;

pub(crate) mod browser;
mod consent;
mod delivery;
mod editing;
pub(crate) use consent::Transfer;
use package::{Package, Scope};
use protocol::{API, Action, Request, View};
use session::{Session, Start, Work};
use std::sync::Arc;

pub(crate) const SUPPORTED: bool = cfg!(all(
    feature = "panels",
    any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64"))
));
#[cfg(not(feature = "panels"))]
const _: () = assert!(!SUPPORTED);

#[derive(Default)]
pub(crate) struct Panel {
    pub visible: bool,
    pub browser: browser::Browser,
    pub stage: Stage,
    pub problem: Option<&'static str>,
    rejected_edit: Option<&'static str>,
    pub focus: Option<Field>,
    pub cursor: usize,
    pub page: Page,
    pub details: usize,
    pub generation: u64,
    pub packages: Vec<package::Manifest>,
    package: Option<Arc<Package>>,
    pub access: bool,
    pub transfer: Option<Transfer>,
    pub drag: Option<(u64, u64, u16)>,
    pub source_missing: bool,
    pub removing: bool,
    pub recovery: Option<View>,
    pub repository: String,
    paste_revision: u64,
}

/// Keep the visible input on screen when a terminal takes keyboard focus.
#[derive(Debug, PartialEq)]
pub(crate) enum Page {
    Number(usize),
    Reveal(u16),
}

impl Default for Page {
    fn default() -> Self {
        Self::Number(0)
    }
}

/// A reply is routed to exactly one instance.
pub struct Delivery {
    instance: Arc<()>,
    result: Result<Response, &'static str>,
}

enum Response {
    Catalog(Box<browser::Catalog>),
    Cleared,
    View(View),
    Review(Arc<Package>),
}

#[derive(Default)]
pub(crate) enum Stage {
    #[default]
    Closed,
    Install(String),
    Checking(Arc<()>),
    Review,
    RemoveInstalled,
    Pending(Session),
    Ready(Session, View),
    Stopped(&'static str),
}

/// The native editor with keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Field {
    /// Host repository editor.
    Repository,
    /// Search public and installed entries.
    Search,
    /// Guest input in the current view.
    Input(u16),
    /// Own keyboard focus without an editable field.
    Surface,
}

/// Host controls are distinct from the guest's local action IDs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    /// Registry navigation.
    Browse(browser::Nav),
    /// Non-interactive space.
    Background,
    /// Keep the private process while hidden.
    Hide,
    /// Inspect publisher and approval evidence without launching.
    Inspect,
    /// Open or close permissions.
    Access,
    /// Grant or revoke an individual scope.
    Scope(Scope),
    /// Preview a transfer.
    Offer(Scope),
    /// Confirm this exact transfer.
    Send,
    /// Drop a card here.
    Lane(u16),
    /// Install or reopen the verified package.
    Install,
    /// Focus a native field.
    Edit(Field),
    /// Select a test fixture.
    Choose(usize),
    /// Select a page of controls.
    Page(usize),
    /// Next host review page.
    Details(usize),
    /// Ask for removal.
    Remove,
    /// Remove only from the confirmation screen.
    ConfirmRemoval,
    /// Cancel removal.
    Cancel,
    /// Retry from a fresh install form.
    Retry,
    /// Turn and local action identifier.
    Button(u64, u16),
}

impl Panel {
    pub fn open(&mut self) {
        if self.browser.open {
            return;
        }
        self.generation += 1;
        self.drag = None;
        self.transfer = None;
        if matches!(self.stage, Stage::Closed) {
            #[cfg(feature = "harness")]
            if fixture() {
                self.packages = package::examples();
            }
            self.stage = Stage::Install(String::new());
            self.choose(0);
        }
        self.visible = true;
        self.restore_focus();
    }

    fn choose(&mut self, index: usize) {
        if let Some(package) = self.packages.get(index) {
            self.package = None;
            self.repository = package.repository.clone();
            self.stage = Stage::Install(package.repository.clone());
            self.problem = None;
            self.select(Some(Field::Repository));
        }
    }

    pub fn package(&self) -> Option<&Arc<Package>> {
        self.package.as_ref()
    }

    pub fn focused(&self) -> bool {
        self.visible && self.focus.is_some()
    }

    fn restore_focus(&mut self) {
        let field = match &self.stage {
            Stage::Install(_) => Field::Repository,
            Stage::Ready(_, view) => view
                .inputs()
                .map(|(id, _, _)| Field::Input(id))
                .find(|f| Some(*f) == self.focus)
                .or_else(|| self.next_field())
                .unwrap_or(Field::Surface),
            _ => Field::Surface,
        };
        self.select(Some(field));
    }

    pub fn act(&mut self, hit: Hit, deliver: impl Fn(Delivery) -> bool + Send + 'static) {
        if !self.visible || matches!(hit, Hit::Background) {
            return;
        }
        self.cancel_paste();
        self.generation += 1;
        match hit {
            Hit::Browse(nav) => self.navigate(nav, deliver),
            Hit::Edit(Field::Search) if self.browser.open => self.navigate(browser::Nav::Search, deliver),
            _ if self.browser.open => {}
            _ => self.panel_hit(hit, deliver),
        }
    }

    fn panel_hit(&mut self, hit: Hit, deliver: impl Fn(Delivery) -> bool + Send + 'static) {
        if let Hit::Details(index) = hit {
            self.details = index;
            if let Some(t) = &mut self.transfer {
                t.generation = self.generation
            }
            return;
        }
        if !matches!(hit, Hit::Scope(_)) {
            self.details = 0
        }
        self.source_missing = false;
        self.drag = None;
        self.transfer = None;
        if self.removing {
            self.confirm(hit, deliver);
            return;
        }
        if self.consent_hit(hit) {
            return;
        }
        self.route(hit, deliver);
    }

    fn route(&mut self, hit: Hit, deliver: impl Fn(Delivery) -> bool + Send + 'static) {
        match (hit, &self.stage) {
            (Hit::Hide, _) => {
                self.visible = false;
                self.access = false;
            }
            (Hit::Edit(field), _) => self.select(Some(field)),
            (Hit::Page(page), _) => {
                self.page = Page::Number(page);
                self.select(Some(Field::Surface));
            }
            (Hit::Choose(index), Stage::Install(_)) => self.choose(index),
            (Hit::Retry, _) => self.request_retry(),
            (Hit::Inspect, Stage::Install(_)) => {
                self.problem = None;
                self.dispatch(hit, deliver);
            }
            _ if self.problem.is_none() => self.dispatch(hit, deliver),
            _ => {}
        }
    }

    fn confirm(&mut self, hit: Hit, deliver: impl Fn(Delivery) -> bool + Send + 'static) {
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

    fn request_retry(&mut self) {
        if self.recovery.is_some() {
            self.removing = true;
        } else if matches!(self.stage, Stage::Stopped(_) | Stage::Review) {
            self.retry();
        }
    }

    fn retry(&mut self) {
        self.removing = false;
        self.recovery = None;
        self.package = None;
        let url = self.repository.clone();
        self.stage = Stage::Install(url);
        self.problem = None;
        self.select(Some(Field::Repository));
    }

    fn remove(&mut self, deliver: impl Fn(Delivery) -> bool + Send + 'static) {
        self.removing = false;
        self.problem = None;
        self.stage = match (std::mem::take(&mut self.stage), self.package().cloned()) {
            (Stage::Ready(session, _), _) => session.submit(Work::Remove),
            (Stage::Stopped(_) | Stage::Review | Stage::RemoveInstalled, Some(package)) => {
                Session::start(package, Start::Remove, deliver)
            }
            (stage, _) => stage,
        }
    }

    fn dispatch(&mut self, hit: Hit, deliver: impl Fn(Delivery) -> bool + Send + 'static) {
        match (hit, &self.stage) {
            (Hit::Inspect, Stage::Install(url)) => self.inspect(url.clone(), deliver),
            (Hit::Install, Stage::Review) => {
                if let Some(package) = self.package().cloned()
                    && package.approval.permitted()
                {
                    self.stage = Session::start(package, Start::Open, deliver);
                }
            }
            (Hit::Button(turn, id), Stage::Ready(_, v)) if turn == v.turn && v.actions().any(|i| i.id == id) => {
                self.submit(Action::Submit { id })
            }
            _ => {}
        }
    }

    pub fn submit(&mut self, action: Action) {
        if !self.visible || self.browser.open || self.removing || self.warning().is_some() {
            return;
        }
        let Stage::Ready(_, view) = &self.stage else { return };
        if !self.permits_action(view, &action) {
            return;
        }
        let Some(turn) = view.turn.checked_add(1) else { return };
        if matches!(action, Action::Selection { .. } | Action::Project { .. }) {
            self.page = Page::default();
            self.focus = Some(Field::Surface);
        }
        let Stage::Ready(session, view) = std::mem::take(&mut self.stage) else { return };
        self.generation += 1;
        self.drag = None;
        self.transfer = None;
        self.access = false;
        let fields = view.fields();
        self.recovery = Some(view);
        self.stage = session.submit(Work::Submit(Request { api: API, turn, action, fields, state: String::new() }));
    }

    fn permits_action(&self, view: &View, action: &Action) -> bool {
        match action {
            Action::Open => false,
            Action::Selection { .. } => self.access && self.allowed(Scope::Selection),
            Action::Project { .. } => self.access && self.allowed(Scope::Project),
            Action::Submit { .. } => !self.access,
            Action::Move { item, column } => !self.access && view.can_move(*item, *column),
        }
    }

    pub fn fixture_view(&self) -> serde_json::Value {
        if self.visible
            && let Stage::Install(url) = &self.stage
        {
            return serde_json::json!({"repository":url,"problem":self.problem});
        }
        if self.visible
            && let Stage::Ready(_, view) = &self.stage
            && let Some(package) = self.package()
        {
            return serde_json::json!({"package":package.id,"digest":package.digest,"turn":view.turn,"storage":self.allowed(Scope::Storage),"access":self.access,"components":view.components});
        }
        serde_json::Value::Null
    }
}

pub(crate) fn fixture() -> bool {
    cfg!(feature = "harness") && std::env::var_os("YORI_TEST_PANEL").is_some()
}

#[cfg(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64")))]
use runtime::serve;

#[cfg(not(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64"))))]
fn serve(
    _: &Package,
    _: std::sync::mpsc::Receiver<Work>,
    _: session::Latest,
    _: impl Fn(View) -> bool,
) -> Result<(), &'static str> {
    Err("panel isolation is unavailable on this platform")
}

#[cfg(test)]
mod tests;
