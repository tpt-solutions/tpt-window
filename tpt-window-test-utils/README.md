# tpt-window-test-utils

A headless [tpt-window](../tpt-window) backend for tests, CI and fuzzing. It opens no OS window.
Instead, the test script injects events, and the code under test reads them back through the same
`EventLoop` and `EventQueue` that a real backend uses.

Use it to test code that consumes tpt-window events, without a display server.

## Features

- `headless()` returns an event loop and a handle that scripts it.
- `HeadlessHandle::inject`, `inject_at` and `reserve` for scripted and pre-allocated events.
- Frame-numbered runs with `frame`, `exit_after` and `set_monitors`.
- `captured_commands()` returns the window commands the code under test sent, for assertions.
- `replay(log)` runs a recorded session from `tpt-window-core`'s `record` module.
- `scenarios`: ready-made scripts for a DPI change, two monitors, and moving a window to another
  display.
- An optional `proptest` feature with strategies that generate window events.

## Installation

```toml
[dev-dependencies]
tpt-window-test-utils = { git = "https://github.com/tpt-solutions/tpt-window" }
```

## Quick start

```rust
use tpt_window_core::*;
use tpt_window_test_utils::headless;

let (mut event_loop, handle) = headless();
let window = WindowBuilder::new().build(&event_loop).unwrap();
handle.inject(window.id(), WindowEvent::CloseRequested);

let mut queue = EventQueue::with_capacity(16);
event_loop.poll_events(&mut EventSink::new(&mut queue));
assert_eq!(queue.pop().unwrap().event, WindowEvent::CloseRequested);
```

`headless()` returns an `EventLoop` and a `HeadlessHandle`. The handle is the script side:

| Method                    | Effect |
|---------------------------|--------|
| `inject(window, event)`   | Queues an event for the next `poll_events` or `step`. |
| `inject_at(frame, window, event)` | Queues an event for a given frame number, for scripted runs. |
| `frame()`                 | Returns the current frame number. |
| `exit_after(frame)`       | Ends the loop after the given frame. |
| `set_monitors(monitors)`  | Sets the monitors the headless loop reports. |
| `captured_commands()`     | Returns the window commands the code under test sent, for assertions. |
| `reserve(additional)`     | Pre-allocates space in the injection queue before a measured run. |

Because the handle and the loop are separate values, a test can inject events from one place and
drive the loop from another.

## What it is for

- **Unit and integration tests** of code that handles `WindowEvent`s, with no display needed.
  This works on CI runners that have no GPU or desktop.
- **Yield-point contracts.** `tests/yield_sync.rs` checks the frame-boundary behaviour of
  `YieldPoint`: one yield per poll, the last one in each batch, numbered in order, and lost
  yields counted in `dropped()`.
- **Property tests**, with the `proptest` feature (`tests/strategies.rs`).
- **Replay tests.** A session recorded with `tpt-window-core`'s `record` module replays through
  `replay(log)`, with no window.

`examples/headless_test.rs` shows the pattern for testing application logic in CI: script the
events, run the loop frame by frame, and check what the application did.

## Limits

- It does not create a surface, so there is nothing to hand to a renderer.
- It does not model OS timing or real input devices. Input-device behaviour must be tested
  against the real backend (see the `tests/real_window.rs` files in each `tpt-window-sys-*`
  crate).

## Features (Cargo)

| Feature    | Effect |
|------------|--------|
| `proptest` | `strategies` module: generators for window events, for property tests. |

## Testing

```sh
cargo test -p tpt-window-test-utils
cargo test -p tpt-window-test-utils --features proptest
cargo run -p tpt-window-test-utils --example headless_test
```

## Requirements

Minimum supported Rust version: **1.85** (edition 2024). Runs on every target, since it has no
platform backend.

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Design: [spec.txt](../spec.txt)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
