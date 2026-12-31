# yori-sandbox

Cross-platform sandbox machine API (`SandboxProvider`) and platform-specific
virtual machine recipes for Yori.

## Design

- One typed configuration (`sandbox.toml`) and one `SandboxProvider` trait
  shared across desktop platforms.
- Platform recipes live at the edges:
  - **macOS (`macos`)**: Apple `Virtualization.framework` Linux ARM64 microVM
    managed by the detached `yori-vm` helper binary (`macos/Sources/`).
  - **Linux (`linux`)**: placeholder recipe for KVM / microVM support.
  - **Windows (`windows`)**: placeholder recipe for WSL2 / Hyper-V support.

## Adding a platform recipe

1. Implement `SandboxProvider` in a new or existing OS module.
2. Wire `recipe_for_host()` in `src/lib.rs` to return the provider for that
   `#[cfg(target_os = "...")]` target.
3. Add unit tests covering config validation, seed staging, and lifecycle
   transitions without touching real user homes.
