//! Which theme the settings choose: Yori's own, the person's, or the
//! OS's dark or light.

use crate::config::UserTheme;
use crate::language::messages::{config, settings};
use crate::language::{Said, Theirs};
use crate::model::theme::Theme;
use crate::model::theme_choice::ThemeChoice;

/// The theme `choice` names: Yori's own, the person's, or the OS's dark or
/// light (dark when it doesn't say); with what's wrong in it.
pub(super) fn resolve(choice: &ThemeChoice, system_dark: Option<bool>, theirs: &[UserTheme]) -> (Theme, Vec<Said>) {
    match choice {
        ThemeChoice::Dark => (Theme::dark(), Vec::new()),
        ThemeChoice::Light => (Theme::light(), Vec::new()),
        ThemeChoice::System if system_dark == Some(false) => (Theme::light(), Vec::new()),
        ThemeChoice::System => (Theme::dark(), Vec::new()),
        ThemeChoice::Named(name) => match theirs.iter().find(|t| &t.id == name) {
            Some(t) => (t.theme.clone(), {
                let file = format!("themes/{name}.toml");
                t.problems.iter().map(|p| p.clone().of(&file)).collect()
            }),
            None => (
                Theme::dark(),
                vec![
                    config::of_file(Theirs::path("settings.toml"), settings::no_theme_file(Theirs::code(name))).into(),
                ],
            ),
        },
    }
}
