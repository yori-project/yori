//! Linux package staging and metadata (`.deb` and `.rpm`): builds a
//! self-contained FHS tree under `usr/` (bundling both `yori-app` and
//! `yori`, the desktop launcher, and hicolor icons) and renders the
//! `DEBIAN/control` and RPM `.spec` files from this crate's own version
//! and metadata.

use super::into_place::{Scratch, copy_executable, write_into_place};
use super::{APP_ID, BINARY, at, desktop_entry, icon};
use std::io;
use std::path::{Path, PathBuf};

const SUMMARY: &str = "Native multi-machine terminal workspace for developers and AI coding agents";
const HOMEPAGE: &str = "https://yori-project.github.io";
const MAINTAINER: &str = "Yori Project <https://github.com/yori-project/yori>";
const DESCRIPTION_LINES: [&str; 3] = [
    "Yori runs terminals that keep going on every machine you own and lets people",
    "work in them together. Includes the native GPU-rendered desktop app (yori-app)",
    "and the per-machine daemon and CLI (yori).",
];

/// Linux CPU architectures Yori packages for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxArch {
    /// 64-bit x86 (`amd64` in Debian, `x86_64` in RPM).
    X86_64,
    /// 64-bit ARM (`arm64` in Debian, `aarch64` in RPM).
    Aarch64,
}

impl LinuxArch {
    /// Parse a Linux architecture (`x86_64`/`amd64` or `aarch64`/`arm64`).
    pub fn parse(raw: &str) -> Result<LinuxArch, String> {
        match raw {
            "x86_64" | "amd64" => Ok(LinuxArch::X86_64),
            "aarch64" | "arm64" => Ok(LinuxArch::Aarch64),
            other => Err(format!("unsupported Linux architecture {other:?}: expected x86_64 or aarch64")),
        }
    }

    /// Debian package architecture name.
    pub fn deb_name(self) -> &'static str {
        match self {
            LinuxArch::X86_64 => "amd64",
            LinuxArch::Aarch64 => "arm64",
        }
    }

    /// RPM package architecture name.
    pub fn rpm_name(self) -> &'static str {
        match self {
            LinuxArch::X86_64 => "x86_64",
            LinuxArch::Aarch64 => "aarch64",
        }
    }
}

/// Write the hicolor PNG and SVG icons into `data_dir` (`~/.local/share`
/// or `<stage>/usr/share`).
pub(super) fn write_hicolor_icons(data_dir: &Path) -> io::Result<()> {
    let icons = data_dir.join("icons").join("hicolor");
    for size in [128, 256, 512] {
        let dir = icons.join(format!("{size}x{size}")).join("apps");
        write_into_place(&dir.join(format!("{APP_ID}.png")), &icon::png(size), 0o644)?;
    }
    write_into_place(&icons.join("scalable/apps").join(format!("{APP_ID}.svg")), icon::svg().as_bytes(), 0o644)
}

/// Stage a self-contained FHS tree (`usr/bin/yori-app`, `usr/bin/yori`,
/// `usr/share/applications/yori.desktop`, and hicolor icons) into
/// `out_root/usr`, built in a scratch folder beside it and swapped in.
pub fn stage_linux_package(app_bin: &Path, yori_bin: &Path, out_root: &Path) -> io::Result<PathBuf> {
    std::fs::create_dir_all(out_root).map_err(at("making", out_root))?;
    let dest = std::path::absolute(out_root.join("usr")).map_err(at("finding", out_root))?;
    let work = Scratch::new(out_root)?;
    let usr = work.path.join("usr");
    populate_linux_usr(app_bin, yori_bin, &usr)?;
    super::place_bundle(&usr, &dest)?;
    drop(work);
    Ok(dest)
}

fn populate_linux_usr(app_bin: &Path, yori_bin: &Path, usr: &Path) -> io::Result<()> {
    let bin = usr.join("bin");
    let share = usr.join("share");
    std::fs::create_dir_all(&bin).map_err(at("making", &bin))?;
    copy_executable(app_bin, &bin.join(BINARY))?;
    copy_executable(yori_bin, &bin.join("yori"))?;
    write_hicolor_icons(&share)?;
    let entry = desktop_entry(Path::new("/usr/bin/yori-app"), Path::new("/usr/bin/yori"))?;
    write_into_place(&share.join("applications").join(format!("{APP_ID}.desktop")), entry.as_bytes(), 0o644)
}

