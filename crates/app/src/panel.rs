//! Native controls and a private worker belong to the app window.
mod manifest;
mod object;
pub(crate) mod package;
pub(crate) mod protocol;
#[cfg(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64")))]
pub(crate) mod runtime;
mod session;
pub(crate) use session::{CLOSING as PANELS_END_WITHIN, Workers};

pub(crate) mod browser;
mod consent;
mod delivery;
mod editing;
mod ending;
use crate::language::Languages;
use crate::language::Message;
pub(crate) use consent::Transfer;
pub(crate) use delivery::Aftermath;
use package::{Installed, Notes, Package, Scope};
use protocol::{API, Action, Request, View};
use session::{Session, Start, Work};
use std::sync::Arc;

pub(crate) const SUPPORTED: bool = cfg!(all(
    feature = "panels",
    any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64"))
));
#[cfg(not(feature = "panels"))]
const _: () = assert!(!SUPPORTED);

/// An installed extension, as Jump anywhere lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct Extension {
    /// Its name.
    pub name: String,
    /// Where it comes from, which is what identifies it.
    pub repository: String,
}

#[derive(Default)]
pub(crate) struct Panel {
    pub visible: bool,
    pub browser: browser::Browser,
    pub stage: Stage,
    pub problem: Option<Message>,
    rejected_edit: Option<Message>,
    pub focus: Option<Field>,
    pub cursor: usize,
    pub page: Page,
    pub details: usize,
    pub generation: u64,
    package: Option<Arc<Package>>,
    pub access: bool,
    pub transfer: Option<Transfer>,
    pub drag: Option<(u64, u64, u16)>,
    pub source_missing: bool,
    pub removing: bool,
    pub recovery: Option<View>,
    pub repository: String,
    paste_revision: u64,
    last_worker: Option<session::Ended>,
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
    result: Result<Response, Message>,
}

enum Response {
    Catalog(Box<browser::Catalog>),
    Cleared,
    Removed,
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
    Stopped(Message),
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
    /// Decide about the notes of the native release this one replaces.
    Notes(Notes),
    /// Review the installed release after a failed update.
    Reopen,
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
    /// Let go of the draft a stopped panel left.
    Discard,
    /// Turn and local action identifier.
    Button(u64, u16),
}

impl Panel {
    /// Bring the running extension, hidden or not, beside the panes.
    pub fn show(&mut self) {
        self.generation += 1;
        self.drag = None;
        self.transfer = None;
        self.visible = true;
        self.restore_focus();
    }

    /// An extension is open, or stopped with a draft to recover: all the
    /// side panel ever shows.
    pub fn running(&self) -> bool {
        matches!(self.stage, Stage::Ready(..)) || self.recovery.is_some()
    }

    /// On the way to a running extension, or to its removal: shown on the
    /// extension's page in Settings.
    pub fn setting_up(&self) -> bool {
        !self.running() && !matches!(self.stage, Stage::Closed)
    }

    /// Whether the running extension is the one from `repository`.
    pub fn runs(&self, repository: &str) -> bool {
        self.running() && self.package().is_some_and(|p| p.repository == repository)
    }

    pub fn package(&self) -> Option<&Arc<Package>> {
        self.package.as_ref()
    }

    pub fn side_visible(&self) -> bool {
        self.visible && !self.browser.open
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
            _ if self.browser.open && !self.setting_up() => {}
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
            (Hit::Discard, _) if self.recovery.is_some() => self.removing = true,
            (Hit::Reopen, Stage::Stopped(_)) if self.kept_release().is_some() => {
                self.problem = None;
                self.inspect(self.repository.clone(), deliver);
            }
            (Hit::Inspect, Stage::Install(_)) => {
                self.problem = None;
                self.dispatch(hit, deliver);
            }
            _ if self.problem.is_none() => self.dispatch(hit, deliver),
            _ => {}
        }
    }

    fn dispatch(&mut self, hit: Hit, deliver: impl Fn(Delivery) -> bool + Send + 'static) {
        match (hit, &self.stage) {
            (Hit::Inspect, Stage::Install(url)) => self.inspect(url.clone(), deliver),
            (Hit::Install, Stage::Review) => {
                if let Some(package) = self.package().cloned()
                    && package.approval.permitted()
                    && package.decided()
                {
                    self.stage = Session::start(package, Start::Open, &mut self.last_worker, deliver);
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

    pub fn fixture_view(&self, languages: &Languages) -> serde_json::Value {
        if self.visible
            && let Stage::Install(url) = &self.stage
        {
            let problem = self.problem.as_ref().map(|why| languages.show(&why.clone().into()).text().to_string());
            return serde_json::json!({"repository":url,"problem":problem});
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
pub(crate) use runtime::names as installed;
#[cfg(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64")))]
use runtime::serve;

#[cfg(not(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64"))))]
pub(crate) fn installed() -> Vec<Extension> {
    vec![]
}

#[cfg(not(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64"))))]
fn serve(
    _: &Package,
    _: std::sync::mpsc::Receiver<Work>,
    _: session::Latest,
    _: impl Fn(View) -> bool,
) -> Result<session::Served, Message> {
    Err(crate::language::messages::extensions::not_here())
}

#[cfg(test)]
mod tests;
