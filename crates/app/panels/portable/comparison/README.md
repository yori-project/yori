# Local compiler comparison

[Portable panel experiment](../../../../../docs/designs/portable-panels.md)
and [test-only licence decision](../../../../../docs/gates/M10f.md).

Run `just build` in this directory on Apple silicon. For the Linux
experiment, run `just check` then build with
`cargo build --locked --release --target x86_64-unknown-linux-musl`
using a matching musl C toolchain. Pin the resulting platform-specific
`panel-runner` separately from the interpreter. Always pin after the
release build because the test build may resolve different dependency
features. Never distribute this local comparison build.

This nested workspace shares the [runner contract](../README.md),
including the module frame, host import bindings, guest memory limit
and application protocol tests. Its compiler uses the baseline strategy
with single-threaded compilation, no cache, no extra linear-memory
reservation, no copy-on-write initialization and no guard region.
Baseline compilation requires the engine's signal traps. Fuel units
are specific to each runtime. The app must keep the same OS limits,
supervisor, sandbox and denial probes, including when compilation fails.

The dependency check applies the approved Apache-2.0 WITH LLVM-exception
addition to a generated copy of the repository policy under the local
build directory. It leaves the interpreter, desktop and release policy
unchanged.
