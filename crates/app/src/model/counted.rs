//! What a test's own thread did of what costs most in a pass over a window,
//! so a pass is held to its cost by counting and never by time.

use std::cell::Cell;

/// How often each was done.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Costs {
    /// A tree arranged.
    pub arranged: usize,
    /// Minimum measured for one subtree on one axis.
    pub measured: usize,
    /// A full layout document parsed.
    pub parsed: usize,
    /// What a tree's nodes ask for gathered.
    pub gathered: usize,
    /// The rows of a list built.
    pub lists_built: usize,
    /// What is over a pane weighed, looking for a piece of it to see.
    pub covers_weighed: usize,
}

thread_local! {
    static COSTS: Cell<Costs> = const { Cell::new(Costs { measured: 0, parsed: 0, arranged: 0, gathered: 0, lists_built: 0, covers_weighed: 0 }) };
}

/// One more of what `add` adds to.
pub fn count(add: fn(&mut Costs) -> &mut usize) {
    let mut costs = COSTS.get();
    *add(&mut costs) += 1;
    COSTS.set(costs);
}

/// What `pass` costs.
pub fn costs_of(pass: impl FnOnce()) -> Costs {
    COSTS.set(Costs::default());
    pass();
    COSTS.get()
}
