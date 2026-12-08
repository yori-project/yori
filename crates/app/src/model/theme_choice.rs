//! Which theme the settings name (`theme`): Yori's own, the person's
//! file, or the OS's dark or light.

/// Which theme to use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeChoice {
    /// Yori Dark.
    Dark,
    /// Yori Light.
    Light,
    /// Follow the system's dark or light setting.
    System,
    /// A theme file in the config folder's `themes/`, by file stem.
    Named(String),
}

impl ThemeChoice {
    /// As `settings.toml` and `theme.switch` say it.
    pub fn id(&self) -> String {
        match self {
            ThemeChoice::Dark => "dark".into(),
            ThemeChoice::Light => "light".into(),
            ThemeChoice::System => "system".into(),
            ThemeChoice::Named(name) => name.clone(),
        }
    }

    /// From `dark`, `light`, `system` or a theme's file name; never a
    /// name that reaches outside the themes folder.
    pub fn parse(text: &str) -> Option<ThemeChoice> {
        Some(match text {
            "dark" => ThemeChoice::Dark,
            "light" => ThemeChoice::Light,
            "system" => ThemeChoice::System,
            name if !name.is_empty()
                && name.len() <= 64
                && !name.contains(['/', '\\', '\0'])
                && !name.starts_with('.') =>
            {
                ThemeChoice::Named(name.to_string())
            }
            _ => return None,
        })
    }
}
