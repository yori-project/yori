//! A language put to use, once this system has a font it can be read in:
//! looked for off the window's thread, offered as a download, fetched and
//! kept. Its own module as the window's side of a language's font.

use super::App;
use super::event_loop::send;
use super::text::{Fonts, Installed};
use super::user_event::UserEvent;
use crate::language::{FontRegion, Languages, Message, Said, Tag, Theirs, messages};
use crate::model::workspace::{Attempt, LanguageFontStep as Step, Workspace};
use crate::region_font::{self, Offered};
use std::path::Path;
use std::sync::Arc;

/// What an attempt at finding or fetching a font has to say.
pub enum Heard {
    /// The fonts in use have one made for the language's region.
    Ready,
    /// The installed fonts, read: one of them, or the one kept, is.
    Found(Installed),
    /// None is.
    Missing,
    /// This much of the download has come, of a hundred.
    Downloaded(u64),
    /// It failed.
    Failed(Message),
}

/// The fonts, `installed` and the one kept, if one of them can write the
/// language `offered` is for.
fn found(installed: Installed, languages: &Languages, offered: &Offered, app_home: &Path) -> Option<Installed> {
    let region = languages.font_region();
    let installed = considered(installed, region, offered);
    if installed.writes(region) {
        return Some(installed);
    }
    region_font::kept(app_home, offered).map(|font| installed.and(font))
}

/// `installed` without what `offered` is to stand alone against.
fn considered(installed: Installed, region: FontRegion, offered: &Offered) -> Installed {
    if offered.alone { installed.without(region) } else { installed }
}

/// Start in `languages`, or in English while it waits for a font. Before the
/// first frame, so the app never shows English first when there is one.
pub(super) fn start_in(languages: Arc<Languages>, w: &mut Workspace, fonts: &mut Fonts, app_home: &Path) {
    match lacks(&languages, fonts, app_home) {
        None => w.languages = languages,
        Some(offered) => {
            w.languages = Arc::new(languages.instead(&Tag::english()));
            w.language_font.wait(languages, asking(&offered, None));
        }
    }
}

/// `languages`, or English where no font here can write them.
pub(super) fn readable(languages: Arc<Languages>, fonts: &mut Fonts, app_home: &Path) -> Arc<Languages> {
    match lacks(&languages, fonts, app_home) {
        None => languages,
        Some(_) => Arc::new(languages.instead(&Tag::english())),
    }
}

/// The font to offer for `languages`, if there is none here to write them:
/// one that is kept already is put to use in `fonts`.
fn lacks(languages: &Languages, fonts: &mut Fonts, app_home: &Path) -> Option<Offered> {
    let offered = region_font::offered(languages.font_region())?;
    match found(Installed::of(fonts), languages, &offered, app_home) {
        Some(installed) => {
            fonts.use_installed(installed);
            None
        }
        None => Some(offered),
    }
}

fn asking(offered: &Offered, failed: Option<Said>) -> Step {
    Step::Asking { font: offered.family, bytes: offered.bytes, failed }
}

impl App {
    /// Use `languages`, the ones the config folder now says: at once, or
    /// when there is a font to read them in.
    pub(super) fn use_languages(&mut self, languages: Arc<Languages>) {
        let region = languages.font_region();
        let offered = region_font::offered(region).filter(|_| region != self.workspace.languages.font_region());
        let Some(offered) = offered else {
            self.workspace.language_font.done();
            self.workspace.languages = languages;
            return;
        };
        self.workspace.languages = Arc::new(languages.instead(self.workspace.languages.chosen()));
        if self.workspace.language_font.still(&languages) {
            return;
        }
        let attempt = self.workspace.language_font.wait(languages.clone(), Step::Looking);
        let app_home = self.paths.app_home.clone();
        let in_use = Installed::of(&self.fonts);
        self.attempt(attempt, move |_| {
            // Kept as they are: a font read again would be held twice.
            if considered(in_use, region, &offered).writes(region) {
                return Heard::Ready;
            }
            found(Installed::read(), &languages, &offered, &app_home).map_or(Heard::Missing, Heard::Found)
        });
    }

