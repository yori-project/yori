//! Installing the app for this person, which `just install`
//! does through `yori-app-install`, and telling,
//! from inside a running app, that a newer build has been installed.
//!
//! - **Linux:** the icons and a launcher (`yori.desktop`) in the XDG data
//!   folder's `icons/hicolor/` and `applications/`, then the binary in the
//!   install folder beside `yori`, last, so a failure leaves the old
//!   binary in place.
//! - **macOS:** `Yori.app` in `~/Applications`: the new bundle is made
//!   and signed ad hoc beside the old one, then swapped in with one
//!   rename, and the old one removed.
//!
//! Both tell the app which `yori` was installed with it, in
//! `YORI_APP_YORI`, which only the app reads (first, before `YORI_BIN`) and
//! never passes on: the launcher's `Exec` sets it on Linux, the bundle's
//! `LSEnvironment` on macOS.
//!
//! Every file is written beside the one it replaces and renamed over it,
//! so a running app keeps running from the old binary or bundle (its open
//! files stay readable), and nothing is ever half replaced. What a crashed
//! earlier install left beside them is cleared. [`places`] refuses an
//! install that would mix a trial with the real setup. Nothing here stops,
//! signals or restarts an app or a daemon.

pub mod icon;
mod into_place;
mod launcher;
pub mod package;
pub mod places;

pub use into_place::swap;
use into_place::{Scratch, clear_leftovers, copy_executable, copy_into_place, write_into_place};
pub use launcher::{desktop_entry, info_plist, info_plist_portable};
pub use package::{LinuxArch, deb_control, rpm_spec, stage_linux_package};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The window's app id on Wayland and its class on X11, and so the
/// launcher's and the icon's names on Linux.
pub const APP_ID: &str = "yori";

/// The bundle's identifier on macOS.
pub const BUNDLE_ID: &str = "io.github.matthammond96.yori";

/// The app's binary, beside `yori` on Linux and inside the bundle on macOS.
pub const BINARY: &str = "yori-app";

/// The optional out-of-process browser helper bundled beside `yori-app` on macOS.
pub const BROWSER_HELPER: &str = "YoriBrowser";
/// Out-of-process macOS Apple Virtualization.framework sandbox helper binary.
pub const SANDBOX_HELPER: &str = "yori-vm";
const SANDBOX_ENTITLEMENTS: &str = include_str!("../../../sandbox/macos/yori-vm.entitlements");

/// The bundle's name in `~/Applications`.
pub const BUNDLE: &str = "Yori.app";

/// How long asking whether an app runs may take.
pub const PROBE_WAIT: Duration = Duration::from_secs(1);

/// The name a work folder beside the bundle starts with.
const WORK_PREFIX: &str = ".yori-install-";

/// The executable this process runs, to tell when a newer build has been
/// installed over it: the file at its path is then another one.
#[derive(Debug, Clone)]
pub struct Exe {
    path: PathBuf,
    id: (u64, u64),
}

fn id_of(metadata: &std::fs::Metadata) -> (u64, u64) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        (metadata.dev(), metadata.ino())
    }
    #[cfg(not(unix))]
    {
        let mtime = metadata
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos() as u64);
        (metadata.len(), mtime)
    }
}

impl Exe {
    /// This process's executable, if it can be told.
    pub fn current() -> Option<Exe> {
        let path = std::env::current_exe().ok()?;
        // On Linux, the file this process runs even if it was replaced
        // before this looked; elsewhere the file at its path now.
        let running =
            if cfg!(target_os = "linux") { std::fs::metadata("/proc/self/exe") } else { std::fs::metadata(&path) };
        Some(Exe { path, id: id_of(&running.ok()?) })
    }

    /// The file at `path` now, as if this process ran it.
    pub fn at(path: &Path) -> Option<Exe> {
        Some(Exe { path: path.to_path_buf(), id: id_of(&std::fs::metadata(path).ok()?) })
    }

    /// Where it was started from.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether another file is at its path now: a newer build installed
    /// over it. (A file removed and not replaced is no newer build.)
    pub fn replaced(&self) -> bool {
        std::fs::metadata(&self.path).is_ok_and(|m| id_of(&m) != self.id)
    }
}

/// Whether an app answers on its automation socket `socket` (the same test
/// the app makes before it opens its own), within [`PROBE_WAIT`].
pub fn app_answers(socket: &Path) -> bool {
    answers_within(socket, PROBE_WAIT)
}

