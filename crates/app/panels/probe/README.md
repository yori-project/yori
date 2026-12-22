# Yori sandbox probe

Yori builds this denial canary independently of plugin source. It checks
the environment, descriptors 3 through 255, a protected file, UDP and
process creation. It also supplies failure modes for host transport
tests. A plugin cannot choose a probe, its team or its digest.

From here run `just fixtures "$SDKROOT"` on the Linux fixture builder,
where SDKROOT is the absolute path to the reviewed cross-link stubs
described in [fixture verification](../../tests/fixtures/README.md).
The standalone lock and pinned toolchain apply. Do not use these
cross-built bytes for distribution. Native acceptance still requires
an independently signed and notarised probe and testing the actual
Mac launcher under the unchanged profile.
