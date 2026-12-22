# tpt-window-sys-win32

The Windows backend for [tpt-window](../tpt-window). It is built on
[`windows-sys`](https://crates.io/crates/windows-sys), the raw FFI crate from the
windows-rs project.

Most applications should use the facade, which selects this backend on Windows:

```toml
[dependencies]
tpt-window = { git = "https://github.com/tpt-solutions/tpt-window" }
```

Depend on this crate directly only if you need Win32-specific items and do not
want the facade.

## Features

- Windows with title, size, min and max size, position, focus, visibility, decorations,
  fullscreen, maximize, minimize, always-on-top, icons and cursor visibility and grab.
- Keyboard by physical key code, with held-key repeat, mouse buttons, the wheel and text from
  `WM_CHAR`.
- IME: composition as `ImeEvent::Preedit`, committed text as `ImeEvent::Commit`, and candidate
  window placement with `Window::set_ime_cursor_area`.
- Touch down, move and lift from `WM_TOUCH`.
- Raw mouse motion from `WM_INPUT`.
- File hover, drop and cancel through an OLE `IDropTarget`.
- Monitors, the current monitor, the system theme, and vsync through DWM composition.
- CPU frames: `Window::present_rgba` blits an RGBA8 frame with GDI.
- Cross-thread `EventLoopProxy` that wakes a waiting loop.

## How it works

- **Message pump.** The window procedure runs inside `poll` and `step`, which dispatch messages
  themselves. Each message is translated into an `Event` and pushed into a thread-local ring
  buffer. `poll` then moves those events into the caller's sink. This path does not allocate.
- **Cross-thread setters.** `Window` setters can be called from any thread. Each one queues a
  command and posts a message. The loop thread applies the command on its next poll.
- **DPI.** Per-monitor-v2 DPI awareness is enabled when the loop is created.
- **Lifetime.** The `HWND` is held in the window's shared data and cleared at `WM_NCDESTROY`.
  Raw handles return `Destroyed` afterwards, and commands are not posted to a null handle.
- **File drop.** `src/drop_target.rs` is a hand-written COM `IDropTarget`. `RegisterDragDrop`
  takes the window; `DragAcceptFiles` is the fallback if OLE cannot.

## Platform support

- Builds and tests for `x86_64-pc-windows-msvc` and `i686-pc-windows-msvc`. The 32-bit test
  suite is a CI job.
- Requires Windows 10 or later for per-monitor-v2 DPI awareness.

## Status

Implemented and tested on a real desktop. The tests create real windows and inject input, so
they need an interactive session. They do not run headless.

## Known gaps

- **Touch lift** is tested by injecting the contact and the lift in order from one thread
  (`tests/touch.rs`). An earlier lift injected on its own timed out (`ERROR_TIMEOUT`); the cause
  was not established.
- **Real drag and drop** is not tested. The COM logic is tested with a fake `IDataObject`.
- **Pen input** is not implemented. Windows has no pen injection API, so the planned design is
  `CursorMoved` with pressure from `WM_POINTER`.
- **`transparent` windows** are not implemented. Extending the DWM frame gives a white window, not
  a see-through one. Real transparency needs a DXGI composition swapchain with composite alpha,
  which belongs in the renderer.
- **Size limits** are set but not tested.
- **IME** has not been verified with a real Japanese or Chinese input method. The development
  machine and the CI runners have none installed, so candidate-window placement is checked by
  reading the IME context back, not by typing.
- **Raw mouse** reaches one window per process: the last one created.

## Testing

```sh
cargo test -p tpt-window-sys-win32
cargo test -p tpt-window-sys-win32 --target i686-pc-windows-msvc
```

The tests create real Win32 windows on the current desktop:

- `tests/real_window.rs`: window lifecycle and event delivery against a hidden window, including
  a check that 2000 posted messages cause no allocations. The check takes the best of five rounds.
- `tests/raw_input.rs`: raw mouse input, verified with `SendInput`.
- `tests/touch.rs`: touch down, move and lift, verified with injected touch.
- `tests/ime_area.rs`: the composition and candidate areas set by `set_ime_cursor_area`.
- `tests/focus_release.rs`: losing focus or capture releases held keys and buttons, once only,
  using posted messages (a real focus change is not made).
- `tests/modifiers.rs`, `setters.rs`, `always_on_top.rs`, `cursor.rs`, `grab_icon.rs`,
  `monitors.rs`, `proxy.rs`, `theme.rs`, `window_state.rs` and `vsync.rs`: the state commands,
  monitors, proxy, theme and vsync, each against a real window.
- `src/drop_target.rs` has unit tests for the OLE drop target, using a fake `IDataObject`.

## Requirements

Windows 10 or later. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Open items and decisions: [todo.md](../todo.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