/// Whether something listens on the Unix socket `socket`, asked without
/// blocking: a connection made, or a listener whose queue is full (an app
/// that's there but busy), within `wait`.
#[cfg(unix)]
pub fn answers_within(socket: &Path, wait: Duration) -> bool {
    use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd};
    use std::os::unix::ffi::OsStrExt as _;
    let bytes = socket.as_os_str().as_bytes();
    // SAFETY: sockaddr_un is plain old data; all zeroes is a valid value.
    let mut addr: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    if bytes.len() >= addr.sun_path.len() || bytes.contains(&0) {
        return false;
    }
    addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
    for (to, from) in addr.sun_path.iter_mut().zip(bytes) {
        *to = *from as libc::c_char;
    }
    // SAFETY: socket(2) with constant arguments.
    let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0) };
    if fd < 0 {
        return false;
    }
    // SAFETY: a descriptor just made and owned by nothing else.
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    let raw = fd.as_raw_fd();
    // SAFETY: fcntl(2) on our own descriptor.
    let nonblocking = unsafe {
        let flags = libc::fcntl(raw, libc::F_GETFL);
        flags >= 0
            && libc::fcntl(raw, libc::F_SETFL, flags | libc::O_NONBLOCK) == 0
            && libc::fcntl(raw, libc::F_SETFD, libc::FD_CLOEXEC) == 0
    };
    if !nonblocking {
        return false;
    }
    let len = std::mem::size_of::<libc::sockaddr_un>() as libc::socklen_t;
    loop {
        // SAFETY: `addr` is a filled sockaddr_un of `len` bytes that outlives the call.
        if unsafe { libc::connect(raw, (&raw const addr).cast(), len) } == 0 {
            return true;
        }
        match io::Error::last_os_error().raw_os_error() {
            Some(libc::EINTR) => continue,
            // A listener whose queue is full: an app is there.
            Some(libc::EAGAIN) => return true,
            Some(libc::EINPROGRESS) => break,
            _ => return false,
        }
    }
    let mut poll = libc::pollfd { fd: raw, events: libc::POLLOUT, revents: 0 };
    let ms = wait.as_millis().min(i32::MAX as u128) as i32;
    // SAFETY: one pollfd that outlives the call.
    if unsafe { libc::poll(&mut poll, 1, ms) } <= 0 {
        return false;
    }
    let mut error: libc::c_int = 0;
    let mut size = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
    // SAFETY: getsockopt(2) into an int of the size given.
    let asked = unsafe { libc::getsockopt(raw, libc::SOL_SOCKET, libc::SO_ERROR, (&raw mut error).cast(), &mut size) };
    asked == 0 && error == 0
}

/// On non-Unix platforms (Windows M9e), there is no Unix automation socket.
#[cfg(not(unix))]
pub fn answers_within(_socket: &Path, _wait: Duration) -> bool {
    false
}

/// What an install put where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// The binary (Linux) or the bundle (macOS).
    pub app: PathBuf,
    /// The launcher (Linux).
    pub launcher: Option<PathBuf>,
    /// Whether it replaced one that was there.
    pub replaced: bool,
}

/// An error that names the path it happened at.
fn at<'a>(what: &'static str, path: &'a Path) -> impl FnOnce(io::Error) -> io::Error + 'a {
    move |e| io::Error::new(e.kind(), format!("{what} {}: {e}", path.display()))
}

/// Install `built` as the app on Linux: its icons and launcher under
/// `data_dir` (the XDG data folder), then the binary in `bin_dir`, beside
/// `yori`, last: if anything fails, the old binary is still there, with
/// the `yori` it was installed with.
pub fn install_linux(built: &Path, bin_dir: &Path, data_dir: &Path) -> io::Result<Installed> {
    let app = std::path::absolute(bin_dir.join(BINARY)).map_err(at("finding", bin_dir))?;
    let entry = desktop_entry(&app, &app.with_file_name("yori"))?;
    std::fs::File::open(built).map_err(at("reading", built))?;
    package::write_hicolor_icons(data_dir)?;
    let launcher = data_dir.join("applications").join(format!("{APP_ID}.desktop"));
    write_into_place(&launcher, entry.as_bytes(), 0o644)?;
    let replaced = app.symlink_metadata().is_ok();
    copy_into_place(built, &app)?;
    Ok(Installed { app, launcher: Some(launcher), replaced })
}

fn populate_bundle(bundle: &Path, plist: &str, built: &Path) -> io::Result<PathBuf> {
    let contents = bundle.join("Contents");
    let macos = contents.join("MacOS");
    let write = |path: PathBuf, bytes: &[u8]| std::fs::write(&path, bytes).map_err(at("writing", &path));
    std::fs::create_dir_all(&macos).map_err(at("making", &contents))?;
    std::fs::create_dir_all(contents.join("Resources")).map_err(at("making", &contents))?;
    write(contents.join("Info.plist"), plist.as_bytes())?;
    write(contents.join("Resources/Yori.icns"), &icon::icns())?;
    copy_executable(built, &macos.join(BINARY))?;
    let helper = built.with_file_name(BROWSER_HELPER);
    if helper.is_file() {
        copy_executable(&helper, &macos.join(BROWSER_HELPER))?;
    }
    let vm_helper = built.with_file_name(SANDBOX_HELPER);
    if vm_helper.is_file() {
        copy_executable(&vm_helper, &macos.join(SANDBOX_HELPER))?;
    }
    Ok(macos)
}

