# tpt-window-sys-x11

The X11 backend for [tpt-window](../tpt-window) on Linux. It uses Xlib, loaded at run time
through [`x11-dl`](https://crates.io/crates/x11-dl).

Most applications should use the facade. On Linux it prefers Wayland when `WAYLAND_DISPLAY` is
set and falls back to X11 otherwise:

```toml
[dependencies]
tpt-window = { git = "https://github.com/tpt-solutions/tpt-window" }
```

## Why Xlib and not xcb

A Vulkan Xlib surface needs the `Display*` pointer, and the pure-Rust `x11rb` client does not
expose it. Xlib is therefore the backend's native API.

## Features

- Window creation with title, size, min and max size and position.
- Key input with text, mouse buttons and the wheel.
- Key repeat: detectable auto-repeat, so a held key sends repeated `Pressed` events with no
  release in between.
- Configure-driven resize and move.
- Close through `WM_DELETE_WINDOW`, so the application can veto it.
- Window state: minimum and maximum size, resizable, minimize, maximize, fullscreen, always on
  top and decorations. Maximize, fullscreen and always on top use `_NET_WM_STATE`; decorations
  use the Motif hints.
- `RedrawRequested` from the last `Expose` of a run.
- CPU frames: `Window::present_rgba` blits with `XPutImage` on a 32-bit ZPixmap.

## How it works

- **Thread affinity.** Every Xlib call happens on the thread that created the `EventLoop`.
  Handles used from other threads queue commands, which are applied on the next poll.
- **Key repeat.** `XkbSetDetectableAutoRepeat` is turned on when the loop opens. If the server
  cannot do it, a held key arrives as release and press pairs instead.
- **Errors.** X11 errors are handled by a no-op error handler instead of exiting the process.
- **Scale factor.** Read once from the `Xft.dpi` resource when the loop opens (96 dpi = 1.0). It
  falls back to 1.0 if the resource is missing. A later change to `Xft.dpi` is not picked up.

## Platform support

- Linux only. Requires an X server at run time.

## Status

Implemented. The lifecycle test and the key-repeat test run under Xvfb in a dedicated CI job.
That job has not yet been seen passing.

## Known gaps

- **No IME.** XIM composition is not started.
- **Scale is read once** (see above).
- **Window state requests are not yet seen passing.** `tests/window_state.rs` checks them on a
  second connection under Xvfb, with no window manager running. It was compiled on Linux, and the
  CI job runs it, but it has not been seen passing.

## Testing

```sh
cargo test -p tpt-window-sys-x11
xvfb-run -a cargo test -p tpt-window-sys-x11
```

- `tests/real_window.rs` runs the window lifecycle.
- `tests/key_repeat.rs` drives a held key through XTest and checks the press counts.
- `tests/window_state.rs` reads the `_NET_WM_STATE` and Motif requests off a second connection
  under Xvfb, to check what reaches the window manager channel.

## Requirements

Linux with Xlib installed at run time. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Open items: [todo.md](../todo.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
