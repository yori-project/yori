//! Optional TailRemote remote-desktop integration over Yori's existing `Exec`
//! channel: probes whether `tailremote` is installed and running on a remote
//! machine, starts `tailremote-host` on demand, and extracts its validated
//! HTTPS viewer URL.
//!
//! Zero TailRemote code is linked or bundled; Yori only invokes the user's own
//! `tailremote` binary and opens its web viewer inside an origin-locked
//! frameless Yori browser pane, linking to
//! <https://github.com/LewisOrton/tailremote>.

use super::proxy::canonical_host;
use std::time::Duration;
use url::Url;
use yori_client::{Exec, ExecOutput};

/// Upstream TailRemote project page linked from setup cards.
pub const TAILREMOTE_REPO_URL: &str = "https://github.com/LewisOrton/tailremote";

const INSTALL_SCRIPT: &str = r#"(
set -eu
BASE="https://github.com/LewisOrton/tailremote/releases/latest/download"
OS="$(uname -s)"
ARCH="$(uname -m)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "Installing TailRemote from https://github.com/LewisOrton/tailremote ..."
if [ "$OS" = "Linux" ]; then
  if command -v apt-get >/dev/null 2>&1; then
    case "$ARCH" in
      x86_64|amd64) ASSET="tailremote-amd64.deb" ;;
      aarch64|arm64) ASSET="tailremote-arm64.deb" ;;
      *) echo "Unsupported Linux arch: $ARCH. See https://github.com/LewisOrton/tailremote"; exit 1 ;;
    esac
    curl -fsSL "$BASE/$ASSET" -o "$TMP/$ASSET"
    curl -fsSL "$BASE/$ASSET.sha256" -o "$TMP/$ASSET.sha256"
    (cd "$TMP" && sha256sum -c "$ASSET.sha256")
    sudo apt-get install -y "$TMP/$ASSET"
  elif command -v pacman >/dev/null 2>&1 && [ "$ARCH" = "x86_64" ]; then
    ASSET="tailremote-x86_64.pkg.tar.zst"
    curl -fsSL "$BASE/$ASSET" -o "$TMP/$ASSET"
    curl -fsSL "$BASE/$ASSET.sha256" -o "$TMP/$ASSET.sha256"
    (cd "$TMP" && sha256sum -c "$ASSET.sha256")
    sudo pacman -U "$TMP/$ASSET"
  else
    echo "No prebuilt package for this Linux distro/arch ($ARCH)."
    echo "See https://github.com/LewisOrton/tailremote for install instructions."
    exit 1
  fi
  systemctl --user enable --now tailremote-host.service
  tailremote status || true
elif [ "$OS" = "Darwin" ] && [ "$ARCH" = "arm64" ]; then
  ASSET="TailRemote-arm64.zip"
  curl -fsSL "$BASE/$ASSET" -o "$TMP/$ASSET"
  curl -fsSL "$BASE/$ASSET.sha256" -o "$TMP/$ASSET.sha256"
  (cd "$TMP" && shasum -a 256 -c "$ASSET.sha256")
  ditto -x -k "$TMP/$ASSET" "$TMP/app"
  codesign --verify --deep --strict "$TMP/app/TailRemote.app"
  if [ -w /Applications ]; then
    rm -rf /Applications/TailRemote.app
    cp -R "$TMP/app/TailRemote.app" /Applications/TailRemote.app
  else
    sudo rm -rf /Applications/TailRemote.app
    sudo cp -R "$TMP/app/TailRemote.app" /Applications/TailRemote.app
  fi
  mkdir -p "$HOME/.local/bin"
  ln -sf /Applications/TailRemote.app/Contents/MacOS/TailRemote "$HOME/.local/bin/tailremote"
  open -a TailRemote || true
  /Applications/TailRemote.app/Contents/MacOS/TailRemote status || true
else
  echo "See https://github.com/LewisOrton/tailremote for install instructions on $OS/$ARCH."
  exit 1
fi
echo ""
echo "TailRemote install finished. Click Reconnect in Yori's Remote Desktop pane."
); exec "${SHELL:-/bin/sh}""#;

/// Interactive shell command run in a visible Yori terminal after user confirmation
/// to download, SHA-256 verify, and install the latest upstream TailRemote release.
pub fn install_terminal_command() -> Vec<String> {
    vec!["/bin/sh".into(), "-c".into(), INSTALL_SCRIPT.into()]
}

/// Timeout for remote `tailremote status` probes.
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(20);
/// Timeout for remote `tailremote start` (systemd/launchd start + readiness poll).
pub const START_TIMEOUT: Duration = Duration::from_secs(45);
/// Outer client timeout cushion beyond the remote exec timeout.
pub const TIMEOUT_CUSHION: Duration = Duration::from_secs(5);

const MISSING_MARKER: &str = "YORI_TAILREMOTE_MISSING";
const PATH_FALLBACK: &str = "PATH=\"$PATH:/usr/local/bin:/opt/homebrew/bin:$HOME/.local/bin\"";

