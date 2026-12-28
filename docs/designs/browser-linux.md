# Design T10h.6: The browser on Linux

Gate: [M10h](../gates/M10h.md) (Q2, Q8) · Status: **Built**

On Linux (`x86_64` and `aarch64`, X11 and Wayland), the out-of-process
`yori-browser` helper and its pinned CEF 156 minimal runtime ship inside the
`.deb` and `.rpm` packages under `/opt/yori-browser`, owned by `root:root`,
alongside an AppArmor profile at `/etc/apparmor.d/yori-browser`.

## Promises

1. Works at first launch after installing `.deb` or `.rpm`, with no runtime
   download and no `--no-sandbox`.
2. Chromium's user-namespace sandbox stays enabled on Ubuntu 24.04+ (via
   AppArmor `userns` profile) and Fedora (native unprivileged user namespaces).
3. Root ownership of `/opt/yori-browser` prevents an unprivileged user process
   from replacing the binary granted the AppArmor `userns` profile.
4. Works identically on X11 and Wayland because `yori-browser` renders
   windowless (`windowless_rendering_enabled = 1`) into POSIX shared memory
   and `yori-app` composites frames onto its `wgpu` surface.
5. Packages recommend `libcanberra-gtk3-module` (Debian/Ubuntu) and
   `libcanberra-gtk3` (RPM/Fedora) so notification sounds play out of the box (Q8).
6. Packages also bundle `/usr/lib/yori/yori-browser-tools-linux-<arch>.tar.zst`
   so `yori browser mcp` unpacks the pinned browser tools with no Node.js or
   network access.

## State

| What | Where | Owner / mode |
|---|---|---|
| Helper & CEF 156 runtime | `/opt/yori-browser/` | `root:root`, `0755` / `0644` |
| AppArmor profile | `/etc/apparmor.d/yori-browser` | `root:root`, `0644`, conffile |
| Pinned browser tools package | `/usr/lib/yori/yori-browser-tools-linux-<arch>.tar.zst` | `root:root`, `0644` |
| Browser profiles | `<app_home>/browser/profile` and `agent-profile` | user, `0700` |

## Build and packaging

- `tools/yori-browser/build-linux.sh` fetches the pinned CEF 156 minimal
  tarball for `x86_64` (`linux64_minimal`) or `aarch64` (`linuxarm64_minimal`),
  compiles `main.mm` as C++17 with `-Wl,-rpath,$ORIGIN` linking `libcef.so`,
  and stages `/opt/yori-browser/`.
- `scripts/build-linux-packages.sh` copies the staged browser directory,
  `/etc/apparmor.d/yori-browser`, and `/usr/lib/yori/yori-browser-tools-linux-<arch>.tar.zst`
  into both `.deb` and `.rpm`, reloading AppArmor in `postinst` / `%post` if
  `apparmor_parser` is present.

## How it fails

- **AppArmor not installed (Fedora / Arch / non-AppArmor distros):** `postinst`
  and `%post` silently skip `apparmor_parser`; Chromium uses standard Linux
  unprivileged user namespaces.
- **Missing system shared libraries:** declared in `DEBIAN/control` `Depends`
  and RPM `Requires` so `apt` / `dnf` installs them with the package.
- **Expiry:** checked in `yori-app` by the same browser expiry rules as macOS
  and Windows (T10h.8).
