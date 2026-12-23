# Public inputs for desktop Extensions

The public catalogue key is the 32-byte Ed25519 authority used to
verify the [catalogue](https://github.com/yori-project/plugins). Verify
it against the registry authority and a live signed policy before use.
Never place private keys or test credentials here.

The two arm64 executables are data for the build. They came from
[signing run 8](https://github.com/yori-project/yori/actions/runs/51078147722).
[Verification evidence](../../../../docs/portable-panel.md) records their
digests. The Linux runner builds separately from the same source.

## Updating the runtime

1. Review the runner, probe, toolchain, Cargo configuration and lock
   changes. Check both isolated packages and their licences. Refresh
   the bundled MIT texts for libm and spin from their locked crates.
2. Follow the [signing procedure](../../../../docs/designs/portable-install.md)
   under the current release protections. Verify the final arm64 files,
   Developer ID team and notarisation. Keep the files non-executable.
3. Compare Linux builds from two clean machines. Update the pins in
   `crates/app/distribution.rs` and the source digest in the desktop
   workflow from the actual signing source. The digest uses Git trees
   so shallow checkouts can compare the complete inputs.
4. Rehearse all desktop targets. Verify live installation in scratch
   homes on both supported platforms before signing the desktop.