/// Connection lifecycle of a frameless TailRemote Remote Desktop pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteDesktopStatus {
    /// Probing `tailremote status` on the target machine.
    Checking,
    /// `tailremote` is not installed on the target machine.
    NotInstalled,
    /// `tailremote` is installed on the target machine, but the host service is stopped.
    Stopped,
    /// Starting `tailremote` on the target machine.
    Starting,
    /// TailRemote is running and ready to view at `url`.
    Ready {
        /// Validated `https://` viewer URL returned by `tailremote status`.
        url: String,
    },
    /// Probe or start failed with a short diagnostic message.
    Failed(String),
}

/// Shell command that checks whether `tailremote` is installed and queries its status.
pub fn probe_exec() -> Exec {
    shell_exec(
        &format!(
            "{PATH_FALLBACK}; command -v tailremote >/dev/null 2>&1 || {{ echo {MISSING_MARKER}; exit 0; }}; \
             tailremote status"
        ),
        PROBE_TIMEOUT,
    )
}

/// Shell command that starts TailRemote on the target machine and queries its status.
pub fn start_exec() -> Exec {
    shell_exec(
        &format!(
            "{PATH_FALLBACK}; command -v tailremote >/dev/null 2>&1 || {{ echo {MISSING_MARKER}; exit 0; }}; \
             tailremote start >/dev/null && tailremote status"
        ),
        START_TIMEOUT,
    )
}

fn shell_exec(script: &str, timeout: Duration) -> Exec {
    Exec {
        argv: vec!["/bin/sh".into(), "-c".into(), script.into()],
        cwd: None,
        env: Vec::new(),
        stdin: None,
        timeout: Some(timeout),
    }
}

/// Parse the output of [`probe_exec`] or [`start_exec`] into a [`RemoteDesktopStatus`].
pub fn parse_probe(out: &ExecOutput) -> RemoteDesktopStatus {
    if out.timed_out {
        return RemoteDesktopStatus::Failed("Timed out waiting for TailRemote.".into());
    }
    if out.stdout_cut {
        return RemoteDesktopStatus::Failed("TailRemote status output was truncated.".into());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    if stdout.lines().any(|l| l.trim() == MISSING_MARKER) {
        return RemoteDesktopStatus::NotInstalled;
    }
    if let Some(state) = parse_status_fields(&stdout, out.code) {
        return state;
    }
    RemoteDesktopStatus::Failed(first_diagnostic(&stderr, &stdout))
}

/// Extract `(canonical_host, port)` from a validated HTTPS viewer URL for `BrowserProxy`.
pub fn host_port_of(raw_url: &str) -> Option<(String, u16)> {
    let parsed = validate_viewer_url(raw_url)?;
    let host = canonical_host(parsed.host_str()?);
    let port = parsed.port_or_known_default()?;
    Some((host, port))
}

/// Canonical `https://host[:port]` origin string for origin-locking CEF navigation.
pub fn origin_of(raw_url: &str) -> Option<String> {
    let parsed = validate_viewer_url(raw_url)?;
    let host = parsed.host_str()?;
    let port = parsed.port_or_known_default()?;
    let default_port = parsed.scheme() == "https" && port == 443;
    Some(if default_port { format!("https://{host}") } else { format!("https://{host}:{port}") })
}

fn validate_viewer_url(raw: &str) -> Option<Url> {
    let parsed = Url::parse(raw.trim()).ok()?;
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return None;
    }
    let host = parsed.host_str()?;
    if host.is_empty() {
        return None;
    }
    let _ = parsed.port_or_known_default()?;
    Some(parsed)
}

fn extract_status_and_url(stdout: &str) -> (Option<String>, Option<String>) {
    let mut status_val = None;
    let mut url_val = None;
    for raw in stdout.lines() {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix("Status:") {
            status_val = Some(rest.trim().to_string());
        } else if let Some(rest) = line.strip_prefix("Viewer URL:").or_else(|| line.strip_prefix("URL:")) {
            url_val = Some(rest.trim().to_string());
        }
    }
    (status_val, url_val)
}

fn parse_status_fields(stdout: &str, exit_code: Option<u32>) -> Option<RemoteDesktopStatus> {
    let (status_val, url_val) = extract_status_and_url(stdout);
    let status = status_val.as_deref()?;
    let lower = status.to_ascii_lowercase();
    if lower.starts_with("not running") || lower.starts_with("stopped") {
        return Some(RemoteDesktopStatus::Stopped);
    }
    if lower.starts_with("action required") {
        return Some(RemoteDesktopStatus::Failed(status.chars().take(160).collect()));
    }
    if (lower.starts_with("running") || lower.starts_with("ready")) && exit_code == Some(0) {
        return Some(match url_val.as_deref().and_then(validate_viewer_url) {
            Some(u) => RemoteDesktopStatus::Ready { url: u.to_string().trim_end_matches('/').to_string() },
            None => RemoteDesktopStatus::Failed("TailRemote is running without an HTTPS viewer URL.".into()),
        });
    }
    None
}

