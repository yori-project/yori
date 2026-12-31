# Design M10j: Sandboxed local machine (macOS first)

Gate: [M10j](../gates/M10j.md) · Status: **Implemented (daemon-owned Phase 1 + dynamic auto-sizing)** (2026-12-31)

> **Architecture note (v0.2.7+):** Sandbox VM supervision, `yori-vm`, signed
> base-image management, `config.toml` / `active.json` durability, and guest
> `trust.json` enrollment now live in `yori-daemon` (`crates/sandbox` and
> `m1/sandbox.proto`, capability `sandbox`). `yori-app` is a thin client over
> `yori-client` that stores only the device-local sidebar `visibility`
> preference (`both` | `sandbox_only`) and cached `sandbox_id` in `layout.json`
> (with one-time migration from legacy v0.2.x `YORI_CONFIG_HOME/sandbox.toml`).
> Release builds ship `yori-vm-macos-aarch64` (and include `yori-vm` in
> `Yori-macos-aarch64.zip` + the DMG) and `yori-sandbox-guest.tar.gz` from
> `yori-daemon`'s joint release; `.github/workflows/sandbox-image.yml` consumes
> those signed release artifacts directly.

## Promises

1. **Hardware isolation:** Every shell, build, and AI agent inside the Mac
   Sandbox runs in a dedicated Linux ARM64 kernel inside Apple
   `Virtualization.framework`, never on the macOS host kernel.
2. **One-way trust:** The Mac host is an Owner of the sandbox's `yori-daemon`
   (by Ed25519 device key, verified over live QUIC proof-of-possession by
   `yori-daemon`), never the reverse. The VM never receives the host's
   `device.key` or `trust.json` and cannot pivot to other paired machines.
3. **Unmodified daemon over VirtioVsock:** The VM runs the unmodified static
   `yori-linux-aarch64` binary bound only to `127.0.0.1:4710` inside the
   guest (`announce = false`, `relay = "off"`). A VirtioVsock ↔ UDP bridge
   exposes it on host `127.0.0.1:<port>`, so terminals, files, git, ports,
   browser previews, and mic pass-through work identically even when the VM
   is completely offline.
4. **LAN & host network protection by default:** In the default `internet`
   mode, a host-side userspace network filter on
   `VZFileHandleNetworkDeviceAttachment` allows outbound/inbound internet
   while dropping all packets to RFC1918 (`10.0.0.0/8`, `172.16.0.0/12`,
   `192.168.0.0/16`), CGNAT (`100.64.0.0/10`), link-local (`169.254.0.0/16`,
   `fe80::/10`), host loopback (`127.0.0.0/8`, `::1`), and IPv6 ULA
   (`fc00::/7`), with connected UDP/DNS sockets so only approved remote peers
   can reply. `offline` attaches no NIC at all; `full` uses Apple's
   `VZNATNetworkDeviceAttachment`.
5. **Dynamic resource auto-sizing:** Default `resource_mode = "auto"` computes
   host-appropriate vCPU and RAM ceilings automatically and scales guest memory
   dynamically with Apple's `VZVirtioTraditionalMemoryBalloonDevice` using
   guest `/proc/meminfo` pressure telemetry, plus periodic `fstrim /` for sparse
   APFS disk reclamation. Users may still choose `resource_mode = "manual"`
   with explicit `cpus` and `memory_mib` via `yori sandbox config`.
6. **Isolated disk with explicit project intake:** The sandbox boots an
   isolated sparse ext4 root disk on APFS (cloned via `clonefile` from the
   base image for instant creation and reset). The host filesystem is
   invisible except for project folders the user explicitly mounts
   (VirtioFS, read-write) or clones into the VM's disk.
7. **Dynamic toggle & visibility without dropping live terminals:** Turning
   the sandbox on/off or switching between `both` (`This Mac` + `Mac
   Sandbox`) and `sandbox_only` takes effect immediately in `yori-app`.
   Because `yori-vm` runs detached from both `yori-daemon` and `yori-app`,
   quitting or updating either never kills a running sandbox VM.
