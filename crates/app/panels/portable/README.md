# Portable panel runner

[Portable panels](../../../../docs/portable-panel.md)

This independent executable interprets a single API 4 Rust command in
the existing app sandbox. The desktop still owns permissions, package
identity, CPU supervision, storage, views and all terminal interaction.
The runner accepts no paths. Its process must be launched by the trusted
app under the OS sandbox and watchdog. Running it standalone is only
appropriate for trusted test input.

## Build and test

Use the app toolchain. In this directory run `just build` on Apple silicon.
For a Linux test use `just check` followed by
`cargo build --locked --release --target x86_64-unknown-linux-musl`.
Record the SHA-256 of the resulting `panel-runner`. An app build with
`panels` [embeds it](../../../../docs/portable-panel.md#build-an-app-that-runs-them)
against that digest. The runner is not part of the app workspace.

## Add a guest for local testing

Build a reviewed API 4 panel as a `wasm32-wasip1` command. It must export
32-bit linear memory as `memory` and a zero-argument, zero-result `_start`
function, with no implicit start section. The only imports available in
`wasi_snapshot_preview1` are `fd_read` on standard input, `fd_write` on
standard output, `environ_get` and `environ_sizes_get` for an empty
environment, and `proc_exit`. A short vector transfer is permitted.
No filesystem, clock, socket or other inherited access is provided.

The host sends a four-byte little-endian module size followed by the
module, at most 2 MiB in total. The runner validates, links and replies
`ready` plus LF before calling the guest. Each subsequent API 4 request
and reply is one line of at most 2 MiB plus LF. A guest must read a
whole request before replying, and reply before the next read.

One guest may use 16 MiB of linear memory and one table of at most
4,096 elements. Startup and each fresh request get one billion
interpreter fuel units. Reading more chunks of one request cannot
refill fuel. Run `just portable-check` before changing a limit: a full
notebook must still save and reopen. Host CPU, memory and wall-time limits
remain independent. Invalid modules, protocol violations and exhausted
budgets stop the runner without returning private diagnostics.

## Comparison

The [standalone compiler comparison](comparison/README.md) uses the
same framing, limits and imports. It builds in its own workspace under
a separate test-only dependency decision. Neither command activates a
panel in a default app.
