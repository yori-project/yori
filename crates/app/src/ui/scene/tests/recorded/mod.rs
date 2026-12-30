//! T5x.3 baseline for Yori’s own layout. Set TZ=UTC and YORI_RECORDED to an empty
//! scratch folder and run the ignored tests before changing the renderer.
//! The first run reports missing frames and records them. Further runs
//! compare the ordered scene, hits and terminal resizes against those files.
//!
//! What a recording depends on is held fixed: the time zone, ids, the
//! bundled fonts, and agents that aren't working (a spinner turns with the
//! clock). [`app`] is the one part that calls the app's own arranging and
//! input code, and so the only part that follows it as it moves.

mod app;
mod cases;
mod fixture;
mod kept;
mod pieces;
mod resizes;
mod scenes;
mod times;
