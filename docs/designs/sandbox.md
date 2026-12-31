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

### 4. `yori-app` Integration (Phase 1: Daemon-Owned Supervision)

> **Historical note:** The initial v0.2.5/v0.2.6 prototype ran `SandboxManager`,
> `state.json`, and `client.add_machine`/`client.forget` inside `yori-app`'s
> bridge. Phase 1 moved all VM supervision, config/generation persistence, and
> QUIC proof-of-possession trust enrollment into `yori-daemon` (`yori-sandbox` +
> `m1/sandbox.proto`); `yori-app` is now a thin client over `yori-client`.

- **Model (`crates/app/src/model/sandbox.rs`, `machines.rs`, `workspace/sandbox.rs`):**
  - `Workspace.sandbox: SandboxModel` mirrors the daemon's authoritative
    `yori_client::sandbox::State` (`phase`, `config`, `effective_cpus`,
    `effective_memory_mib`, `target_memory_mib`, `progress`, `last_operation`,
    `problems`, `state_rev`), while keeping device-local sidebar `visibility`
    (`Both` | `SandboxOnly`) and cached `verified_id` in `layout.json`.
  - `Machines.hide_local` hides `This machine` only when the daemon reports
    `Running` with a verified identity and `SandboxOnly` is active; turning
    sandbox off or switching back to `Both` restores `This machine` live.
  - `MachineView.is_sandbox` (from the daemon's `trust.json` classification)
    disables OSC 52 clipboard writes on sandbox panes and forces isolated
    ephemeral browser profiles.
- **Bridge (`crates/app/src/bridge/sandbox.rs`):**
  - Subscribes to `client.watch_sandbox()` and forwards `SandboxNotice::State`
    snapshots into `Workspace`, automatically re-subscribing on daemon
    reconnects.
  - Runs mutating RPCs (`sandbox_patch_config`, `sandbox_action`,
    `sandbox_add_mount`, `sandbox_remove_mount`, `sandbox_clone_project`)
    strictly in FIFO order on one worker task; never touches `sandbox/config.toml`,
    `active.json`, `yori-vm`, or `trust.json` directly.
- **UI (`crates/app/src/ui/machines/sandbox.rs`, `sandbox_folders.rs`):**
  - Renders the **Mac Sandbox** card inside **Settings → Machines** (Start /
    Stop / Restart / Reset / Repair image, Visibility, Network, Auto-sizing
    resource readout, Rosetta 2 toggle, mounted RW project folders, and
    Clone folder into VM), gating mutating controls until an authoritative
    daemon snapshot has arrived.
  - All UI strings are localized in `en.toml` and `ja.toml`.

## How it fails

- **App killed or upgraded while VM runs:** `yori-vm` is detached and
  supervised by `yori-daemon`. Reconnecting clients receive the current live
  `WatchSandbox` snapshot without interrupting any running terminal.
- **Daemon restarts or crashes mid-operation:** `yori-daemon` persists
  monotonic generations, `active_operation`, and durable `LifecycleIntent`
  (`Starting`/`Resetting`) in `YORI_HOME/sandbox/instances/default/active.json`
  and fences handover while operations are in flight.
- **Corrupt or missing base image:** `yori-sandbox` verifies the minisign
  signature on `manifest.json` and exact SHA-256 digests before publishing,
  refusing to boot unverified bytes.
- **Hostile guest / compromised AI inside VM:**
  - Cannot escape the Apple Silicon hypervisor.
  - Cannot read host files outside explicitly mounted RW project folders.
  - Cannot read host `device.key`, `trust.json`, or Keychain.
  - Cannot reach LAN/RFC1918/host-loopback in `internet` or `offline` mode.
  - Cannot overwrite host clipboard via OSC 52 or access personal browser
    cookies.
  - Flooding vsock port `4710`/`4711` is bounded by per-datagram size caps
    (64 KiB) and send timeouts in `VsockBridge.swift` / `VsockControl.swift`.
- **Unsupported OS (Linux / Windows right now):** `yori-daemon` reports
  `supported = false`, and `yori-app` hides the Mac Sandbox controls until
  Linux/Windows recipes ship.
- **Mount path disappears on host:** `yori-daemon` surfaces mount diagnostics
  in `problems` and allows removing stale mounts even when sibling mounts are
  inaccessible.
- **Switching mounts or network mode while running:** `yori-daemon` sets
  `restart_needed = true` and `yori-app` offers one-click **Restart Sandbox**.

## Daemon Contract & Architecture

`yori` delegates all sandbox supervision, config persistence, base-image
verification, and `trust.json` enrollment to the local `yori-daemon` over
`m1/sandbox.proto` (capability `sandbox`, introduced in `0.3.0`):

- **Authoritative state stream:** `WatchSandbox` returns an initial
  `SandboxState` snapshot (`phase`, `generation`, `config`, `effective_cpus`,
  `effective_memory_mib`, `target_memory_mib`, `verified_fingerprint`, `busy`,
  `progress`, `last_operation`, `problems`, `state_rev`) and pushes updates on
  change. Mutations stay disabled until the active connection delivers an
  authoritative snapshot.
- **Serialized mutations & generation binding:** `SandboxPatchConfig`,
  `SandboxAddMount`, `SandboxRemoveMount`, `SandboxAction` (carrying
  `expected_generation` for `ResetDisk`), and `SandboxCloneProject` execute
  FIFO on one bridge worker. `yori-daemon` owns the lifecycle lock, QUIC
  proof-of-possession + Owner admission checks, and the bundled signed
  `yori-vm` helper binary (`Yori.app/Contents/MacOS/yori-vm`).
- **App-owned preferences & guardrails:** Sidebar visibility (`Both` vs
  `SandboxOnly`) and the cached sandbox fingerprint live in `layout.json` so
  OSC 52 clipboard restrictions apply before the first `MachineList` arrives;
  the daemon also classifies sandbox machines explicitly via
  `MachineInfo.is_sandbox`.
