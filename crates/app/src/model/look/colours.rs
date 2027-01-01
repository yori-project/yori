//! A colour can name the theme's final value, with a share of its opacity.
pub(crate) mod assign;
use crate::model::highlight::Role;
use crate::model::theme::{Rgba, Theme};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Colour {
    pub value: ColorRef,
    pub opacity: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ColorRef {
    Fixed(Rgba),
    Named(String),
}

impl Colour {
    pub fn resolve(&self, theme: &mut Theme) -> Rgba {
        let value = match &self.value {
            ColorRef::Fixed(c) => *c,
            ColorRef::Named(name) => named(theme, name).expect("only a known colour is kept"),
        };
        value.with_alpha(self.opacity)
    }
}

/// The same slots used by the theme reader. Region colours fall back to the UI.
pub(crate) fn named(theme: &mut Theme, name: &str) -> Option<Rgba> {
    let (table, key) = name.rsplit_once('.')?;
    match table {
        "ui" => theme.ui.slot(key).copied(),
        "look" => theme.look.slot(key).copied(),
        "syntax" => Role::ALL.iter().position(|role| role.key() == key).map(|i| theme.syntax[i]),
        "chrome" if key == "desk" => Some(theme.chrome.as_ref().map_or(theme.ui.window, |c| c.desk)),
        "chrome.sidebar" | "chrome.strip" => {
            let ui = *theme.ui.slot(key)?;
            let region = theme.chrome.as_ref().map(|c| if table == "chrome.sidebar" { &c.sidebar } else { &c.strip });
            Some(region.and_then(|values| values.iter().find(|(k, _)| k == key)).map_or(ui, |(_, c)| *c))
        }
        _ => None,
    }
}
