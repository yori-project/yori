//! Catalogue navigation belongs to the visible Extensions section.
use super::*;
use crate::language::{Message, Said, Theirs, messages::extensions as says};
use crate::model::icon::Icon;
#[derive(Default)]
pub(crate) struct Browser {
    pub open: bool,
    pub was_visible: bool,
    pub catalog: Catalog,
    pub query: String,
    pub tab: Tab,
    pub page: usize,
    pub detail: Option<usize>,
    /// The screenshot shown large, over the window.
    pub image: Option<usize>,
    pub report: Option<Category>,
    pub confirm: Option<Intent>,
    pub focus: Option<Hit>,
    pub loading: Option<Arc<()>>,
    /// The repository of an installed extension to open once the list is in.
    pub wanted: Option<String>,
}
#[derive(Default)]
pub(crate) struct Catalog {
    pub available: bool,
    pub listed: Vec<Entry>,
    pub installed: Vec<Entry>,
    /// What the person should know about the catalogue; `None` when it is current.
    pub status: Option<Message>,
}
pub(crate) struct Entry {
    pub package: Arc<Package>,
    pub listing: Option<Arc<Listing>>,
}
pub(crate) struct Listing {
    pub official: bool,
    pub publisher: String,
    pub description: String,
    pub readme: String,
    pub notes: String,
    pub images: Vec<Icon>,
}
impl Entry {
    pub fn provenance(&self) -> Message {
        match &self.listing {
            Some(l) if l.official => says::official(),
            Some(_) => says::community(),
            None => says::direct_url(),
        }
    }
    pub fn publisher(&self) -> Said {
        match &self.listing {
            Some(listing) => Theirs::name(&listing.publisher).into(),
            None if self.package.portable() => says::no_publisher().into(),
            None => Theirs::name(&self.package.team).into(),
        }
    }
    pub fn description(&self) -> Said {
        self.listing.as_ref().map_or_else(|| says::from_github().into(), |l| Theirs::typed(&l.description).into())
    }
    fn matches(&self, query: &str) -> bool {
        let listed = self.listing.as_ref().map(|l| [&l.publisher, &l.description]);
        [&self.package.name, &self.package.repository, &self.package.team]
            .into_iter()
            .chain(listed.into_iter().flatten())
            .any(|s| s.to_lowercase().contains(query))
    }
}
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub enum Tab {
    #[default]
    Discover,
    Installed,
    Updates,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Intent {
    Url,
    Review,
    Latest,
    Remove,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Category {
    Bug,
    Listing,
    Security,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nav {
    Refresh,
    Tab(Tab),
    Search,
    Clear,
    Details(usize),
    Back,
    Page(usize),
    /// Show a screenshot large, or put it away.
    Image(Option<usize>),
    Report(Category),
    Browser,
    Begin(Intent),
    Proceed,
}
impl Browser {
    pub fn rows(&self) -> impl Iterator<Item = &Entry> {
        let shelf = &self.catalog;
        let items = if self.tab == Tab::Installed { &shelf.installed } else { &shelf.listed };
        let q = self.query.trim().to_lowercase();
        items.iter().filter(move |row| row.matches(&q) && (self.tab != Tab::Updates || self.update(row)))
    }
    pub fn update(&self, row: &Entry) -> bool {
        self.catalog
            .installed
            .iter()
            .any(|old| row.package.replaces(&old.package) || row.package.moves_from(&old.package))
    }
    pub fn selected(&self) -> Option<&Entry> {
        self.rows().nth(self.detail?)
    }
    /// The extension whose page is open, not its report form or a question over it.
    pub fn reading(&self) -> Option<&Entry> {
        self.selected().filter(|_| self.report.is_none() && self.confirm.is_none())
    }
    /// The screenshot shown large, and all there are.
    pub fn enlarged(&self) -> Option<(usize, &[Icon])> {
        let images = &self.reading()?.listing.as_ref()?.images;
        let index = self.image.filter(|&i| self.open && i < images.len())?;
        Some((index, images))
    }
    pub fn target(&self) -> Option<String> {
        let entry = self.selected()?;
        let p = &entry.package;
        let category = match self.report? {
            Category::Security => {
                return Some("https://github.com/yori-project/plugins/security/advisories/new".into());
            }
            Category::Bug => "Bug",
            Category::Listing => "Listing",
        };
        let mut url = url::Url::parse("https://github.com/yori-project/plugins/issues/new").ok()?;
        let title = format!("[{category}] {} {}", p.name, p.version);
        let body = format!(
            "Extension: {}\nRepository: {}\nVersion: {}\nCategory: {category}\n\nDescription\nDescribe the problem here. Omit private information.",
            p.name, p.repository, p.version
        );
        url.query_pairs_mut().append_pair("title", &title).append_pair("body", &body);
        Some(url.into())
    }
    pub(super) fn reset(&mut self) {
        self.page = 0;
        self.detail = None;
        self.image = None;
        self.report = None;
        self.confirm = None;
        self.focus = None;
    }
    /// Go to the page of the installed extension asked for by name; whether
    /// its release can be reviewed there.
    pub(super) fn find_wanted(&mut self) -> bool {
        let Some(repository) = self.wanted.take() else { return false };
        self.tab = Tab::Installed;
        self.query.clear();
        let found = self.rows().position(|row| row.package.repository == repository);
        self.detail = found;
        self.selected().is_some_and(|row| row.package.approval.permitted())
    }
}
impl Panel {
    pub(super) fn navigate(&mut self, nav: Nav, deliver: impl Fn(Delivery) -> bool + Send + 'static) {
        self.browser.focus = None;
        self.transfer = None;
        self.drag = None;
        self.access = false;
        self.select(Some(Field::Surface));
        match nav {
            Nav::Refresh => self.refresh(deliver),
            Nav::Back => self.browser_back(),
            Nav::Begin(intent) => self.begin(intent, deliver),
            Nav::Proceed => {
                if let Some(intent) = self.browser.confirm {
                    self.begin(intent, deliver)
                }
            }
            Nav::Search | Nav::Clear => {
                if nav == Nav::Clear {
                    self.browser.query.clear();
                }
                self.browser.page = 0;
                self.select(Some(Field::Search));
            }
            other => self.browse_page(other),
        }
    }
    fn browse_page(&mut self, nav: Nav) {
        let b = &mut self.browser;
        match nav {
            Nav::Tab(tab) => {
                b.reset();
                b.tab = tab
            }
            Nav::Details(i) => {
                b.detail = Some(i);
                b.image = None;
            }
            Nav::Page(i) => b.page = i,
            Nav::Image(shown) => {
                // Its thumbnail has the keys once it is put away.
                b.focus = b.image.filter(|_| shown.is_none()).map(|i| Hit::Browse(Nav::Image(Some(i))));
                b.image = shown;
            }
            Nav::Report(category) => b.report = Some(category),
            _ => {}
        }
    }
    fn browser_back(&mut self) {
        if self.browser.confirm.take().is_some() {
            return;
        }
        if self.removing {
            self.keep();
        } else if self.undecided() {
            self.clear();
        } else if self.setting_up() || (self.browser.report.take().is_none() && self.browser.detail.take().is_none()) {
            self.exit_browser();
        }
    }
    /// Set up as far as a person's decision, with no worker busy on it.
    fn undecided(&self) -> bool {
        self.setting_up() && !matches!(self.stage, Stage::Pending(_))
    }
    /// An unfinished review ends here. What is already opening goes on, and
    /// comes up beside the panes.
    pub(crate) fn exit_browser(&mut self) {
        self.generation += 1;
        if self.undecided() {
            self.clear();
        }
        self.browser.open = false;
        self.browser.loading = None;
        self.browser.wanted = None;
        self.browser.reset();
        self.browser.query.clear();
        self.select(None);
        self.visible = self.browser.was_visible && self.running();
    }
    /// Ask for an installed extension by name: its review replaces any
    /// other that is unfinished.
    pub(crate) fn want(&mut self, repository: &str) {
        if self.undecided() {
            self.clear();
        }
        self.browser.wanted = Some(repository.to_owned());
    }
    fn refresh(&mut self, deliver: impl Fn(Delivery) -> bool + Send + 'static) {
        if self.browser.loading.is_some() {
            return;
        }
        self.browser.reset();
        let id = Arc::new(());
        self.browser.loading = Some(id.clone());
        if std::thread::Builder::new()
            .name("extensions".into())
            .spawn(move || {
                let result = browse().map(|c| Response::Catalog(Box::new(c)));
                deliver(Delivery { instance: id, result });
            })
            .is_err()
        {
            self.browser.loading = None;
            self.browser.wanted = None;
            self.browser.catalog = Catalog { status: Some(says::not_started()), ..Default::default() };
        }
    }
    fn begin(&mut self, intent: Intent, deliver: impl Fn(Delivery) -> bool + Send + 'static) {
        if matches!(self.stage, Stage::Pending(_) | Stage::Checking(_)) {
            return;
        }
        if (matches!(self.stage, Stage::Ready(..)) || self.recovery.is_some()) && self.browser.confirm != Some(intent) {
            self.browser.confirm = Some(intent);
            return;
        }
        let choice = self.browser.selected().map(|e| e.package.clone());
        self.browser.confirm = None;
        self.clear();
        if intent == Intent::Url {
            self.stage = Stage::Install(String::new());
            self.select(Some(Field::Repository));
            return;
        }
        let Some(p) = choice else { return };
        self.repository = p.repository.clone();
        if intent == Intent::Remove {
            self.package = Some(p);
            self.stage = Stage::RemoveInstalled;
            self.removing = true;
            return;
        }
        self.review_task(deliver, move |url| {
            inspect_choice(url, if intent == Intent::Latest { None } else { Some(&p) })
                .map(|p| Response::Review(Arc::new(p)))
        });
    }
}
#[cfg(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64")))]
use super::runtime::{browse, inspect_choice};
#[cfg(not(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64"))))]
fn browse() -> Result<Catalog, Message> {
    Err(says::not_here())
}
#[cfg(not(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64"))))]
fn inspect_choice(_: &str, _: Option<&Package>) -> Result<Package, Message> {
    Err(says::not_here())
}

#[test]
fn leaving_settings_discards_search_and_late_catalogue_replies() {
    let mut panel = Panel::default();
    panel.run_sample();
    let instance = Arc::new(());
    panel.browser.open = true;
    panel.browser.was_visible = true;
    panel.browser.loading = Some(instance.clone());
    panel.select(Some(Field::Search));
    panel.edit("sample");
    assert_eq!(panel.browser.query, "sample");
    panel.exit_browser();
    let generation = panel.generation;
    panel.receive(Delivery { instance, result: Err(says::stopped()) });
    assert_eq!(panel.generation, generation);
    assert!(panel.browser.query.is_empty());
    assert!(panel.side_visible());
    assert!(!panel.focused());
}
