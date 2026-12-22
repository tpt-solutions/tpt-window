# tpt-window-bevy

Bevy ECS integration for [tpt-window](../tpt-window). It puts the window, its input queue and the event loop into
a Bevy `World` as resources, and provides a system that pumps the loop once per frame. Bevy systems then read
window input the same way they read any other resource.

## Contents

- [Installation](#installation)
- [Quick start](#quick-start)
- [API reference](#api-reference)
- [How the pieces fit together](#how-the-pieces-fit-together)
- [Threading](#threading)
- [Versions](#versions)
- [Status](#status)
- [Testing](#testing)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## Installation

```toml
[dependencies]
tpt-window-bevy = { git = "https://github.com/tpt-solutions/tpt-window" }
```

This crate depends on `bevy_ecs` 0.16 and enables the `ecs` feature of `tpt-window-core` for you.

## Quick start

```rust,ignore
use bevy_ecs::prelude::*;
use tpt_window::WindowBuilder;
use tpt_window_bevy::{TptInput, install, pump_system};

let mut world = World::new();
install(&mut world, WindowBuilder::new().with_title("app"))?;

let mut schedule = Schedule::default();
schedule.add_systems(pump_system);

loop {
    schedule.run(&mut world); // once per frame, on the thread that created the loop
    // Systems that read `TptInput` run in the same schedule.
}
```

## API reference

| Item | Purpose |
|------|---------|
| `install(&mut World, WindowBuilder) -> Result<(), WindowError>` | Creates a window and event loop, and inserts them and an input queue into the world. |
| `install_with(&mut World, EventLoop, Window)` | Inserts a window and loop you have already created. |
| `pump_system` | Runs the event loop once and fills the input queue. Add it to a schedule. |
| `TptWindow(pub WindowResource)` | The window, as a resource. |
| `TptInput(pub InputEventQueue)` | The input event queue, as a resource. Read it in your systems. |
| `TptLoop(pub EventLoop)` | The event loop, as a non-send resource. |

The wrapped types are the `ecs` resources from [`tpt-window-core`](../tpt-window-core/README.md). The fields are
public, so a system that needs the raw type can reach it.

## How the pieces fit together

1. `install` creates the window and loop, then inserts `TptWindow`, `TptInput` and `TptLoop`.
2. Each schedule run, `pump_system` polls the loop and writes the frame's events into `TptInput`.
3. Systems that run after `pump_system` read `TptInput`, for example to move a character or handle a close
   request. Use the same schedule ordering you would for any other input.

The loop is not a `Send` resource. `pump_system` takes it as `NonSendMut`, so it runs only on the thread that
owns the loop.

## Threading

The event loop is a non-send resource, so the schedule must run on the thread that created the loop. That is the
thread the window system requires. On Windows, the window is modal while the user drags or resizes it, so the
schedule stops running for that time.

## Versions

Built on `bevy_ecs` 0.16. Enable the `ecs` feature of `tpt-window-core` (done for you by this crate) to get the
resource types.

## Status

Pre-release. The integration is small, and the headless test covers the pump path. No example in this repository
runs it against a real window yet.

## Testing

```sh
cargo test -p tpt-window-bevy
```

The unit test in `src/lib.rs` uses the headless backend from `tpt-window-test-utils` and needs no display. A
scripted event reaches the input resource through `pump_system`.

## Requirements

Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Event model: [tpt-window-core](../tpt-window-core/README.md)
- Headless testing: [tpt-window-test-utils](../tpt-window-test-utils/README.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
