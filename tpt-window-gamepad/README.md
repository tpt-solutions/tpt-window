# tpt-window-gamepad

Optional gamepad input for [tpt-window](../tpt-window), built on [`gilrs`](https://crates.io/crates/gilrs) 0.11.

Gamepads are kept out of the windowing layer on purpose. Controller input is a separate stream from window
events, and this crate adds no dependencies to `tpt-window` itself. Events use tpt-window's own types, so your
code never imports `gilrs`.

## Contents

- [Features](#features)
- [Quick start](#quick-start)
- [Events](#events)
- [Buttons and axes](#buttons-and-axes)
- [Ids](#ids)
- [Platform support](#platform-support)
- [Status](#status)
- [Testing](#testing)
- [Requirements](#requirements)
- [Changes](#changes)
- [License](#license)

## Features

- A non-blocking `Gamepads::poll` that appends the changes since the last call to a `Vec` you own.
- Connection events, so you know when a pad appears or goes away.
- Button and axis events, with this crate's own `GamepadButton` and `GamepadAxis` enums.
- Stable `GamepadId`s: a gilrs device maps to a sequential id on first sight, and an id is not reused while the
  program runs.

## Quick start

```toml
[dependencies]
tpt-window-gamepad = { git = "https://github.com/tpt-solutions/tpt-window" }
```

```rust,no_run
use tpt_window_gamepad::{GamepadEvent, Gamepads};

let mut pads = Gamepads::new().expect("gamepad backend");
let mut events = Vec::new();

for _frame in 0..600 {
    pads.poll(&mut events); // call once per frame; never blocks
    for ev in events.drain(..) {
        if let GamepadEvent::Button { button, pressed: true, .. } = ev {
            println!("pressed {button:?}");
        }
    }
    // ...update and render here, then wait for the next frame.
}
```

Reuse the `Vec` across frames so it is not reallocated every frame.

The `gamepad` example in the facade crate (run with `--features gamepad`) does the same thing through
`tpt-window`'s re-export.

## API reference

| Item | Purpose |
|------|---------|
| `Gamepads::new() -> Result<Gamepads, GamepadError>` | Starts the gamepad backend. Fails if the backend cannot start. |
| `Gamepads::poll(&mut self, out: &mut Vec<GamepadEvent>)` | Appends every change since the last call to `out`. Never blocks. |
| `GamepadEvent` | One change: connection, disconnection, button or axis. `#[non_exhaustive]`. |
| `GamepadButton` | Face, shoulder, trigger, stick, D-pad, menu buttons and `Other`. |
| `GamepadAxis` | Left and right stick axes, triggers, D-pad axes and `Other`. |
| `GamepadId` | Re-exported from `tpt-window-core`. |
| `GamepadError` | Returned when the backend cannot start. Implements `Display`. |

## Events

`GamepadEvent` is `#[non_exhaustive]`:

| Variant | Meaning |
|---------|---------|
| `Connected(GamepadId)` | A pad was plugged in. |
| `Disconnected(GamepadId)` | A pad was unplugged. Its id is not reused while the program runs. |
| `Button { id, button, pressed }` | A button went down (`pressed: true`) or up. |
| `Axis { id, axis, value }` | An axis moved to `value` (`f32`). |

Match on the variants you use, and add `_ => {}` for the rest. More variants can be added without a breaking
change.

## Buttons and axes

`GamepadButton` uses names from the standard layout: `South`, `East`, `North`, `West` for the face buttons,
`LeftTrigger` and `LeftTrigger2` (and the right-hand pair) for the shoulders, `Select`, `Start`, `Mode`,
`LeftThumb`, `RightThumb`, and the four `DPad` directions. `Other` covers anything the mapping does not name.

`GamepadAxis` covers `LeftStickX`, `LeftStickY`, `RightStickX`, `RightStickY`, the two `Z` axes for the
triggers, `DPadX` and `DPadY`, and `Other`.

The names follow the standard layout that `gilrs` maps devices onto. A button or axis the mapping does not name
is reported as `Other`.

## Ids

`GamepadId` is a sequential number assigned the first time a device is seen. An id is not reused while the
program runs (see `Disconnected`), so a stored id is never reassigned to a different pad.

## Platform support

The backend is whatever `gilrs` supports:

- **Windows**: compiles and clippy-clean. Unit tests pass.
- **Linux**: needs the `libudev` development package at build time (`libudev-dev` on Debian and Ubuntu). CI
  installs it.
- **macOS**: compiles and clippy-clean.

No real controller has been tested yet, so treat device behaviour as unverified.

## Status

Pre-release. The event model and id handling are covered by unit tests. Device behaviour, such as hot-plug timing
and axis dead zones, depends on the controller and has not been checked on hardware.

## Testing

```sh
cargo test -p tpt-window-gamepad
```

The unit tests in `src/lib.rs` run without a physical controller.

## Requirements

Minimum supported Rust version: **1.85** (edition 2024). On Linux, the build needs `libudev`.

## Changes

See [CHANGELOG.md](CHANGELOG.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
