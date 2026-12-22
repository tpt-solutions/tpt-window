# tpt-window-bevy

Bevy ECS integration for [tpt-window](../tpt-window). It puts the window, its input queue and
the event loop into a Bevy `World` as resources, and provides a system that pumps the loop once
per frame, so Bevy systems read window input the same way they read any other resource.

## Features

- `install` creates a window and event loop and inserts them, along with an input queue, into a
  `World`.
- `install_with` inserts a window and loop you have already created.
- `pump_system` runs the event loop once per schedule run and fills the input queue.
- Resources: `TptWindow` (the window), `TptInput` (the input queue) and `TptLoop` (the event loop,
  a non-send resource).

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

The event loop is a non-send resource, so the schedule must run on the thread that created the
loop. On Windows, the window is modal while the user drags or resizes it, so the schedule stops
running for that time.

## Versions

Built on `bevy_ecs` 0.16. Enable the `ecs` feature of `tpt-window-core` (done for you by this
crate) to get the resource types.

## Testing

```sh
cargo test -p tpt-window-bevy
```

The test uses the headless backend from `tpt-window-test-utils` and needs no display: a scripted
event reaches the input resource.

## Status

Pre-release. The integration is small, and the headless test covers the pump path. No example in
this repository runs it against a real window yet.

## Requirements

Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
