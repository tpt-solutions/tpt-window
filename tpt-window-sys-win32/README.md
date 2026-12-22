# tpt-window-sys-win32

The Windows backend for [tpt-window](../tpt-window). It is built on
[`windows-sys`](https://crates.io/crates/windows-sys), the raw FFI crate from the windows-rs
project, and it supplies the Win32 implementation of the `EventLoopBackend` and `WindowBackend`
traits from [tpt-window-core](../tpt-window-core).

Most applications should use the facade, which selects this backend on Windows:

```toml
[dependencies]
tpt-window = { git = "https://github.com/tpt-solutions/tpt-window" }
```

Depend on this crate directly only if you need Win32-specific behaviour and do not want the facade.
The public surface is `new_event_loop()`, which returns the facade's `EventLoop`, and the backend's
window and loop types. Everything else you call goes through `tpt_window::Window` and `EventLoop`.

## Contents

- [Features](#features)
- [Quick start](#quick-start)
- [How it works](#how-it-works)
- [Behaviour to know about](#behaviour-to-know-about)
- [Platform support](#platform-support)
- [Status](#status)
- [Known gaps](#known-gaps)
- [Testing](#testing)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## Features

- **Windows**: title, size, minimum and maximum size, position, focus, visibility, decorations,
  resizability, fullscreen, maximize, minimize, always-on-top, icons, and cursor visibility and
  grab.
- **Keyboard**: physical key codes and layout key codes, with held-key repeat. Committed text arrives
  as `ImeEvent::Commit`.
- **Mouse**: buttons, the wheel, cursor enter and leave, and raw mouse motion from `WM_INPUT`.
- **IME**: composition as `ImeEvent::Preedit`, committed text as `ImeEvent::Commit`, and candidate
  window placement with `Window::set_ime_cursor_area`.
- **Touch**: down, move and lift from `WM_TOUCH`.
- **Files**: hover, drop and cancel through a hand-written OLE `IDropTarget`.
- **Display**: monitors, the current monitor, the system light or dark theme, and vsync through DWM
  composition.
- **CPU frames**: `Window::present_rgba` blits a top-down RGBA8 frame with GDI.
- **Cross-thread wake-up**: `EventLoopProxy` wakes a waiting loop.

## Quick start

Through the facade, the code is the same on every platform:

```rust,no_run
use tpt_window::prelude::*;

let mut event_loop = new_event_loop().expect("Win32 backend");
let _window = WindowBuilder::new()
    .with_title("Win32 window")
    .build(&event_loop)
    .expect("window");
let mut queue = EventQueue::with_capacity(DEFAULT_CAPACITY);

loop {
    let status = event_loop.poll_events(&mut EventSink::new(&mut queue));
    for ev in queue.drain() {
        if ev.event == WindowEvent::CloseRequested {
            return;
        }
    }
    if status == PollStatus::Exit {
        break;
    }
}
```

## How it works

- **Message pump.** The window procedure runs inside `poll_events` and `step`, which dispatch
  messages themselves. Each message is translated into an `Event` and pushed into a thread-local
  ring buffer. The poll then moves those events into the caller's sink. This path does not allocate.
- **Cross-thread setters.** Every `Window` setter can be called from any thread. Each one queues a
  `WindowCommand` and posts a message to wake the loop. The loop thread applies the command on its
  next poll.
- **DPI.** Per-monitor-v2 DPI awareness is enabled when the loop is created. Coordinates and sizes
  are physical pixels, and `scale_factor()` reports the monitor's scale.
- **Window handle lifetime.** The `HWND` is held in the window's shared data and cleared at
  `WM_NCDESTROY`. Raw handles return `Destroyed` afterwards, and commands are not posted to a null
  handle.
- **File drop.** `src/drop_target.rs` is a hand-written COM `IDropTarget`. Its vtable is written by
  hand because windows-sys has the OLE functions but not the `IDropTarget` or `IDataObject`
  interfaces. `RegisterDragDrop` takes the window. `DragAcceptFiles` is the fallback if OLE cannot
  register.
- **Input focus.** Losing focus or mouse capture releases the keys and buttons that were held, so
  a key that went down in another window does not stay stuck. Each release is sent once.
- **IME placement.** `set_ime_cursor_area` sets the composition and candidate areas on the window's
  input context. The area is read back in tests, because the CI runners have no input method to type
  into.
- **Vsync.** Vsync control goes through DWM composition. `tests/vsync.rs` checks that yield points
  follow the display refresh without gaps.
- **CPU frames.** `present_rgba` converts the frame into the GDI pixel order and blits it on each call.
  That is one copy per frame. For large frames or high frame rates, a GPU helper avoids the copy.

## Behaviour to know about

- **The loop stops during a drag or resize.** Win32 runs a modal loop while the user drags or
  resizes a window, so `poll_events` is not called until the drag ends. Plan for the gap: keep
  animation on a separate timer, or redraw from `Resized`.
- **Close is requested, not forced.** `WM_CLOSE` becomes `CloseRequested`. The window stays open
  until you drop it, which is how the application can veto a close.
- **Raw mouse goes to one window.** Raw input is delivered to one window per process: the last one
  created. Multi-window applications that need raw motion must pick one.
- **Focus release is once only.** Losing focus or capture releases the held keys and buttons once.
  The `focus_release` test checks this with posted messages rather than a real focus change.
- **The event path does not allocate.** The `real_window` test counts allocations over 2000 posted
  messages and checks they stay at zero. It takes the best of five rounds, so one system message
  that allocates in another thread does not fail it, while a real per-message allocation fails
  every round.
- **Touch is tested with injected contacts.** The touch tests drive `WM_TOUCH` themselves. Real touch
  hardware is not part of the test suite.

## Platform support

- Builds and tests for `x86_64-pc-windows-msvc` and `i686-pc-windows-msvc`. The 32-bit test suite
  is a CI job.
- Requires Windows 10 or later for per-monitor-v2 DPI awareness.

## Status

Implemented and tested on a real desktop. The tests create real windows and inject input, so they
need an interactive session. They do not run headless.

## Known gaps

- **Touch lift** is tested by injecting the contact and the lift in order from one thread
  (`tests/touch.rs`). An earlier lift injected on its own timed out (`ERROR_TIMEOUT`); the cause was
  not established.
- **Real drag and drop** is not tested. The COM logic is tested with a fake `IDataObject`, not with
  a drag from Explorer.
- **Pen input** is not implemented. Windows has no pen injection API, so the planned design is
  `CursorMoved` with pressure from `WM_POINTER`.
- **Transparent windows** are not implemented. Extending the DWM frame gives a white window, not a
  see-through one. Real transparency needs a DXGI composition swapchain with composite alpha, which
  belongs in the renderer.
- **Size limits** are set but not tested.
- **IME** has not been verified with a real Japanese or Chinese input method. The development machine
  and the CI runners have none installed, so candidate-window placement is checked by reading the IME
  context back, not by typing.
- **Raw mouse** reaches one window per process (see above).
- **The CI runner has not yet run the `real_window` allocation check.**

## Testing

```sh
cargo test -p tpt-window-sys-win32
cargo test -p tpt-window-sys-win32 --target i686-pc-windows-msvc
```

The tests create real Win32 windows on the current desktop:

| Test file | What it checks |
|-----------|----------------|
| `tests/real_window.rs` | Window lifecycle and event delivery against a hidden window, including the zero-allocation check. |
| `tests/raw_input.rs` | Relative mouse motion sent with `SendInput` arrives as raw input on a real window. Made robust against system and physical input. |
| `tests/touch.rs` | Touch down, move and lift. |
| `tests/ime_area.rs` | The composition and candidate areas set by `set_ime_cursor_area`. |
| `tests/focus_release.rs` | Losing focus releases held keys and buttons, using posted messages. |
| `tests/modifiers.rs` | Shift pressed and released with `SendInput` reaches the window as `ModifiersChanged`. |
| `tests/setters.rs` | Maximize and restore reach the system window; `set_resizable(false)` removes the sizing frame. |
| `tests/always_on_top.rs` | Always-on-top sets and clears the topmost style. |
| `tests/cursor.rs` | A hidden pointer is reported as no cursor, and shown again. |
| `tests/grab_icon.rs` | A confined pointer is clipped to the client area; an icon is set on the window. |
| `tests/monitors.rs` | Listing the displays; a window reports its display; a window on a display takes that display's scale. |
| `tests/proxy.rs` | A wake from another thread ends a long wait early; `request_exit` from another thread stops the loop. |
| `tests/theme.rs` | The window's theme matches the registry value. |
| `tests/window_state.rs` | Decorations toggle the title bar and keep the client size; fullscreen covers the display and restores the size. |
| `tests/vsync.rs` | Yield points follow the display refresh without gaps. |
| `src/drop_target.rs` (unit tests) | The OLE drop target, using a fake `IDataObject`. |

The tests change real windows, so run them with nothing important in the foreground.

## Requirements

Windows 10 or later. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Open items and decisions: [todo.md](../todo.md)
- Core types and the event model: [tpt-window-core](../tpt-window-core/README.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
