//! Font sources are indivisible. The numeric choices inherit independently.
use crate::model::ui_font::UiFont;

/// The terminal family Yori uses by default.
pub const BUNDLED_MONO: &str = "JetBrains Mono";
pub(crate) enum Shipped {
    Mono,
    Scene,
    Interface(UiFont),
}

impl Shipped {
    pub(crate) fn named(name: &str) -> Option<Self> {
        if name.eq_ignore_ascii_case(BUNDLED_MONO) {
            return Some(Self::Mono);
        }
        if name.eq_ignore_ascii_case("IBM Plex Mono") {
            return Some(Self::Scene);
        }
        UiFont::ALL.into_iter().find(|f| name.eq_ignore_ascii_case(f.name())).map(Self::Interface)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Source {
    Family(String),
    File { regular: String, styles: [Option<String>; 3] },
}

#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) struct Font {
    pub source: Option<Source>,
    pub size: Option<f32>,
    pub weight: Option<u16>,
    pub line_height: Option<f32>,
    pub cell_width: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) struct Faces {
    pub terminal: Font,
    pub ui: Font,
    pub heading: Font,
}

impl Faces {
    pub fn inherit(&mut self, parent: &Self) {
        self.terminal.inherit(&parent.terminal);
        self.ui.inherit(&parent.ui);
        self.heading.inherit(&parent.heading);
    }
}

impl Font {
    fn inherit(&mut self, parent: &Self) {
        if self.source.is_none() {
            self.source.clone_from(&parent.source);
        }
        self.size = self.size.or(parent.size);
        self.weight = self.weight.or(parent.weight);
        self.line_height = self.line_height.or(parent.line_height);
        self.cell_width = self.cell_width.or(parent.cell_width);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Role {
    Terminal,
    Ui,
    Heading,
}

impl Role {
    #[cfg(test)]
    pub const ALL: [Self; 3] = [Self::Terminal, Self::Ui, Self::Heading];

    pub fn name(self) -> &'static str {
        match self {
            Self::Terminal => "terminal-font",
            Self::Ui => "ui-font",
            Self::Heading => "heading-font",
        }
    }

    pub fn sizes(self) -> (i32, i32) {
        match self {
            Self::Terminal => (6, 72),
            Self::Ui => (9, 24),
            Self::Heading => (9, 72),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Set {
    pub id: u64,
    pub cell: (f32, f32),
    pub size: f32,
}