fn place_bundle(bundle: &Path, dest: &Path) -> io::Result<bool> {
    let replaced = dest.symlink_metadata().is_ok();
    if replaced {
        // One rename: the new bundle and the old change places, so there
        // is always a whole `Yori.app`. The old one is then in `work`.
        swap(bundle, dest).map_err(at("swapping in", dest))?;
    } else {
        std::fs::rename(bundle, dest).map_err(at("moving into place", dest))?;
    }
    Ok(replaced)
}

/// Install `built` as the app on macOS: `Yori.app` in `apps_dir`
/// (`~/Applications`), at `version`, finding the `yori` at `yori` first.
/// The new bundle is made in a folder of its own beside the old one, signed
/// there by `sign`, then swapped in with one rename; the old bundle is
/// removed after (a running app keeps its open files). Work folders a
/// crashed earlier install left are removed first.
pub fn install_bundle(
    built: &Path,
    apps_dir: &Path,
    version: &str,
    yori: &Path,
    sign: &dyn Fn(&Path) -> io::Result<()>,
) -> io::Result<Installed> {
    std::fs::create_dir_all(apps_dir).map_err(at("making", apps_dir))?;
    let dest = std::path::absolute(apps_dir.join(BUNDLE)).map_err(at("finding", apps_dir))?;
    clear_leftovers(apps_dir, WORK_PREFIX);
    let work = Scratch::new(apps_dir)?;
    let bundle = work.path.join(BUNDLE);
    populate_bundle(&bundle, &info_plist(version, yori)?, built)?;
    sign(&bundle)?;
    let replaced = place_bundle(&bundle, &dest)?;
    drop(work);
    Ok(Installed { app: dest, launcher: None, replaced })
}

/// Assemble a self-contained, unsigned `Yori.app` in `out_dir` at `version`
/// for packaging into a `.dmg`: bundles `yori` beside `yori-app` inside
/// `Contents/MacOS/` and writes a portable `Info.plist` without any
/// machine-specific `LSEnvironment`. Signing is left to the caller.
pub fn build_portable_bundle(built: &Path, yori: &Path, out_dir: &Path, version: &str) -> io::Result<PathBuf> {
    std::fs::create_dir_all(out_dir).map_err(at("making", out_dir))?;
    let dest = std::path::absolute(out_dir.join(BUNDLE)).map_err(at("finding", out_dir))?;
    let work = Scratch::new(out_dir)?;
    let bundle = work.path.join(BUNDLE);
    let macos = populate_bundle(&bundle, &info_plist_portable(version), built)?;
    copy_executable(yori, &macos.join("yori"))?;
    place_bundle(&bundle, &dest)?;
    drop(work);
    Ok(dest)
}

/// Sign `bundle` ad hoc, for local builds only (real signing is M9), and
/// check the signature. Signs `yori-vm` separately with its virtualization
/// entitlement so the main app bundle never requests hypervisor access.
pub fn sign_ad_hoc(bundle: &Path) -> io::Result<()> {
    let vm_bin = bundle.join("Contents/MacOS").join(SANDBOX_HELPER);
    if vm_bin.is_file() {
        sign_vm_helper_ad_hoc(&vm_bin)?;
    }
    let run = |args: &[&str]| -> io::Result<()> {
        let out = std::process::Command::new("/usr/bin/codesign")
            .args(args)
            .arg(bundle)
            .stdin(std::process::Stdio::null())
            .output()?;
        if out.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&out.stderr);
        Err(io::Error::other(format!("codesign {} {}: {}", args.join(" "), bundle.display(), said.trim())))
    };
    run(&["--force", "--sign", "-", "--timestamp=none"])?;
    run(&["--verify", "--strict"])
}

fn sign_vm_helper_ad_hoc(vm_bin: &Path) -> io::Result<()> {
    let plist = std::env::temp_dir().join(format!("yori-vm-entitlements-{}.plist", std::process::id()));
    std::fs::write(&plist, SANDBOX_ENTITLEMENTS)?;
    let out = std::process::Command::new("/usr/bin/codesign")
        .args(["--force", "--sign", "-", "--timestamp=none", "--entitlements"])
        .arg(&plist)
        .arg(vm_bin)
        .stdin(std::process::Stdio::null())
        .output();
    let _ = std::fs::remove_file(&plist);
    let out = out?;
    if out.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    Err(io::Error::other(format!("codesign yori-vm {}: {}", vm_bin.display(), said.trim())))
}

#[cfg(test)]
mod tests;
