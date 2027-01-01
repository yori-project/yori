//! What starts the installed app: Linux's desktop entry and macOS's
//! `Info.plist`, each setting `YORI_APP_YORI` to the `yori` installed with
//! it. Its own module as the text the desktop reads, quoted and escaped.

use super::{APP_ID, BINARY, BUNDLE_ID};
use std::io;
use std::path::Path;

/// The launcher's `[Desktop Entry]` for the binary at `app`, which it
/// starts with `YORI_APP_YORI` set to `yori`, the one installed with it.
pub fn desktop_entry(app: &Path, yori: &Path) -> io::Result<String> {
    let app_str = text(app)?;
    let yori_bin = format!("{}={}", crate::paths::APP_YORI, text(yori)?);
    let exec = format!("env {} {}", exec_arg(&yori_bin), exec_arg(app_str));
    // TryExec is a plain string: only the string rule's escape applies.
    let try_exec = app_str.replace('\\', "\\\\");
    Ok(format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Yori\n\
         GenericName=Terminal\n\
         Comment=Terminals that keep going, shared with one driver each\n\
         TryExec={try_exec}\n\
         Exec={exec}\n\
         Icon={APP_ID}\n\
         Terminal=false\n\
         Categories=System;TerminalEmulator;\n\
         StartupNotify=true\n\
         StartupWMClass={APP_ID}\n"
    ))
}

/// `path` as text that a launcher or plist can hold: UTF-8 with no line
/// breaks or other control characters.
fn text(path: &Path) -> io::Result<&str> {
    let s = path.to_str().ok_or_else(|| io::Error::other(format!("{} isn't UTF-8", path.display())))?;
    if s.chars().any(char::is_control) {
        return Err(io::Error::other(format!("{s:?} has a control character in it")));
    }
    Ok(s)
}

/// One argument of the launcher's `Exec`: as it is when it needs no
/// quoting, otherwise quoted and escaped as the desktop entry spec says
/// (the quoting rule, then the string rule, and `%` doubled).
pub(super) fn exec_arg(arg: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/_.-+,@=".contains(c);
    if arg.chars().all(plain) {
        return arg.to_string();
    }
    let mut quoted = String::from("\"");
    for c in arg.chars() {
        match c {
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(c);
            }
            // Escaped for the quoting rule (\\), then each for the string rule.
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// `s` escaped for XML text.
fn xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// The bundle's `Info.plist`, at `version`; launched by the OS, the app
/// gets `YORI_APP_YORI` set to `yori` (`LSEnvironment`).
pub fn info_plist(version: &str, yori: &Path) -> io::Result<String> {
    let yori = xml(text(yori)?);
    Ok(render_plist(version, Some(&yori)))
}

/// The bundle's `Info.plist` for a portable `.dmg` bundle at `version`:
/// omits `LSEnvironment` so no machine-specific path is baked in (`yori`
/// lives beside `yori-app` inside `Contents/MacOS/`).
pub fn info_plist_portable(version: &str) -> String {
    render_plist(version, None)
}

fn render_plist(version: &str, yori_xml: Option<&str>) -> String {
    let version = xml(version);
    let ls_env = match yori_xml {
        Some(yori) => format!(
            "\t<key>LSEnvironment</key>\n\
             \t<dict>\n\
             \t\t<key>YORI_APP_YORI</key>\n\
             \t\t<string>{yori}</string>\n\
             \t</dict>\n"
        ),
        None => String::new(),
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>en</string>
	<key>CFBundleDisplayName</key>
	<string>Yori</string>
	<key>CFBundleExecutable</key>
	<string>{BINARY}</string>
	<key>CFBundleIconFile</key>
	<string>Yori</string>
	<key>CFBundleIdentifier</key>
	<string>{BUNDLE_ID}</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>Yori</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>{version}</string>
	<key>CFBundleVersion</key>
	<string>{version}</string>
	<key>LSApplicationCategoryType</key>
	<string>public.app-category.developer-tools</string>
{ls_env}	<key>LSMinimumSystemVersion</key>
	<string>11.0</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSMicrophoneUsageDescription</key>
	<string>Yori passes your microphone to a remote terminal session when you turn the microphone on.</string>
</dict>
</plist>
"#
    )
}
