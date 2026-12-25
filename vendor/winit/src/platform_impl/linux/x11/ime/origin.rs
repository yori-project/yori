use std::sync::Arc;

#[derive(Clone)]
pub(super) struct ContextOrigin(Arc<()>);

impl ContextOrigin {
    pub(super) fn new() -> Self {
        Self(Arc::new(()))
    }

    pub(super) fn same_context(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
