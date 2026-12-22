# tpt-window-sys-cocoa

The macOS backend for [tpt-window](../tpt-window). It drives AppKit through
[`objc2`](https://crates.io/crates/objc2) and [`objc2-app-kit`](https://crates.io/crates/objc2-app-kit),
and supplies the AppKit implementation of the `EventLoopBackend` and `WindowBackend` traits from
[tpt-window-core](../tpt-window-core).

> **Status: compiled and clippy-checked for macOS, not yet run on a Mac.** Treat every behaviour
> below as unverified until the CI test has passed.

Most applications should use the facade, which selects this backend on macOS:

```toml
[dependencies]
tpt-window = { git = "https://github.com/tpt-solutions/tpt-window" }
```

This crate compiles only for macOS. On other platforms it is empty. The public surface is
`new_event_loop()`, which returns the facade's `EventLoop`; windows are used through
`tpt_window::Window`.

## Contents

- [Features](#features)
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

- **Windows** with title, size, minimum and maximum size, position, focus, visibility, decorations,
  fullscreen, maximize and minimize.
- **Keyboard** by physical key code and by layout, mouse buttons, the wheel and text.
- **Close veto.** The close button reports `CloseRequested` and keeps the window open, so the
  application decides by dropping its window.
- **Cursor enter and leave**, from a tracking area on the content view.
- **Theme** from `NSAppearance`, reported as `ThemeChanged`.
- **Redraw.** `RedrawRequested` comes from `drawRect:` on a content view subclass.
- **CPU frames.** `Window::present_rgba` keeps the latest frame and draws it as a `CGImage` in
  `drawRect:`.
- **Window state setters** for minimum and maximum size, resizable, maximize, minimize, decorations
  (`styleMask`) and fullscreen (`toggleFullScreen`). These are compile-checked only.

## How it works

- **Main thread.** AppKit runs on the thread that created the `EventLoop`. `MainThreadMarker` enforces
  this in the types. Other threads can only queue commands, which are applied on the next poll.
- **Input.** The backend pumps `NSEvent`s, translates them into tpt-window events, and forwards each
  event to `NSApplication::sendEvent`, so AppKit keeps its normal behaviour.
- **The one custom view.** The content view is the only `NSView` subclass. It reports `drawRect:` as
  `RedrawRequested` and holds the latest CPU frame to draw.
- **Close.** A window delegate turns `windowShouldClose:` into `CloseRequested` and returns no, so the
  window stays open. The application closes the window by dropping it, as on Win32 and Wayland.
- **Cursor tracking.** A tracking area covering the whole content view (`InVisibleRect`) produces
  `CursorEntered` and `CursorLeft` from `mouseEntered:` and `mouseExited:`.
- **Setters.** Window setters are applied on poll, as on the other backends.
- **Key mapping.** F13 to F20 are mapped. The keypad Clear key is reported as `NumLock`.

## Behaviour to know about

- **The loop runs on the main thread.** Create the event loop, poll it and drop it on the main thread.
  `MainThreadMarker` is how the crate enforces this.
- **Close does not destroy the window.** The `CloseRequested` event is the only signal. If you want the
  window to close, drop it.
- **CPU frames are drawn in `drawRect:`.** `present_rgba` stores the latest frame, and the content view
  draws it when AppKit redraws. The stored frame is drawn again on any later redraw.
- **Media keys are not read.** Media and volume keys arrive as system events, which this backend does
  not read yet. They report `Unidentified`.

## Platform support

- macOS only. Builds with the Apple targets and is clippy-checked for `aarch64-apple-darwin`.
- The test is advisory in CI: the job runs `tests/real_window.rs` on `macos-latest` with
  `continue-on-error`, until it passes once.

## Status

Compiled and clippy-checked for macOS, but not yet run on a Mac. The CI job for
`tests/real_window.rs` is advisory until it passes once, so a failure does not block merges.
Treat macOS behaviour as unverified.

## Known gaps

- **No IME.** Composition (`ImeEvent::Preedit`) is not started. Committed text is delivered.
- **Media and volume keys** arrive as system events, which this backend does not read yet. They report
  `Unidentified`.
- **F21 to F24** are not mapped, and most keyboards do not have them. F13 to F20 and Clear are mapped.
- **Retina scale** is taken from what AppKit reports. It has not been checked on a Retina display in
  this repository. See the cross-platform DPI item in [todo.md](../todo.md).
- **CPU frames** use `CGImage`, which is compile-checked only.
- **CPU frame dependencies.** `objc2-core-graphics` and `objc2-core-foundation` were added for the
  frame path and have only been compile-checked.

## Testing

```sh
cargo test -p tpt-window-sys-cocoa
```

Run this on a Mac. On other platforms the crate is empty and the command does nothing useful.

| Test file | What it checks |
|-----------|----------------|
| `tests/real_window.rs` | `window_lifecycle`: a window is created, receives its events and is closed. |

`tests/real_window.rs` sets `harness = false` in `Cargo.toml`, because AppKit must be driven from the
process main thread, which libtest does not provide. It has its own `main`.

## Requirements

macOS. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Open items: [todo.md](../todo.md)
- Event model and queue: [tpt-window-core](../tpt-window-core/README.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
