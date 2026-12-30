//! The active box travels with a Look, while the personal theme and pictures
//! belong to the whole window.
use super::{Backgrounds, Dressed};
use crate::model::blocks::NodeId;
use crate::ui::scene::Look;

#[derive(Clone, Copy)]
pub(in crate::ui) struct AtNode<'a> {
    pub window: &'a Dressed,
    pub backgrounds: &'a Backgrounds,
    pub over_background: bool,
    pub root: bool,
}

impl Dressed {
    pub(in crate::ui) fn root(&self) -> AtNode<'_> {
        AtNode {
            window: self,
            backgrounds: &self.backgrounds,
            over_background: self.backgrounds.root.is_some(),
            root: true,
        }
    }

    pub(super) fn boxes(&self) -> impl Iterator<Item = &Backgrounds> {
        self.nodes.values().map(|n| &n.backgrounds)
    }
}

impl Look<'_> {
    pub(in crate::ui) fn in_node(&self, id: &NodeId) -> Scoped<'_> {
        let mut look = self.for_region(self.theme);
        if let Some(at) = self.dressed
            && let Some(node) = at.window.nodes.get(id)
        {
            look.theme = &node.theme;
            look.dressed = Some(AtNode {
                window: at.window,
                backgrounds: &node.backgrounds,
                over_background: node.over_background,
                root: at.window.root_id.as_ref() == Some(id),
            });
        }
        look.scope(self.dressed.and_then(|at| at.window.set(id)))
    }
}

/// Restores the previous selection. Windows own the sets until release_fonts runs.
pub(in crate::ui) struct Scoped<'a> {
    look: Look<'a>,
    _restore: Option<crate::ui::text::Guard>,
}
impl<'a> std::ops::Deref for Scoped<'a> {
    type Target = Look<'a>;
    fn deref(&self) -> &Self::Target {
        &self.look
    }
}
impl std::ops::DerefMut for Scoped<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.look
    }
}

impl Dressed {
    pub(in crate::ui) fn set(&self, id: &NodeId) -> Option<crate::ui::text::Set> {
        self.sizes.get(id)?.font
    }
    pub(in crate::ui) fn root_set(&self) -> Option<crate::ui::text::Set> {
        self.set(self.root_id.as_ref()?)
    }
}

impl<'a> Look<'a> {
    pub(super) fn scope(mut self, set: Option<crate::ui::text::Set>) -> Scoped<'a> {
        let active = self.dressed.and_then(|d| d.window.active.as_ref());
        let _restore = active.map(|(active, _)| active.enter(set.map_or(0, |s| s.id)));
        if let Some(set) = set.or_else(|| active.map(|(_, personal)| *personal)) {
            self.cell = set.cell;
            self.mono_size = set.size;
        }
        Scoped { look: self, _restore }
    }
}

impl Dressed {
    pub(super) fn moving_layers(
        &self,
        animated: impl Fn(&crate::model::look::Source) -> bool,
    ) -> (Vec<&crate::model::look::Picture>, Option<crate::language::Said>) {
        use crate::model::look::{Paint, Plays};
        use crate::ui::look_assets::animation::LIMIT;
        let mut pictures = std::collections::BTreeMap::new();
        for layer in self.boxes().flat_map(Backgrounds::layers) {
            if let Paint::Image(p) = layer
                && p.plays != Plays::Never
                && animated(&p.source)
            {
                pictures.insert(p.position, p);
            }
        }
        let notice = (pictures.len() > LIMIT).then(|| crate::language::messages::layouts::animation_limit().into());
        (pictures.into_values().take(LIMIT).collect(), notice)
    }
}