/// Render a Debian `DEBIAN/control` file for `yori` at `version`.
pub fn deb_control(version: &str, arch: LinuxArch, installed_kib: u64, min_glibc: &str) -> io::Result<String> {
    let version = single_line("version", version)?;
    let min_glibc = single_line("min_glibc", min_glibc)?;
    let body = DESCRIPTION_LINES.iter().map(|line| format!(" {line}")).collect::<Vec<_>>().join("\n");
    Ok(format!(
        "Package: {APP_ID}\n\
         Version: {version}\n\
         Section: utils\n\
         Priority: optional\n\
         Architecture: {arch}\n\
         Installed-Size: {installed_kib}\n\
         Maintainer: {MAINTAINER}\n\
         Homepage: {HOMEPAGE}\n\
         Depends: libc6 (>= {min_glibc}), libgcc-s1, libvulkan1, libxkbcommon0, libnss3, libnspr4, libatk1.0-0t64 | libatk1.0-0, libatk-bridge2.0-0t64 | libatk-bridge2.0-0, libcups2t64 | libcups2, libdrm2, libdbus-1-3, libgbm1, libpango-1.0-0, libcairo2, libasound2t64 | libasound2, libxcomposite1, libxdamage1, libxfixes3, libxrandr2{sandbox}\n\
         Recommends: libwayland-client0, libx11-6, mesa-vulkan-drivers, fonts-noto-color-emoji, gnome-session-canberra\n\
         Description: {SUMMARY}\n\
         {body}\n",
        arch = arch.deb_name(),
        sandbox = if arch == LinuxArch::X86_64 { ", bubblewrap" } else { "" },
    ))
}

const RPM_CEF_REQUIRES: &str = "\
Requires:       libnss3.so()(64bit)\n\
Requires:       libnspr4.so()(64bit)\n\
Requires:       libatk-1.0.so.0()(64bit)\n\
Requires:       libatk-bridge-2.0.so.0()(64bit)\n\
Requires:       libcups.so.2()(64bit)\n\
Requires:       libdrm.so.2()(64bit)\n\
Requires:       libdbus-1.so.3()(64bit)\n\
Requires:       libgbm.so.1()(64bit)\n\
Requires:       libpango-1.0.so.0()(64bit)\n\
Requires:       libcairo.so.2()(64bit)\n\
Requires:       libasound.so.2()(64bit)\n\
Requires:       libXcomposite.so.1()(64bit)\n\
Requires:       libXdamage.so.1()(64bit)\n\
Requires:       libXfixes.so.3()(64bit)\n\
Requires:       libXrandr.so.2()(64bit)\n";

/// Render an RPM `.spec` file that packages `stage_root/usr` and the
/// license files in `license_dir` at `version`. The target architecture
/// is set via `rpmbuild --target <arch>-linux` (omitting `BuildArch` so
/// cross-arch builds work on any host).
pub fn rpm_spec(version: &str, stage_root: &Path, license_dir: &Path) -> io::Result<String> {
    let version = single_line("version", version)?;
    let stage = rpm_path("stage root", stage_root)?;
    let licenses = rpm_path("license dir", license_dir)?;
    let body = DESCRIPTION_LINES.join("\n");
    let tail = rpm_post_and_files();
    Ok(format!(
        "%global debug_package %{{nil}}\n\
         %global _build_id_links none\n\
         %define __os_install_post %{{nil}}\n\
         \n\
         Name:           {APP_ID}\n\
         Version:        {version}\n\
         Release:        1\n\
         Summary:        {SUMMARY}\n\
         License:        MIT OR Apache-2.0\n\
         URL:            {HOMEPAGE}\n\
         AutoReqProv:    no\n\
         Requires:       libvulkan.so.1()(64bit)\n\
         Requires:       libxkbcommon.so.0()(64bit)\n\
         {RPM_CEF_REQUIRES}\
         %ifarch x86_64\n\
         Requires:       bubblewrap\n\
         %endif\n\
         Recommends:     libwayland-client.so.0()(64bit)\n\
         Recommends:     libX11.so.6()(64bit)\n\
         Recommends:     libcanberra-gtk3\n\
         \n\
         %description\n\
         {body}\n\
         \n\
         %install\n\
         mkdir -p %{{buildroot}}\n\
         cp -a \"{stage}/usr\" %{{buildroot}}/\n\
         if [ -d \"{stage}/opt\" ]; then cp -a \"{stage}/opt\" %{{buildroot}}/; fi\n\
         if [ -d \"{stage}/etc\" ]; then cp -a \"{stage}/etc\" %{{buildroot}}/; fi\n\
         mkdir -p %{{buildroot}}/usr/share/licenses/{APP_ID}\n\
         install -m 0644 \"{licenses}/LICENSE-MIT\" %{{buildroot}}/usr/share/licenses/{APP_ID}/LICENSE-MIT\n\
         install -m 0644 \"{licenses}/LICENSE-APACHE\" %{{buildroot}}/usr/share/licenses/{APP_ID}/LICENSE-APACHE\n\
         install -m 0644 \"{licenses}/THIRD_PARTY_NOTICES.md\" %{{buildroot}}/usr/share/licenses/{APP_ID}/THIRD_PARTY_NOTICES.md\n\
         \n\
         {tail}"
    ))
}