8. **Host-side boundary guardrails:** Browser previews and agent browser
   sessions for the sandbox use Yori's isolated ephemeral agent profile, and
   unsolicited OSC 52 clipboard writes from sandbox panes are blocked
   regardless of the global `clipboard_writes` setting (guided by
   `MachineInfo.is_sandbox` from `yori-daemon`).
9. **Single cross-platform daemon API, per-OS recipes:** `yori-daemon`'s
   `crates/sandbox` exposes a platform-agnostic `SandboxProvider` trait and
   recipe registry (`macos` implemented; `linux` and `windows` clean stubs
   ready for their milestones).

## State

### Host configuration (`YORI_HOME/sandbox/config.toml`, 0600, atomic write)

Owned by `yori-daemon` and updated atomically via `SandboxPatchConfig` /
`SandboxAddMount` / `SandboxRemoveMount` (migrated once from legacy v0.2.x
`YORI_CONFIG_HOME/sandbox.toml`, while sidebar `visibility` lives in
`yori-app`'s `layout.json`):

```toml
enabled = false
name = "Mac Sandbox"
network = "internet"        # "internet" (LAN blocked) | "offline" | "full"
resource_mode = "auto"      # "auto" (dynamic ballooning) | "manual"
cpus = 4                    # manual ceiling (clamped to 1..=host_cpus)
memory_mib = 4096           # manual ceiling (clamped to 1024..=(host_ram / 2))
disk_gib = 32               # sparse APFS image ceiling (8..=256)
rosetta = true              # enable VZLinuxRosettaDirectoryShare on Apple Silicon

[[mounts]]
host_path = "/Users/alice/projects/demo"
guest_name = "demo"         # mounted at /workspace/demo inside VM (RW)
```

- Unknown keys are preserved/tolerated safely; invalid values fail closed
  with structured diagnostics and never silently weaken `network` (e.g. an
  invalid `network` value falls back to `offline`, never `full`).
- Mount paths are validated: must be absolute existing directories, never
  `/` or `$HOME` itself, never `YORI_HOME`, `YORI_APP_HOME`, or
  `YORI_CONFIG_HOME`, and guest names must be unique `[A-Za-z0-9._-]`
  segments (no `..` or `/`).

### Host runtime state (`YORI_APP_HOME/sandbox/`, 0700)

- `images/debian-arm64/` — signed base image (`vmlinux`, `initrd.img`,
  `rootfs.img`, `manifest.json`, and `manifest.json.minisig` authenticated
  against Yori's built-in minisign release key before downloading or booting).
  Never modified after install.
- `default/` — single sandbox instance state:
  - `disk.img` — sparse ext4 disk (APFS CoW clone of `rootfs.img`, grown on
    boot via `resize2fs` when `disk_gib` increases; shrinking requires Reset
    disk). Reset = stop VM, unlink `disk.img`, re-clone from base.
  - `seed/` — read-only VirtioFS bootstrap directory (mode 0700) holding:
    - `host.pub` — host's Ed25519 public key (so guest seeds `trust.json`
      with host as Owner; never contains host's private key!)
    - `sandbox-config.json` — guest hostname, mount table, Rosetta toggle,
      and network DNS/gateway info.
    - `yori-linux-aarch64` — static Linux daemon binary staged from the
      installed/fetched release (verified SHA-256).
  - `vm.lock` — exclusive `flock` held for the lifetime of the detached
    `yori-vm` supervisor so concurrent launches can never share a disk or
    unlink an active control socket.
  - `vm.sock` — host-only Unix domain socket (mode 0600) served by the
    detached `yori-vm` supervisor process.
  - `state.json` — host-verified sandbox identity (`fingerprint` +
    `public_key`), pinned on first boot so a guest cannot rotate keys or
    hijack an existing paired machine.
  - `console.log` — bounded rotating serial console log (capped at 4 MiB)
    for diagnostics.

### Guest state (inside `disk.img`)

- `/home/yori/.yori/` — sandbox's own `YORI_HOME`:
  - `device.key` — generated once inside the VM on first boot, never shared
    with the host's own trust list of owners.
  - `config.toml` — `name = "<sandbox name>"`, `[network] listen = ["127.0.0.1"]`,
    `announce = false`, `relay = "off"`.
  - `trust.json` — contains ONLY the host's `host.pub` in `devices`
    (`added = "ssh"`).
- `/workspace/<guest_name>` — VirtioFS RW mount points for user-selected
  host project folders.
- `/home/yori/projects/<name>` — destination for projects cloned into the
  VM's isolated disk.

## Architecture & Module Layout

### 1. `crates/sandbox` (`yori-sandbox`, pure Rust library)

- `lib.rs` — public facade (`SandboxManager`, `RecipeKind`, `recipe_for_host`).
- `config.rs` — `SandboxConfig`, `NetworkMode`, `HostVisibility`,
  `MountSpec`, validation, TOML parse/save (atomic writes).
- `provider.rs` — `SandboxProvider` trait + `SandboxStatus`,
  `SandboxEndpoint`, `CloneRequest`, `SandboxError`.
- `protocol.rs` — newline-delimited JSON RPC over `vm.sock` between
  `yori-sandbox` and `yori-vm` (`status`, `stop`, `suspend`, `resume`,
  `clone_repo`, `ping`).
- `image.rs` — base image layout, manifest + SHA-256 verification, APFS
  `clonefile` CoW disk cloning/reset, and `seed/` generation.
- `macos.rs` — `MacOsVirtualizationProvider` implementing `SandboxProvider`:
  locates `yori-vm`, spawns it detached, speaks `vm.sock`, handles
  `clonefile`, and registers/updates the VM endpoint.
- `linux.rs` & `windows.rs` — platform recipe stubs returning structured
  `UnsupportedPlatform` with clear user-facing explanation until their
  milestones land.

### 2. `crates/sandbox/macos/yori-vm` (Swift helper on Apple `Virtualization.framework`)

Compiled on macOS ARM64 with `swiftc` (no external Swift packages; links
only Apple system frameworks `Foundation`, `Virtualization`, `Network`) and
signed with `crates/sandbox/macos/yori-vm.entitlements`
(`com.apple.security.virtualization = true`):

- **`main.swift`** — CLI entry (`yori-vm run --state-dir <dir> --config <json>`),
  signal handling, detached run loop, Unix control socket `vm.sock`.
- **`VmRunner.swift`** — configures `VZVirtualMachineConfiguration`:
  - `VZLinuxBootLoader` (`vmlinux`, `initrd.img`, `console=hvc0 root=/dev/vda rw`)
  - `VZVirtioBlockDeviceConfiguration` (`disk.img`)
  - `VZVirtioFileSystemDeviceConfiguration` for `yori-seed` (RO) and
    `yori-mounts` (RW `VZMultipleDirectoryShare` for each configured project
    folder), plus optional `VZLinuxRosettaDirectoryShare` (`rosetta`)
  - `VZVirtioSocketDeviceConfiguration` (VirtioVsock)
  - `VZVirtioConsoleDeviceSerialPortConfiguration` -> bounded `console.log`
  - `VZVirtioEntropyDeviceConfiguration`
  - `VZVirtioNetworkDeviceConfiguration`:
    - `offline`: omitted (zero NICs)
    - `full`: `VZNATNetworkDeviceAttachment`
    - `internet` (default): `VZFileHandleNetworkDeviceAttachment` connected
      to `LanFilterNet.swift`
- **`VsockBridge.swift`** — two VirtioVsock channels:
  - Port `4710`: binds host `127.0.0.1:0` UDP socket and relays
    length-prefixed UDP datagrams over vsock to guest `127.0.0.1:4710`
    (`yori-daemon` QUIC), preserving per-source-port demuxing so multiple
    concurrent QUIC connections (session, forwards, mic) all work!
  - Port `4711`: guest readiness + control channel. On boot, guest init
    reports its generated `yori` Ed25519 public key & fingerprint; host can
    also trigger in-guest `clone-repo` over port `4711` using a temporary
    read-only VirtioFS share or git bundle stream!
- **`LanFilterNet.swift`** — lightweight host-side userspace Ethernet/IPv4
  NAT switch on `VZFileHandleNetworkDeviceAttachment` socketpair:
  - Gives guest `10.204.0.2/24`, gateway `10.204.0.1`, DNS forwarder on
    `10.204.0.1:53`.
  - Handles ARP, DHCP (or static IP from seed), DNS forwarding (filtering
    out private/loopback DNS answers too, preventing DNS rebinding to LAN!),
    TCP & UDP NAT via host sockets.
  - **Hard drop rule (fail-closed):** drops any outbound IPv4/IPv6 packet
    whose destination falls in `10.0.0.0/8`, `172.16.0.0/12`,
    `192.168.0.0/16`, `100.64.0.0/10`, `127.0.0.0/8`, `169.254.0.0/16`,
    `224.0.0.0/4`, `240.0.0.0/4`, `::1`, `fc00::/7`, `fe80::/10`, or the
    host's own local interface addresses.

### 3. Guest Bootstrap & Image (`scripts/build-sandbox-image.sh` + guest init)

- Minimal Debian Bookworm/Trixie ARM64 image built reproducibly (Docker
  `--platform linux/arm64` + `mke2fs -d` -> sparse ext4 image, no root on
  macOS required!).
- Contains:
  - Uncompressed ARM64 Linux kernel (`vmlinux`) + `initrd.img`
  - Debian minimal ARM64 userland + `git`, `curl`, `ca-certificates`,
    `openssh-client`, `sudo`, `build-essential`, `python3`, `ripgrep`, `jq`
  - Tiny guest supervisor (`yori-sandbox-init` + `yori_sandbox_vsock.py`,
    also carried in `initrd.img` so existing sandbox disks upgrade cleanly on
    next boot without losing user data):
    1. Mounts `yori-seed` (RO) and `yori-mounts` (RW at `/workspace`).
    2. Registers Rosetta `binfmt_misc` if `rosetta` share is present.
    3. Installs or migrates `yori` into `/home/yori/.local/bin/yori` owned by
       `yori` (with `/usr/local/bin/yori` symlinked to it) so in-guest
       `yori update` passes install-folder checks and persists across reboots.
    4. Creates user `yori` (passwordless sudo inside VM), writes
       `/home/yori/.yori/config.toml` (`listen = ["127.0.0.1"]`,
       `announce = false`, `relay = "off"`), runs `yori key` to ensure
       `device.key` exists, seeds `trust.json` with `host.pub` as Owner.
    5. Starts `yori daemon` as user `yori`.
    6. Runs the VirtioVsock ↔ `127.0.0.1:4710` UDP bridge (port `4710`) and
       readiness / host clock-sync / clone control responder (port `4711`).

### 4. `yori-app` Integration

- **Model (`crates/app/src/model/sandbox.rs`, `machines.rs`, `workspace/`):**
  - `Workspace.sandbox: SandboxModel` holds loaded `SandboxConfig`, live
    `SandboxStatus` (Off / Starting / Running / Stopping / Error / ImageMissing),
    sandbox `MachineId` (fingerprint once running), and mount/clone UI drafts.
  - `Machines.hide_local: bool` (true when `remote_only` OR
    `sandbox.enabled && sandbox.visibility == HostVisibility::SandboxOnly`),
    reusing the exact visibility checks that `remote_only` already drives so
    `This Mac` hides cleanly and `Mac Sandbox` becomes the default starred
    machine — and switching back to `both` or turning sandbox `off`
    restores `This Mac` live!
  - `MachineView.is_sandbox: bool` marks the sandbox machine so:
    - Sidebar shows a subtle shield/sandbox badge.
    - Terminal OSC 52 clipboard writes are refused on sandbox panes.
    - Browser agent/preview sessions always use the isolated ephemeral
      `agent-profile`.
- **Bridge (`crates/app/src/bridge/sandbox.rs`):**
  - Runs `SandboxManager` commands off the UI thread (`Start`, `Stop`,
    `Reset`, `ApplyConfig`, `CloneFolder`), streams status notices back to
    `Workspace`.
  - When the sandbox reaches `Running { pubkey, udp_addr }`: verifies the
    key against `state.json` (and refuses already-paired or host keys), then
    calls `client.add_machine(pubkey, name, &[udp_addr])` on the host's
    `yori-client` so the sandbox appears immediately as a trusted owned
    machine dialed at `127.0.0.1:<port>`.
  - When toggled Off: asks the guest to stop gracefully over vsock port
    `4711` and powers down `yori-vm` without calling `client.forget`,
    preserving retained session chats and history across restarts. Only
    explicit **Reset disk** calls `client.forget` and wipes `state.json`.
- **UI (`crates/app/src/ui/machines/sandbox.rs`):**
  - A dedicated **Mac Sandbox** card in **Settings → Machines** (right below
    `This machine`):
    - **Enable / Disable** switch + status dot & Start / Stop / Reset buttons.
    - **Visibility** segmented choice: `Show both` | `Sandbox only (hide This Mac)`.
    - **Network** segmented choice: `Internet (LAN blocked)` | `Offline` | `Full`.
    - **Resources** compact display/controls (CPU, Memory, Rosetta 2 toggle).
    - **Project folders**: list of mounted RW host folders (Add / Remove) +
      **Clone folder into VM** action (copies a local repo into
      `/home/yori/projects/<name>` inside the isolated VM disk).
  - All new UI strings added to both English and Japanese language packs
    (verified by `just languages`).

## How it fails

- **App killed or upgraded while VM runs:** `yori-vm` is detached; on next
  app start, `yori-sandbox` reconnects to `vm.sock`, reads the active port
  and pubkey, and re-attaches without interrupting a single terminal.
- **VM killed or crashes mid-write:** `sandbox.toml` and `state.json` are
  written atomically (`write temp -> fsync -> rename`). Stale `vm.sock`
  without a live PID is detected via connect refusal + `kill(pid, 0)` and
  cleaned up before next start.
- **Corrupt or missing base image:** SHA-256 verification runs before
  cloning `disk.img`; any mismatch refuses to boot with a clear recovery
  message (`Reset / Re-download base image`), never booting unverified
  bytes.
- **Hostile guest / compromised AI inside VM:**
  - Cannot escape the Apple Silicon hypervisor.
  - Cannot read host files outside explicitly mounted RW project folders.
  - Cannot read host `device.key`, `trust.json`, or Keychain.
  - Cannot reach LAN/RFC1918/host-loopback in `internet` or `offline` mode.
  - Cannot overwrite host clipboard via OSC 52 or access personal browser
    cookies.
  - Flooding vsock port `4710`/`4711` is bounded by per-datagram size caps
    (64 KiB) and bounded queues in `VsockBridge.swift`.
- **Unsupported OS (Linux / Windows right now):** `SandboxProvider` returns
  `UnsupportedPlatform`, and Settings → Machines hides the Mac-only VM card
  until Linux/Windows recipes ship.
- **Mount path disappears on host:** `config.rs` filters/warns about
  missing mount directories before boot rather than crashing `yori-vm`.
- **Switching mounts or network mode while running:** `ApplyConfig` reports
  when a quick VM restart is needed (VirtioFS shares and NIC attachment are
  boot-time VZ config; `yori-app` offers one-click **Restart Sandbox** or
  restarts automatically when toggled).

## Review

Self-reviewed against `docs/gates/M10j.md` and `docs/stage-gates.md` on
2026-12-29. Confirmed:
- Zero `yori-daemon` changes required.
- Every locked owner decision (Apple `Virtualization.framework`, single API
  with per-OS recipes, single sandbox, dynamic toggle, both visibility
  options, isolated disk + RW mounts + clone-in, configurable network with
  LAN-protected internet default, Debian ARM64 + Rosetta 2) is directly
  satisfied without speculative scope.
