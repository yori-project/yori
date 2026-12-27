# `YoriBrowser` helper

Out-of-process Chromium Embedded Framework (CEF 156 Extended Stable) off-screen
rendering helper for Yori's optional embedded Browser panel (see
[Gate M8g](../../docs/gates/M8g.md) and [D37](../../docs/decisions.md)).

## Architecture

- Links **no** CEF libraries at compile time; `dlopen`s
  `Chromium Embedded Framework.framework` (and `libcef_sandbox.dylib` in helper
  subprocesses) at runtime so `yori-app`'s Cargo graph remains strictly
  permissive.
- Runs fully sandboxed (`no_sandbox = 0`) in two isolated instances managed by
  `BrowserHost`:
  - **Personal (`Browse`)**: persistent profile, `remote_debugging_port = 0`
    always.
  - **Agent / Preview**: ephemeral wiped profile with loopback
    `--yori-cdp-port=<ephemeral>` for consented `chrome-devtools-mcp` access.
- Communicates with `yori-app` via line-framed JSON over stdin/stdout and
  composited BGRA8888 frames over POSIX shared memory.

## Building on macOS (Apple Silicon)

Requires the CEF 156.0.35 C API `include/` directory (extracted from the
pinned `cef_binary_156.0.35+gee5e2fa+chromium-156.0.8078.149_macosarm64_minimal.tar.xz`):

```sh
clang++ -x objective-c++ -std=c++17 -O2 -Wall -Wextra -Werror \
  -I"$CEF_HEADERS_DIR" \
  -framework Cocoa \
  -o YoriBrowser \
  tools/yori-browser/main.mm
```

`.github/workflows/macos.yml` compiles `YoriBrowser` automatically and bundles
it inside `Yori.app/Contents/MacOS/YoriBrowser` so 1-click runtime setup only
downloads the pinned upstream CEF 156 framework archive.
