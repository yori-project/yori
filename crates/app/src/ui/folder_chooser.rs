//! Native OS folder picker for selecting host project folders (Trust
//! protection mounts, clone-into-VM, etc.).
//!
//! On macOS, dispatches to the main thread via [`UserEvent::OpenFolderPicker`]
//! and presents `NSOpenPanel` directly (native Finder sheet, no Apple Events /
//! `osascript` prompts). On Linux and Windows, runs on a background thread and
//! returns the chosen path via [`UserEvent::FolderPicked`].

use super::event_loop::send;
use super::user_event::UserEvent;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use winit::event_loop::EventLoopProxy;

/// Which workflow requested the native OS folder chooser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderPickPurpose {
    /// Mount a host project folder read-write into `/workspace/<name>`, bound to
    /// the sandbox generation and watch connection epoch that opened the picker.
    SandboxMount(crate::model::workspace::SandboxMountTarget),
    /// Clone a host project folder into `/home/yori/projects/<name>`, bound to
    /// the sandbox generation, verified key, and watch epoch that opened the picker.
    SandboxClone(crate::model::workspace::SandboxCloneTarget),
    /// Pick a local machine's default starting folder in Settings → Machines.
    DefaultFolder(crate::model::machines::MachineId),
}

/// Request the OS's native folder picker for `purpose` with window `title`.
pub(super) fn request_folder(proxy: Arc<Mutex<EventLoopProxy<UserEvent>>>, purpose: FolderPickPurpose, title: String) {
    #[cfg(target_os = "macos")]
    {
        send(&proxy, UserEvent::OpenFolderPicker(purpose, title));
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = std::thread::Builder::new().name("folder-chooser".into()).spawn(move || {
            let picked = choose_folder_background(&title);
            send(&proxy, UserEvent::FolderPicked(purpose, picked));
        });
    }
}

/// Present macOS's native `NSOpenPanel` configured for directories on the main
/// thread (must be called outside `MouseInput` callbacks).
#[cfg(target_os = "macos")]
pub(super) fn choose_folder_on_main_thread(title: &str) -> Option<PathBuf> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSOpenPanel;
    use objc2_foundation::NSString;

    let mtm = MainThreadMarker::new()?;
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseFiles(false);
    panel.setCanChooseDirectories(true);
    panel.setAllowsMultipleSelection(false);
    panel.setCanCreateDirectories(true);
    panel.setTitle(Some(&NSString::from_str(title)));
    if panel.runModal() == 1 {
        return panel.URL().and_then(|u| u.path()).map(|p| PathBuf::from(p.to_string()));
    }
    None
}

#[cfg(not(target_os = "macos"))]
pub(super) fn choose_folder_on_main_thread(_title: &str) -> Option<PathBuf> {
    None
}

#[cfg(all(unix, not(target_os = "macos")))]
fn choose_folder_background(title: &str) -> Option<PathBuf> {
    let z_title = format!("--title={title}");
    if let Some(path) = run_chooser("zenity", &["--file-selection", "--directory", &z_title]) {
        return path;
    }
    if let Some(path) = run_chooser("kdialog", &["--getexistingdirectory", ".", "--title", title]) {
        return path;
    }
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
fn choose_folder_background(title: &str) -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::System::Ole::{OleInitialize, OleUninitialize};
    use windows_sys::Win32::UI::Shell::{
        BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW, ILFree, SHBrowseForFolderW, SHGetPathFromIDListW,
    };

    let wide_title: Vec<u16> = OsString::from(title).encode_wide().chain(std::iter::once(0)).collect();
    let mut display = vec![0u16; 260];
    let mut info: BROWSEINFOW = unsafe { std::mem::zeroed() };
    info.pszDisplayName = display.as_mut_ptr();
    info.lpszTitle = wide_title.as_ptr();
    info.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;

    unsafe {
        let _ = OleInitialize(std::ptr::null());
        let pidl = SHBrowseForFolderW(&mut info);
        if pidl.is_null() {
            OleUninitialize();
            return None;
        }
        let mut path_buf = vec![0u16; 4096];
        let ok = SHGetPathFromIDListW(pidl, path_buf.as_mut_ptr());
        ILFree(pidl);
        OleUninitialize();
        if ok == 0 {
            return None;
        }
        let end = path_buf.iter().position(|&c| c == 0).unwrap_or(path_buf.len());
        Some(PathBuf::from(OsString::from_wide(&path_buf[..end])))
    }
}
