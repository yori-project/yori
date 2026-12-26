//! `yori-app`: Yori's desktop app. One window: this machine's
//! sidebar, a thin tab strip and rounded panes, each pane a terminal the
//! daemon owns, reached only through `yori-client`.
//!
//! Two layers: [`model`] decides what the window shows and what each
//! command does, with no winit or wgpu, so it is unit tested without a
//! window; [`ui`] is our own small UI layer on winit and wgpu (D21) that
//! draws the model and turns the OS's events into its commands. Around
//! them: [`bridge`], the thread that talks to the client crate, and
//! [`automation`], the socket tests and agents drive the app through.
//! [`install`] is what `just install` uses to install it. It owns no terminal:
//! quitting leaves every terminal running, and it never stops, signals or
//! restarts a daemon or a holder.

#![warn(missing_docs)]
// `state`'s pane object is one `json!` literal, deeper than the default allows.
#![recursion_limit = "256"]

pub mod automation;
pub mod bridge;
pub mod config;
mod https;
pub mod install;
pub mod language;
mod leaving;
pub mod library_warnings;
pub mod model;
mod panel;
pub mod paths;
mod region_font;
pub mod ui;
mod usage;

/// Run the private Mac panel supervisor before any desktop initialization.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub fn panel_supervisor() -> Option<i32> {
    panel::runtime::mac::supervisor::entry()
}
