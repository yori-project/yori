//! Themes: a TOML file of the UI's colours, the pane
//! metrics, and the default look of terminals. Two ship: Yori Dark
//! (`themes/yori-dark.toml`) and Yori Light
//! (`themes/yori-light.toml`). A user's theme in the config
//! folder's `themes/` sets any of Yori Dark's values and takes the rest
//! from it. A theme changes the window and each pane's default look;
//! colours a program set itself stay (`yori-vt`).

use super::Problem;
use super::chrome::Chrome;
use super::member_colour::MemberColour;

mod apply;
pub(crate) const MAX_SIZE: f32 = 10_000.;
pub(crate) const SIZES: [&str; 7] =
    ["pane.radius", "pane.gap", "pane.padding_x", "pane.padding_y", "pane.bar_height", "chrome.inset", "chrome.radius"];
mod look;
mod rgba;
mod ui_colours;

pub use look::Look;
pub use rgba::Rgba;
pub use ui_colours::{UI_KEYS, UiColours};

/// A pane's metrics, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaneMetrics {
    /// Corner radius.
    pub radius: f32,
    /// Space between panes.
    pub gap: f32,
    /// Terminal padding, top and bottom.
    pub padding_y: f32,
    /// Terminal padding, left and right.
    pub padding_x: f32,
    /// Pane bar height.
    pub bar_height: f32,
}

/// A theme.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    /// Its name, as settings show it.
    pub name: String,
    /// The UI's colours.
    pub ui: UiColours,
    /// Pane metrics.
    pub pane: PaneMetrics,
    /// Terminals' default look.
    pub look: Look,
    /// The file viewer's colour for each highlighted role ("our own colour
    /// roles in the theme files"), by `Role::ALL`'s order.
    pub syntax: [Rgba; 13],
    /// The member colours: each person's is the entry their
    /// fingerprint picks (`model::presence`).
    pub members: [MemberColour; super::presence::COLOURS],
    /// Floating chrome, when the theme asks for it (`[chrome]`).
    pub chrome: Option<Chrome>,
}

impl Theme {
    /// The viewer's colour for `role`.
    pub fn syntax_colour(&self, role: super::highlight::Role) -> Rgba {
        let i = super::highlight::Role::ALL.iter().position(|r| *r == role).unwrap_or(0);
        self.syntax[i]
    }
}

const DARK: &str = include_str!("../../themes/yori-dark.toml");
const LIGHT: &str = include_str!("../../themes/yori-light.toml");

/// Whether a theme's terminals are dark or light: what programs that ask
/// are told (`CSI ? 996 n`, mode 2031).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    /// Light text on dark.
    Dark,
    /// Dark text on light.
    Light,
}

impl Scheme {
    /// As `state` says it.
    pub fn as_str(self) -> &'static str {
        match self {
            Scheme::Dark => "dark",
            Scheme::Light => "light",
        }
    }
}

impl Theme {
    /// Yori Dark, the default.
    pub fn dark() -> Theme {
        let mut theme = Theme::empty();
        // The shipped file is checked by a test; nothing here can fail.
        let _ = theme.apply(DARK);
        theme
    }

    /// Yori Light.
    pub fn light() -> Theme {
        let mut theme = Theme::empty();
        // Checked by a test, like Yori Dark.
        let _ = theme.apply(LIGHT);
        theme
    }

    /// Dark or light: by its terminals' default background.
    pub fn scheme(&self) -> Scheme {
        let Rgba { r, g, b, .. } = self.look.background;
        // Relative luminance, roughly (sRGB weights, no linearising).
        let luma = 0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b);
        if luma < 128.0 { Scheme::Dark } else { Scheme::Light }
    }

    /// For `state`: its name, scheme, UI colours and look.
    pub fn to_json(&self) -> serde_json::Value {
        let ui = &self.ui;
        let l = &self.look;
        serde_json::json!({
            "name": self.name,
            "scheme": self.scheme().as_str(),
            "ui": {
                "window": ui.window.to_hex(),
                "text": ui.text.to_hex(),
                "pane": ui.pane.to_hex(),
                "border": ui.border.to_hex(),
                "accent": ui.accent.to_hex(),
                "selected": ui.selected.to_hex(),
                "dialog": ui.dialog.to_hex(),
            },
            "look": {
                "foreground": l.foreground.to_hex(),
                "background": l.background.to_hex(),
                "cursor": l.cursor.to_hex(),
                "selection": l.selection.to_hex(),
                "palette": l.palette.iter().map(|c| c.to_hex()).collect::<Vec<_>>(),
            },
        })
    }

    fn empty() -> Theme {
        let c = Rgba::default();
        Theme {
            name: String::new(),
            ui: UiColours::filled(c),
            pane: PaneMetrics { radius: 0.0, gap: 0.0, padding_y: 0.0, padding_x: 0.0, bar_height: 0.0 },
            look: Look { foreground: c, background: c, cursor: c, cursor_text: c, selection: c, palette: Vec::new() },
            syntax: [c; 13],
            members: [MemberColour::default(); super::presence::COLOURS],
            chrome: None,
        }
    }

    /// A user's theme file: Yori Dark with what `text` sets, and what
    /// couldn't apply.
    pub fn from_file(text: &str) -> (Theme, Vec<Problem>) {
        let mut theme = Theme::dark();
        let problems = theme.apply(text);
        (theme, problems)
    }
}

#[cfg(test)]
mod tests;
