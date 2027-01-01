//! Text is measured while building, but shaped again on GPU submission.
//! Bind the active role at the point the label joins the scene.
use super::Item;
use crate::ui::text::Active;
use std::ops::{Deref, DerefMut};

#[derive(Debug, Clone, Default)]
pub struct Items {
    pub(super) active: Option<Active>,
    pub(super) list: Vec<Item>,
}

impl Items {
    pub fn insert(&mut self, index: usize, item: Item) {
        self.list.insert(index, item)
    }
    pub fn push(&mut self, mut item: Item) {
        if let Item::Text { face, .. } = &mut item
            && let Some(active) = &self.active
            && active.id() != 0
        {
            *face = face.bound(active.id())
        }
        self.list.push(item)
    }
}
impl Deref for Items {
    type Target = Vec<Item>;
    fn deref(&self) -> &Self::Target {
        &self.list
    }
}
impl DerefMut for Items {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.list
    }
}
impl<'a> IntoIterator for &'a Items {
    type Item = &'a Item;
    type IntoIter = std::slice::Iter<'a, Item>;
    fn into_iter(self) -> Self::IntoIter {
        self.list.iter()
    }
}
impl<'a> IntoIterator for &'a mut Items {
    type Item = &'a mut Item;
    type IntoIter = std::slice::IterMut<'a, Item>;
    fn into_iter(self) -> Self::IntoIter {
        self.list.iter_mut()
    }
}
impl From<Vec<Item>> for Items {
    fn from(list: Vec<Item>) -> Self {
        Self { active: None, list }
    }
}
