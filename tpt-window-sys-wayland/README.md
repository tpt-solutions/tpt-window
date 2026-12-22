# tpt-window-sys-wayland

The Wayland backend for [tpt-window](../tpt-window) on Linux. It is built on
[`smithay-client-toolkit`](https://crates.io/crates/smithay-client-toolkit) (sctk) 0.19.

Most applications should use the facade. On Linux it uses Wayland when `WAYLAND_DISPLAY` is set
and the connection succeeds, and otherwise uses X11:

```toml
[dependencies]
tpt-window = { git = "https://github.com/tpt-solutions/tpt-window" }
```

## Features

- xdg toplevels, with the seat keyboard and pointer.
- Configure-driven resize.
- Close requests reported as `CloseRequested`, which the application can veto.
- Key repeat from sctk's repeat timer: a held key sends repeated `Pressed` events, text included.
- Text input as `ImeEvent::Commit`, through the xkb keymap.
- Window commands for minimum and maximum size, maximize, minimize, fullscreen and decorations,
  applied through xdg-shell where Wayland allows.
- CPU frames: `Window::present_rgba` through a `wl_shm` pool.

## How it works

- **xdg-shell.** Windows are xdg toplevels using the stable `xdg_wm_base` protocol. Version
  negotiation (bind the lower of the compositor's version and the latest supported) is a design
  target; see [todo.md](../todo.md).
- **Configure drives size.** Wayland does not let a client choose its own size or position. The
  compositor's configure events produce `Resized`.
- **Runtime loading.** `wayland-backend` is built with `dlopen`, so compiling does not need the
  Wayland development packages.
- **CPU frames.** Each window has a `wl_shm` pool that grows to hold three frames.
  `present_rgba` copies the frame into an Xrgb8888 buffer, attaches it with damage and commits.
  Frames sent before the first configure is acknowledged are dropped, because the compositor
  disconnects a client that attaches a buffer too early.

## Limitations by design

Some tpt-window commands have no Wayland equivalent. They are ignored:

- `SetSize`: clients cannot choose their size.
- `SetPosition`: clients cannot place their own windows.
- `SetVisible`: there is no protocol to hide a toplevel.
- `SetResizable` and always-on-top: xdg-shell has no request for either.

Code that depends on these should check the resulting `Resized` and `Moved` events rather than
assume the request took effect.

## Platform support

- Linux only.
- The integration test runs with headless Weston in CI. It has not been run on a desktop
  compositor.
- The CPU presentation example has run under WSLg, which is a nested Weston. That run found the
  configure-ordering fault described above.

## Status

Implemented. The lifecycle test runs in a CI job with headless Weston, which has not yet been
seen passing.

## Known gaps

- **No IME composition.** Text-input v3 is not implemented, so `Preedit` is never produced.
- **Redraw requests** are never sent.

## Testing

```sh
cargo test -p tpt-window-sys-wayland
```

`tests/real_window.rs` runs the window lifecycle. It needs a running compositor; CI provides
headless Weston.

## Requirements

Linux with a Wayland compositor for run time. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Open items: [todo.md](../todo.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
