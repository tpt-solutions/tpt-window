# tpt-window-sys-x11

The X11 backend for [tpt-window](../tpt-window) on Linux. It uses Xlib, loaded at run time through
[`x11-dl`](https://crates.io/crates/x11-dl), and supplies the X11 implementation of the
`EventLoopBackend` and `WindowBackend` traits from [tpt-window-core](../tpt-window-core).

Most applications should use the facade. On Linux it prefers Wayland when `WAYLAND_DISPLAY` is set
and the connection succeeds, and falls back to X11 otherwise:

```toml
[dependencies]
tpt-window = { git = "https://github.com/tpt-solutions/tpt-window" }
```

Depend on this crate directly only for X11-specific behaviour. The public surface is
`new_event_loop()`, which returns the facade's `EventLoop`; everything else goes through
`tpt_window::Window`.

## Contents

- [Why Xlib and not xcb](#why-xlib-and-not-xcb)
- [Features](#features)
- [How it works](#how-it-works)
- [Behaviour to know about](#behaviour-to-know-about)
- [Window state mapping](#window-state-mapping)
- [Platform support](#platform-support)
- [Status](#status)
- [Known gaps](#known-gaps)
- [Testing](#testing)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## Why Xlib and not xcb

A Vulkan Xlib surface needs the `Display*` pointer, and the pure-Rust `x11rb` client does not expose
it. Xlib is therefore the backend's native API, and the GPU helpers can create their surfaces from
the same connection. The library is loaded with `dlopen` through `x11-dl`, so building the crate does
not need the X11 development packages.

## Features

- **Windows**: creation with title, size, minimum and maximum size, and position.
- **Keyboard and mouse**: key input with text, mouse buttons, and the wheel.
- **Key repeat**: detectable auto-repeat, so a held key sends repeated `Pressed` events with no
  release in between.
- **Geometry**: configure-driven resize and move, reported as `Resized` and `Moved`.
- **Close**: through `WM_DELETE_WINDOW`, so the application can veto it.
- **Window state**: minimum and maximum size, resizable, minimize, maximize, fullscreen, always on
  top and decorations. See [Window state mapping](#window-state-mapping).
- **Redraw**: `RedrawRequested` from the last `Expose` of a run.
- **CPU frames**: `Window::present_rgba` blits with `XPutImage` on a 32-bit ZPixmap.

## How it works

- **Thread affinity.** Every Xlib call happens on the thread that created the `EventLoop`. Handles
  used from other threads queue commands, which are applied on the next poll.
- **Key repeat.** `XkbSetDetectableAutoRepeat` is turned on when the loop opens. If the server cannot
  do it, a held key arrives as release and press pairs instead, which is still correct but shows a
  release between repeats.
- **Errors.** X11 errors are handled by a no-op error handler instead of exiting the process.
- **Scale factor.** Read once from the `Xft.dpi` resource when the loop opens (96 dpi is 1.0). It falls
  back to 1.0 if the resource is missing. A later change to `Xft.dpi` is not picked up.
- **Close.** A `WM_DELETE_WINDOW` message becomes `CloseRequested`. The window stays open until the
  application drops it.
- **Setters.** Each setter queues a command. The loop thread applies it on the next poll, through the
  matching `_NET_WM_STATE` or Motif request.

## Behaviour to know about

- **Window state is a request to the window manager.** `_NET_WM_STATE` and the Motif hints are read
  by a window manager, and it decides what to do. With no window manager running, nothing changes on
  screen. The window-state test checks that the requests are sent, not what a window manager does
  with them.
- **Scale does not follow `Xft.dpi` changes.** A user who changes the setting while the program runs
  sees the old scale until it restarts.
- **Key repeat depends on the server.** Detectable auto-repeat is a server feature. Without it, the
  held-key events are release and press pairs, which some applications read as typing.
- **Events arrive per poll.** Like the other backends, events are delivered when you poll. A long gap
  between polls delays them; check `queue.dropped()` if the backlog grows.

## Window state mapping

| Setter | X11 mechanism |
|--------|---------------|
| `set_min_size`, `set_max_size`, `set_resizable` | Size hints, written with `XSetWMNormalHints`. `set_resizable` rewrites the hints with the current limits. |
| `set_maximized` | `_NET_WM_STATE_MAXIMIZED_HORZ` and `_NET_WM_STATE_MAXIMIZED_VERT`. |
| `set_minimized(true)` | `XIconifyWindow`. |
| `set_minimized(false)` | Mapping the window again. |
| `set_fullscreen` | `_NET_WM_STATE_FULLSCREEN`. |
| `set_always_on_top` | `_NET_WM_STATE_ABOVE`. |
| `set_decorations` | Motif window hints (`_MOTIF_WM_HINTS`). |

The test in `tests/window_state.rs` checks the `_NET_WM_STATE` and Motif requests as they reach the
window-manager channel.

## Platform support

- Linux only. Requires an X server at run time.
- CI runs the tests under Xvfb, which is a virtual X server with no window manager.

## Status

Implemented. The lifecycle test and the key-repeat test run under Xvfb in a dedicated CI job. That job
has not yet been seen passing.

## Known gaps

- **No IME.** XIM composition is not started, so no `Preedit` is produced. Committed text is
  delivered through keysyms.
- **Scale is read once** (see above).
- **Window state requests are not yet seen passing.** `tests/window_state.rs` checks them on a second
  connection under Xvfb, with no window manager running. It was compiled on Linux, and the CI job runs
  it, but it has not been seen passing.
- **Visible window-manager behaviour is not tested.** The tests check the requests, not what a real
  window manager does with them.
- **Monitors** are reported for one screen only. The [feature matrix](../README.md#feature-status) marks
  this as partial.

## Testing

```sh
cargo test -p tpt-window-sys-x11
xvfb-run -a cargo test -p tpt-window-sys-x11
```

The window tests need a display, so use `xvfb-run` on a headless machine.

| Test file | What it checks |
|-----------|----------------|
| `tests/real_window.rs` | `window_lifecycle`: a window is created, receives its events and is closed. |
| `tests/key_repeat.rs` | `held_key_sends_repeated_presses_then_one_release`: a key held through XTest produces repeated presses and one release. |
| `tests/window_state.rs` | `window_state_requests_reach_the_window_manager_channel`: the `_NET_WM_STATE` and Motif requests, read from a second connection. |

## Requirements

Linux with Xlib installed at run time. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Open items: [todo.md](../todo.md)
- Event model and queue: [tpt-window-core](../tpt-window-core/README.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
