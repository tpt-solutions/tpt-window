# tpt-window-sys-cocoa

The macOS backend for [tpt-window](../tpt-window). It drives AppKit through
[`objc2`](https://crates.io/crates/objc2) and [`objc2-app-kit`](https://crates.io/crates/objc2-app-kit).

Most applications should use the facade, which selects this backend on macOS:

```toml
[dependencies]
tpt-window = { git = "https://github.com/tpt-solutions/tpt-window" }
```

This crate compiles only for macOS. On other platforms it is empty.

## Features

- Windows with title, size, min and max size, position, focus, visibility, decorations,
  fullscreen, maximize and minimize.
- Keyboard by physical key code and layout, mouse buttons, the wheel and text.
- Close veto: the close button reports `CloseRequested` and keeps the window open, so the
  application decides by dropping its window.
- Cursor enter and leave, from a tracking area on the content view.
- Theme from `NSAppearance`, reported as `ThemeChanged`.
- `RedrawRequested` from `drawRect:`.
- CPU frames: `Window::present_rgba` keeps the latest frame and draws it as a `CGImage`.

## How it works

- **Main thread.** AppKit runs on the thread that created the `EventLoop`, which is enforced with
  `MainThreadMarker`. Other threads can only queue commands, which are applied on the next poll.
- **Input.** The backend pumps `NSEvent`s, translates them into tpt-window events, and then
  forwards each event to `NSApplication::sendEvent`. AppKit keeps its normal behaviour. The one
  custom `NSView` subclass only reports `drawRect:` and holds the latest CPU frame.
- **Close.** A window delegate turns `windowShouldClose:` into `CloseRequested` and keeps the
  window open. The application closes the window by dropping it, as on Win32 and Wayland.
- **Setters.** Window setters are applied on poll, as on the other backends.

## Platform support

- macOS only. Builds with the Apple targets and is clippy-checked for `aarch64-apple-darwin`.

## Status

Compiled and clippy-checked for macOS, but not yet run on a Mac. The CI job for
`tests/real_window.rs` runs on `macos-latest` and is advisory (`continue-on-error`) until it
passes once. Treat macOS behaviour as unverified.

## Known gaps

- **No IME.** Composition (`ImeEvent::Preedit`) is not started. Committed text is delivered.
- **Media and volume keys** arrive as system events, which this backend does not read yet. They
  report `Unidentified`.
- **F21–F24 and the keypad Clear key** are not on every keyboard. F13–F20 and Clear (as
  `NumLock`) are mapped.
- **No DPI verification on Retina displays** beyond the scale factor AppKit reports. See the
  cross-platform DPI item in [todo.md](../todo.md).

## Testing

```sh
cargo test -p tpt-window-sys-cocoa
```

`tests/real_window.rs` uses `harness = false` in `Cargo.toml`, because AppKit must be driven from
the process main thread, which libtest does not provide. It has its own `main`.

## Requirements

macOS. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Open items: [todo.md](../todo.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