fn first_diagnostic(stderr: &str, stdout: &str) -> String {
    let from_err = stderr.lines().map(str::trim).find(|l| !l.is_empty());
    let from_out = stdout.lines().map(str::trim).find(|l| {
        !l.is_empty()
            && !l.starts_with("TailRemote ")
            && !l.starts_with("Device:")
            && !l.starts_with("Status:")
            && !l.starts_with("URL:")
    });
    from_err.or(from_out).unwrap_or("TailRemote did not return an HTTPS viewer URL.").chars().take(160).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;

    fn exec_out(stdout: &str, stderr: &str, code: u32) -> ExecOutput {
        ExecOutput {
            code: Some(code),
            signal: None,
            timed_out: false,
            stdout: Bytes::from(stdout.to_string()),
            stderr: Bytes::from(stderr.to_string()),
            stdout_cut: false,
            stderr_cut: false,
        }
    }

    #[test]
    fn parses_linux_and_macos_tailremote_status_variants() {
        assert_eq!(parse_probe(&exec_out("YORI_TAILREMOTE_MISSING\n", "", 0)), RemoteDesktopStatus::NotInstalled);

        let linux_stopped = "TailRemote 2.5.1 (linux/wayland)\nStatus:     Not running (start with: systemctl --user start tailremote-host.service)\n";
        assert_eq!(parse_probe(&exec_out(linux_stopped, "", 1)), RemoteDesktopStatus::Stopped);

        let linux_running =
            "TailRemote 2.5.1 (linux/wayland)\nStatus:     Running\nURL:        https://dev.tail9a2f.ts.net:7443\n";
        assert_eq!(
            parse_probe(&exec_out(linux_running, "", 0)),
            RemoteDesktopStatus::Ready { url: "https://dev.tail9a2f.ts.net:7443".into() }
        );

        let mac_ready = "Device:   studio\nStatus:   Ready\nURL:      https://studio.tail9a2f.ts.net:7443\n";
        assert_eq!(
            parse_probe(&exec_out(mac_ready, "", 0)),
            RemoteDesktopStatus::Ready { url: "https://studio.tail9a2f.ts.net:7443".into() }
        );

        let mac_action = "Device:   studio\nStatus:   Action required (enable Screen Recording)\nURL:      https://studio.tail9a2f.ts.net:7443\n";
        assert!(
            matches!(parse_probe(&exec_out(mac_action, "", 0)), RemoteDesktopStatus::Failed(msg) if msg.contains("Action required"))
        );

        let no_url = "TailRemote 2.5.1 (linux/wayland)\nStatus:     Running\nURL:        (unavailable)\n";
        assert!(
            matches!(parse_probe(&exec_out(no_url, "", 0)), RemoteDesktopStatus::Failed(msg) if msg.contains("HTTPS"))
        );
    }

    #[test]
    fn requires_https_rejects_http_credentials_and_normalises_ipv6() {
        let http_only = "Status:     Running\nURL:        http://127.0.0.1:7442\n";
        assert!(matches!(parse_probe(&exec_out(http_only, "", 0)), RemoteDesktopStatus::Failed(_)));

        let with_creds = "Status:     Running\nURL:        https://user:pass@dev.tail9a2f.ts.net:7443\n";
        assert!(matches!(parse_probe(&exec_out(with_creds, "", 0)), RemoteDesktopStatus::Failed(_)));

        let failed_exit = "Status:     Running\nURL:        https://dev.tail9a2f.ts.net:7443\n";
        assert!(matches!(
            parse_probe(&exec_out(failed_exit, "permission denied\n", 1)),
            RemoteDesktopStatus::Failed(_)
        ));

        assert_eq!(host_port_of("https://Dev.Tail9a2f.ts.net:7443/"), Some(("dev.tail9a2f.ts.net".into(), 7443)));
        assert_eq!(host_port_of("https://[fd7a:115c:a1e0::1]:7443/"), Some(("fd7a:115c:a1e0::1".into(), 7443)));
        assert_eq!(
            origin_of("https://dev.tail9a2f.ts.net:7443/display/1"),
            Some("https://dev.tail9a2f.ts.net:7443".into())
        );
    }

    #[test]
    fn install_command_verifies_checksums_signature_and_keeps_shell_open() {
        let argv = install_terminal_command();
        assert_eq!(argv[0], "/bin/sh");
        assert_eq!(argv[1], "-c");
        let script = &argv[2];
        assert!(script.contains(TAILREMOTE_REPO_URL));
        assert!(script.contains("sha256sum -c"));
        assert!(script.contains("shasum -a 256 -c"));
        assert!(script.contains("codesign --verify --deep --strict"));
        assert!(script.ends_with(r#"exec "${SHELL:-/bin/sh}""#));
    }
}