    /// Ask about the download when it is time to, and do what was answered.
    pub(super) fn language_font_turn(&mut self) {
        self.workspace.ask_for_language_font();
        match self.workspace.language_font.step() {
            Some(Step::Accepted) => self.download_language_font(),
            Some(Step::Declined) => {
                self.workspace.language_font.done();
                let in_use = self.workspace.languages.chosen().to_string();
                if let Err(why) = self.save_setting("language", toml::Value::String(in_use)) {
                    self.workspace.say(messages::settings::not_saved(why));
                }
            }
            _ => {}
        }
    }

    fn download_language_font(&mut self) {
        let Some(region) = self.workspace.language_font.languages().map(|languages| languages.font_region()) else {
            return;
        };
        let Some(offered) = region_font::offered(region) else { return };
        let attempt = self.workspace.language_font.go_to(Step::Downloading { font: offered.family, percent: 0 });
        self.workspace.version += 1;
        self.redraw_all();
        let app_home = self.paths.app_home.clone();
        self.attempt(attempt, move |tell| match download(&offered, &app_home, tell) {
            Ok(font) => Heard::Found(considered(Installed::read(), region, &offered).and(font)),
            Err(why) => Heard::Failed(why),
        });
    }

    /// The font on offer for the language that waits.
    fn offered_font(&self) -> Option<Offered> {
        region_font::offered(self.workspace.language_font.languages()?.font_region())
    }

    /// Do `work` on a thread of its own, which may tell how it goes and
    /// whether to go on, and hear what it ends with.
    fn attempt(&mut self, attempt: Attempt, work: impl FnOnce(&dyn Fn(Heard) -> bool) -> Heard + Send + 'static) {
        let proxy = self.proxy.clone();
        let telling = attempt.clone();
        let tell = move |heard| {
            send(&proxy, UserEvent::LanguageFont(telling.clone(), heard));
            telling.is_current()
        };
        let spawned = std::thread::Builder::new().name("yori-app-language-font".into()).spawn(move || {
            let last = work(&tell);
            tell(last);
        });
        if spawned.is_err() {
            self.heard_language_font(&attempt, Heard::Failed(messages::extensions::not_downloaded()));
        }
    }

    /// What an attempt said, unless another has begun since.
    pub(super) fn heard_language_font(&mut self, attempt: &Attempt, heard: Heard) {
        if !attempt.is_current() {
            return;
        }
        match heard {
            Heard::Ready => self.use_waiting_languages(),
            Heard::Found(installed) => {
                self.fonts.use_installed(installed);
                self.use_waiting_languages();
            }
            Heard::Missing => self.ask_for_a_download(None),
            Heard::Downloaded(percent) => self.workspace.language_font.downloaded(percent),
            Heard::Failed(why) => self.ask_for_a_download(Some(why.into())),
        }
        self.workspace.version += 1;
        self.workspace.refresh_jump();
        self.measure();
        self.rebuild();
        self.redraw_all();
    }

    fn use_waiting_languages(&mut self) {
        if let Some(languages) = self.workspace.language_font.done() {
            self.workspace.languages = languages;
        }
    }

    fn ask_for_a_download(&mut self, failed: Option<Said>) {
        if let Some(offered) = self.offered_font() {
            self.workspace.language_font.go_to(asking(&offered, failed));
        }
    }
}

/// Fetch the font and keep it, telling each hundredth that comes.
fn download(offered: &Offered, app_home: &Path, tell: &dyn Fn(Heard) -> bool) -> Result<Vec<u8>, Message> {
    let mut told = 0;
    let font = region_font::fetch(offered, |so_far| {
        let percent = so_far * 100 / offered.bytes;
        let more = percent > told;
        told = percent;
        !more || tell(Heard::Downloaded(percent))
    })?;
    region_font::keep(app_home, offered, &font).map_err(|why| messages::settings::font_not_kept(Theirs::error(why)))?;
    Ok(font)
}
