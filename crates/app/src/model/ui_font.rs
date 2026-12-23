//! The interface's font (the setting `ui_font`): one of the families
//! bundled with the app (THIRD_PARTY_NOTICES.md). Terminals have their
//! own font, `terminal_font`.

use crate::language::{Said, Theirs, messages};

/// A bundled interface font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UiFont {
    /// Manrope, the default.
    #[default]
    Manrope,
    /// IBM Plex Sans, the interface's font before Manrope.
    IbmPlexSans,
}

impl UiFont {
    /// Every one, in the settings tab's order.
    pub const ALL: [UiFont; 2] = [UiFont::Manrope, UiFont::IbmPlexSans];

    /// As `settings.toml` says it.
    pub fn id(self) -> &'static str {
        match self {
            UiFont::Manrope => "manrope",
            UiFont::IbmPlexSans => "ibm-plex-sans",
        }
    }

    /// Its family's name, as the settings tab shows it.
    pub fn name(self) -> &'static str {
        match self {
            UiFont::Manrope => "Manrope",
            UiFont::IbmPlexSans => "IBM Plex Sans",
        }
    }

    /// The one `settings.toml` names.
    pub fn parse(text: &str) -> Option<UiFont> {
        UiFont::ALL.into_iter().find(|f| f.id() == text)
    }

    /// `settings.toml`'s `ui_font`, or what's wrong with it.
    pub fn from_setting(text: Option<&str>) -> Result<UiFont, Said> {
        text.and_then(UiFont::parse).ok_or_else(|| {
            let word = |font: UiFont| Theirs::code(format!("\"{}\"", font.id()));
            messages::config::one_of(Theirs::code("ui_font"), word(UiFont::Manrope), word(UiFont::IbmPlexSans)).into()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_parses_from_its_own_id_and_nothing_else_does() {
        for font in UiFont::ALL {
            assert_eq!(UiFont::parse(font.id()), Some(font));
        }
        assert_eq!(UiFont::parse("Manrope"), None, "the id, not the name");
        assert_eq!(UiFont::default(), UiFont::Manrope);
    }
}
