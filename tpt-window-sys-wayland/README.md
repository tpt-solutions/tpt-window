# tpt-window-sys-wayland

The Wayland backend for [tpt-window](../tpt-window) on Linux. It is built on
[`smithay-client-toolkit`](https://crates.io/crates/smithay-client-toolkit) (sctk) 0.19, and supplies
the Wayland implementation of the `EventLoopBackend` and `WindowBackend` traits from
[tpt-window-core](../tpt-window-core).

Most applications should use the facade. On Linux it uses Wayland when `WAYLAND_DISPLAY` is set and the
connection succeeds, and otherwise uses X11:

```toml
[dependencies]
tpt-window = { git = "https://github.com/tpt-solutions/tpt-window" }
```

Depend on this crate directly only for Wayland-specific behaviour. The public surface is
`new_event_loop()`, which returns the facade's `EventLoop`; windows are used through
`tpt_window::Window`.

## Contents

- [Features](#features)
- [How it works](#how-it-works)
- [Limitations by design](#limitations-by-design)
- [Behaviour to know about](#behaviour-to-know-about)
- [Platform support](#platform-support)
- [Status](#status)
- [Known gaps](#known-gaps)
- [Testing](#testing)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## Features

- **xdg toplevels**, with the seat keyboard and pointer.
- **Configure-driven resize.** The compositor's configure events produce `Resized`.
- **Close requests** arrive as `CloseRequested`, which the application can veto by keeping its window.
- **Key repeat** from sctk's repeat timer. A held key sends repeated `Pressed` events, text included,
  as on Win32.
- **Text input** as `ImeEvent::Commit`, through the xkb keymap.
- **Window commands** for minimum and maximum size, maximize, minimize, fullscreen and decorations,
  applied through xdg-shell where Wayland allows.
- **CPU frames**: `Window::present_rgba` through a `wl_shm` pool.

## How it works

- **xdg-shell.** Windows are xdg toplevels, using the stable `xdg_wm_base` protocol. Version
  negotiation (binding the lower of the compositor's version and the latest supported) is a design
  target; see [todo.md](../todo.md).
- **Configure drives size.** Wayland does not let a client choose its own size or position. The
  compositor sends a configure with the size it wants, and the backend reports that as `Resized`.
- **Runtime loading.** The Wayland client library is loaded with `dlopen`, so building does not need
  the Wayland development packages.
- **Keyboard.** Keys go through the seat's xkb keymap, so the layout is the compositor's.
- **CPU frames.** Each window has a `wl_shm` pool that grows to hold three frames. `present_rgba`
  copies the frame into an Xrgb8888 buffer, attaches it with damage, and commits.
- **First configure first.** A buffer must not be attached before the compositor's first configure. The
  backend drops any CPU frame sent before then. Attaching earlier makes the compositor disconnect the
  client; this was found under WSLg and fixed.

## Limitations by design

Some tpt-window commands have no Wayland equivalent, so they are ignored:

| Command | Why it is ignored |
|---------|-------------------|
| `SetSize` | Clients cannot choose their size. The compositor's configure decides it. |
| `SetPosition` | Clients cannot place their own windows. |
| `SetVisible` | There is no protocol to hide a toplevel. |
| `SetResizable` | xdg-shell has no request for it. |
| Always on top | xdg-shell has no request for it. |

Code that depends on these should check the resulting `Resized` and `Moved` events rather than assume the
request took effect.

## Behaviour to know about

- **Wait for the configure before drawing.** `present_rgba` frames sent before the first configure are
  dropped (see above). Wait for `Resized` before drawing CPU frames.
- **Redraw is driven by you.** `RedrawRequested` is never sent on this backend, so the loop must draw on
  its own schedule, not on a redraw event.
- **Close is a request.** Like the other backends, the window stays open until you drop it.

## Platform support

- Linux only.
- The integration test runs with headless Weston in CI. It has not been run on a desktop compositor.
- The CPU presentation example has run under WSLg, which is a nested Weston. That run found the
  configure-ordering fault described above.

## Status

Implemented. The lifecycle test runs in a CI job with headless Weston, which has not yet been seen
passing.

## Known gaps

- **No IME composition.** Text-input v3 is not implemented, so `Preedit` is never produced. Committed
  text is delivered.
- **Redraw requests** are never sent.
- **Not yet tested on a real compositor.** The tests and examples have run under headless Weston and
  WSLg only.
- **Window commands** that xdg-shell does not express are ignored (see the table above).

## Testing

```sh
cargo test -p tpt-window-sys-wayland
```

| Test file | What it checks |
|-----------|----------------|
| `tests/real_window.rs` | `window_lifecycle`: a window is created, receives its events and is closed. Needs a running compositor. |

CI provides headless Weston for the test. Locally, run it under a Wayland session or a nested
compositor.

## Requirements

Linux with a Wayland compositor for run time. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Open items: [todo.md](../todo.md)
- Event model and queue: [tpt-window-core](../tpt-window-core/README.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
