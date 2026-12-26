//! Native OS file chooser for `+ Add SVG / PNG…` in Settings → Quick actions
//! (M5v open question 3A). Runs on a background thread so the window never
//! blocks, and falls back to opening `icons/actions/` where Linux has no
//! desktop chooser.

use super::event_loop::send;
use super::user_event::UserEvent;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use winit::event_loop::EventLoopProxy;

/// Open the native file chooser on a background thread and send the picked
/// path (or `None` when cancelled / opened folder) back on `proxy`, tagged with
/// `draft_number` so a late answer never lands on a different draft (M6).
pub(super) fn pick_icon_file(proxy: Arc<Mutex<EventLoopProxy<UserEvent>>>, icons_folder: PathBuf, draft_number: u64) {
    let _ = std::thread::Builder::new().name("icon-chooser".into()).spawn(move || {
        let picked = choose_native(&icons_folder);
        send(&proxy, UserEvent::IconFilePicked(draft_number, picked));
    });
}

#[cfg(target_os = "macos")]
fn choose_native(_icons_folder: &Path) -> Option<PathBuf> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSOpenPanel;
    use objc2_foundation::NSString;

    // NSOpenPanel must run on the main thread on macOS; dispatch synchronously
    // if needed, or fall back to osascript file chooser from a worker thread.
    if let Some(mtm) = MainThreadMarker::new() {
        let panel = NSOpenPanel::openPanel(mtm);
        panel.setCanChooseFiles(true);
        panel.setCanChooseDirectories(false);
        panel.setAllowsMultipleSelection(false);
        panel.setTitle(Some(&NSString::from_str("Choose an SVG or PNG icon")));
        if panel.runModal() == 1 {
            return panel.URL().and_then(|u| u.path()).map(|p| PathBuf::from(p.to_string()));
        }
        return None;
    }
    let output = std::process::Command::new("osascript")
        .args(["-e", "POSIX path of (choose file of type {\"public.svg-image\", \"public.png\"} with prompt \"Choose an SVG or PNG icon\")"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn choose_native(icons_folder: &Path) -> Option<PathBuf> {
    if let Some(path) = run_chooser(
        "zenity",
        &[
            "--file-selection",
            "--title=Choose an SVG or PNG icon",
            "--file-filter=SVG or PNG icons | *.svg *.png *.SVG *.PNG",
        ],
    ) {
        return path;
    }
    if let Some(path) = run_chooser("kdialog", &["--getopenfilename", ".", "*.svg *.png|SVG or PNG icons"]) {
        return path;
    }
    // No desktop file chooser available: open `icons/actions/` directly so the
    // person can drop files in (M5v open question 3A fallback).
    let _ = std::fs::create_dir_all(icons_folder);
    let _ = std::process::Command::new("xdg-open").arg(icons_folder).spawn();
    None
}

#[cfg(all(unix, not(target_os = "macos")))]
fn run_chooser(program: &str, args: &[&str]) -> Option<Option<PathBuf>> {
    let output = std::process::Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return Some(None);
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Some((!path.is_empty()).then(|| PathBuf::from(path)))
}

#[cfg(windows)]
fn choose_native(_icons_folder: &Path) -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    let mut buffer = vec![0u16; 4096];
    let filter: Vec<u16> = OsString::from("SVG or PNG icons\0*.svg;*.png\0\0").encode_wide().collect();
    let title: Vec<u16> = OsString::from("Choose an SVG or PNG icon\0").encode_wide().collect();
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = buffer.as_mut_ptr();
    ofn.nMaxFile = buffer.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    Some(PathBuf::from(OsString::from_wide(&buffer[..end])))
}
