//! The window as it was drawn and as it answered input before its
//! arrangement became a tree of blocks (docs/designs/window-blocks.md,
//! "Tests"): recorded once and compared from then on, so a difference is
//! the arranging code's. Here only while that change is being made.
//!
//! What a recording depends on is held fixed: the time zone, ids, the
//! bundled fonts, and agents that aren't working (a spinner turns with the
//! clock). [`app`] is the one part that calls the app's own arranging and
//! input code, and so the only part that follows it as it moves.

mod app;
mod cases;
mod fixture;
mod input;
mod kept;
mod resizes;
mod scenes;
mod times;