fn rpm_post_and_files() -> String {
    format!(
        "%post\n\
         if [ -f /etc/apparmor.d/yori-browser ] && command -v apparmor_parser >/dev/null 2>&1; then\n\
           apparmor_parser -r /etc/apparmor.d/yori-browser || true\n\
         fi\n\
         \n\
         %files\n\
         %defattr(-, root, root, 0755)\n\
         %attr(0755, root, root) /usr/bin/yori\n\
         %attr(0755, root, root) /usr/bin/yori-app\n\
         /usr/lib/yori\n\
         /opt/yori-browser\n\
         %attr(0755, root, root) /opt/yori-browser/yori-browser\n\
         %config(noreplace) %attr(0644, root, root) /etc/apparmor.d/yori-browser\n\
         %attr(0644, root, root) /usr/share/applications/{APP_ID}.desktop\n\
         %attr(0644, root, root) /usr/share/icons/hicolor/128x128/apps/{APP_ID}.png\n\
         %attr(0644, root, root) /usr/share/icons/hicolor/256x256/apps/{APP_ID}.png\n\
         %attr(0644, root, root) /usr/share/icons/hicolor/512x512/apps/{APP_ID}.png\n\
         %attr(0644, root, root) /usr/share/icons/hicolor/scalable/apps/{APP_ID}.svg\n\
         %dir /usr/share/licenses/{APP_ID}\n\
         %license /usr/share/licenses/{APP_ID}/LICENSE-MIT\n\
         %license /usr/share/licenses/{APP_ID}/LICENSE-APACHE\n\
         %license /usr/share/licenses/{APP_ID}/THIRD_PARTY_NOTICES.md\n"
    )
}

fn single_line<'a>(label: &str, value: &'a str) -> io::Result<&'a str> {
    if value.is_empty() || value.chars().any(char::is_control) {
        return Err(io::Error::other(format!("{label} {value:?} must be non-empty single-line text")));
    }
    Ok(value)
}

