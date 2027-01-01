//! A layout's request for the native window.
use serde::Serialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct WindowRequest {
    pub kind: WindowKind,
    pub fallback: IfNoBlur,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub(crate) struct WindowKind {
    pub behind: Behind,
    #[serde(rename = "title-bar")]
    pub bar: Bar,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Behind {
    #[default]
    Solid,
    SeeThrough,
    Blur,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Bar {
    #[default]
    Shown,
    Hidden,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum IfNoBlur {
    #[default]
    SeeThrough,
    Solid,
}

pub(super) const BEHIND: [(&str, Behind); 2] = [("see-through", Behind::SeeThrough), ("blur", Behind::Blur)];
pub(super) const FALLBACK: [(&str, IfNoBlur); 2] = [("see-through", IfNoBlur::SeeThrough), ("solid", IfNoBlur::Solid)];
pub(super) const BAR: [(&str, Bar); 2] = [("hidden", Bar::Hidden), ("shown", Bar::Shown)];
