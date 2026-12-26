pub(crate) fn following(position: usize, start: usize, extent: usize, margin: usize) -> usize {
    let extent = extent.max(margin).max(1);
    if position < start {
        position.saturating_sub(margin)
    } else if position >= start + extent {
        position + margin.max(1) - extent
    } else {
        start
    }
}