fn rpm_path<'a>(label: &str, path: &'a Path) -> io::Result<&'a str> {
    let raw = path.to_str().ok_or_else(|| io::Error::other(format!("{label} {} isn't UTF-8", path.display())))?;
    let clean = single_line(label, raw)?;
    if clean.contains('"') || clean.contains('%') || clean.contains('$') || clean.contains('`') {
        return Err(io::Error::other(format!("{label} {clean:?} contains characters unsafe for an RPM spec")));
    }
    Ok(clean)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("yori-package-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn dotted(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with('.'))
            .collect();
        names.sort();
        names
    }

    fn a_build(dir: &Path, text: &str) -> PathBuf {
        let path = dir.join(format!("built-{text}"));
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn the_linux_stage_packages_binaries_launcher_and_icons_under_usr() {
        let dir = scratch("linux-stage");
        let out = dir.join("stage");
        let usr = stage_linux_package(&a_build(&dir, "app-one"), &a_build(&dir, "yori-one"), &out).unwrap();
        assert_eq!(usr, out.join("usr"));
        let app = usr.join("bin/yori-app");
        let yori = usr.join("bin/yori");
        assert_eq!(std::fs::read_to_string(&app).unwrap(), "app-one");
        assert_eq!(std::fs::read_to_string(&yori).unwrap(), "yori-one");
        assert_eq!(std::fs::metadata(&app).unwrap().permissions().mode() & 0o777, 0o755);
        assert_eq!(std::fs::metadata(&yori).unwrap().permissions().mode() & 0o777, 0o755);
        let entry = std::fs::read_to_string(usr.join("share/applications/yori.desktop")).unwrap();
        assert!(entry.lines().any(|l| l == "Exec=env YORI_APP_YORI=/usr/bin/yori /usr/bin/yori-app"), "{entry}");
        assert!(entry.lines().any(|l| l == "TryExec=/usr/bin/yori-app"), "{entry}");
        for size in [128, 256, 512] {
            let png = std::fs::read(usr.join(format!("share/icons/hicolor/{size}x{size}/apps/yori.png"))).unwrap();
            assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), size);
        }
        assert!(usr.join("share/icons/hicolor/scalable/apps/yori.svg").is_file());

        // Staging again replaces the tree cleanly; missing daemon leaves the old tree intact.
        stage_linux_package(&a_build(&dir, "app-two"), &a_build(&dir, "yori-two"), &out).unwrap();
        assert_eq!(std::fs::read_to_string(&app).unwrap(), "app-two");
        assert!(stage_linux_package(&a_build(&dir, "app-three"), &dir.join("missing"), &out).is_err());
        assert_eq!(std::fs::read_to_string(&app).unwrap(), "app-two");
        assert_eq!(dotted(&out), Vec::<String>::new());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn deb_control_and_rpm_spec_render_valid_package_metadata() {
        assert_eq!(LinuxArch::parse("x86_64").unwrap().deb_name(), "amd64");
        assert_eq!(LinuxArch::parse("amd64").unwrap().rpm_name(), "x86_64");
        assert_eq!(LinuxArch::parse("aarch64").unwrap().deb_name(), "arm64");
        assert_eq!(LinuxArch::parse("arm64").unwrap().rpm_name(), "aarch64");
        assert!(LinuxArch::parse("i686").is_err());

        let control = deb_control("0.1.15", LinuxArch::X86_64, 42000, "2.39").unwrap();
        for line in [
            "Package: yori",
            "Version: 0.1.15",
            "Architecture: amd64",
            "Installed-Size: 42000",
            "Depends: libc6 (>= 2.39), libgcc-s1, libvulkan1, libxkbcommon0, libnss3, libnspr4, libatk1.0-0t64 | libatk1.0-0, libatk-bridge2.0-0t64 | libatk-bridge2.0-0, libcups2t64 | libcups2, libdrm2, libdbus-1-3, libgbm1, libpango-1.0-0, libcairo2, libasound2t64 | libasound2, libxcomposite1, libxdamage1, libxfixes3, libxrandr2, bubblewrap",
            "Recommends: libwayland-client0, libx11-6, mesa-vulkan-drivers, fonts-noto-color-emoji, gnome-session-canberra",
        ] {
            assert!(control.lines().any(|l| l == line), "{line} missing in:\n{control}");
        }
        let arm = deb_control("0.1.15", LinuxArch::Aarch64, 42000, "2.39").unwrap();
        assert!(!arm.contains("bubblewrap"));
        assert!(deb_control("0.1.15\nBad: 1", LinuxArch::X86_64, 1, "2.39").is_err());

        let spec = rpm_spec("0.1.15", Path::new("/tmp/stage"), Path::new("/tmp/repo")).unwrap();
        for line in [
            "Name:           yori",
            "Version:        0.1.15",
            "AutoReqProv:    no",
            "Requires:       libvulkan.so.1()(64bit)",
            "Requires:       libxkbcommon.so.0()(64bit)",
            "Requires:       libnss3.so()(64bit)",
            "%attr(0755, root, root) /usr/bin/yori",
            "%attr(0755, root, root) /usr/bin/yori-app",
            "%attr(0755, root, root) /opt/yori-browser/yori-browser",
            "%license /usr/share/licenses/yori/THIRD_PARTY_NOTICES.md",
        ] {
            assert!(spec.lines().any(|l| l == line), "{line} missing in:\n{spec}");
        }
        assert!(spec.contains("%ifarch x86_64\nRequires:       bubblewrap\n%endif"));
        assert!(!spec.contains("BuildArch:"), "BuildArch breaks cross-arch rpmbuild --target:\n{spec}");
        assert!(rpm_spec("0.1.15", Path::new("/tmp/%bad"), Path::new("/tmp/repo")).is_err());
    }
}
