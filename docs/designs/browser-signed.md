# Design T10h.8: Signed browser downloads, expiry, and on-demand start

Gate: [M10h](../gates/M10h.md) (Q4, Q5) · Status: **Built**

## Goal

Replace the unverified SHA-1 macOS CEF download with a release-signed browser
manifest checked on every platform (macOS, Windows, and Linux expiry), enforce
a uniform expiry window across all three platforms, and start on-demand
downloads automatically when a person opens a browser pane or presses **Allow**
for an agent (without downloading anything if the agent request is denied).

## Manifest format (`browser-manifest.toml`)

Published alongside each release with a detached minisign signature
(`browser-manifest.toml.minisig`) created by Yori's release key
(`yori_release::built_in_key()`). The signature's trusted comment MUST start
with `yori-browser ` so signatures from `SHA256SUMS` or `yori-relay` can never
be substituted.

```toml
version = "156.0.35+gee5e2fa+chromium-156.0.8078.149"
sequence = 1
expires_at = 1806537600

[macos_aarch64]
url = "https://cef-builds.spotifycdn.com/cef_binary_156.0.35%2Bgee5e2fa%2Bchromium-156.0.8078.149_macosarm64_minimal.tar.xz"
size = 146800640
sha256 = "<64 lowercase hex>"

[windows_x86_64]
url = "https://cef-builds.spotifycdn.com/cef_binary_156.0.35%2Bgee5e2fa%2Bchromium-156.0.8078.149_windows64_minimal.tar.xz"
size = 142917796
sha256 = "<64 lowercase hex>"
```

## Verification rules

1. **Signature**: `yori_release::verify_detached` against `built_in_key()`
   (debug/harness override via `YORI_BROWSER_MANIFEST_KEY`). Invalid or missing
   signatures are refused; nothing is downloaded or unpacked.
2. **Anti-replay**: `<app_home>/browser/manifest.seq` records the highest
   verified `sequence` seen on this device. A manifest with `sequence < last`
   is refused.
3. **Archive integrity**: Downloads go through `https::patient_client`
   (HTTPS-only in release builds; loopback HTTP allowed in harness/test builds),
   streaming bytes into a staging file while reporting progress (downloaded MB /
   total MB) and hashing with SHA-256. Before extraction, both exact byte
   `size` and `sha256` MUST match the signed manifest; any mismatch deletes the
   file and fails.
4. **Update at next start**: When a newer signed manifest `version` is
   available, the next browser start installs it into a fresh directory (Windows
   `<version>-<helper_hash>`) or staged bundle swap (macOS) and prunes older
   unused versions.

## Expiry policy (all platforms)

Every installed browser runtime records its `expires_at` UTC Unix timestamp:

- **macOS & Windows**: written to `<app_home>/browser/manifest.expires_at` from
  the verified manifest.
- **Linux**: shipped with `/opt/yori-browser/expires_at` in the `.deb`/`.rpm`
  (falling back to the app's compiled build expiry timestamp if absent).

| Clock (`now`) | State | Behaviour |
|---|---|---|
| `now < expires_at` | `Fresh` | Normal operation. |
| `expires_at <= now < expires_at + 14 days` | `ExpiredWarning` | Inline warning banner in browser panes prompting an update; all sites continue to load. |
| `now >= expires_at + 14 days` | `PublicBlocked` | Inline expired banner; navigation and `BrowserProxy` refuse public hosts while `localhost`, `127.0.0.1`, `[::1]`, and `about:blank` local previews continue to work. |

## On-demand start (Q4)

- Opening a `Browse`, `Preview`, or `RemoteDesktop` pane emits `EnsureRuntime`.
- An unapproved agent `cdp_open` creates the pane with `LaunchRuntime::OnAllow`
  so **nothing is downloaded** if the user clicks **Deny**.
- Pressing **Allow** emits `EnsureAgentRuntime`.
- On macOS and Windows, `BrowserHost::prepare_launch` automatically starts the
  background download/install when the runtime is absent, streaming progress
  text into the pane and launching the helper as soon as installation finishes
  (resuming queued agent calls). **Retry** stays for failed downloads/starts.
