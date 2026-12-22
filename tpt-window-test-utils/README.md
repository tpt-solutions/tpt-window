# tpt-window-test-utils

A headless [tpt-window](../tpt-window) backend for tests, CI and fuzzing. It opens no OS window. Instead, the
test script injects events, and the code under test reads them back through the same `EventLoop` and
`EventQueue` that a real backend uses.

Use it to test code that consumes tpt-window events, on any machine, with no display server and no GPU.

## Contents

- [Installation](#installation)
- [Quick start](#quick-start)
- [API reference](#api-reference)
- [Frame-numbered runs](#frame-numbered-runs)
- [Recording and replay](#recording-and-replay)
- [Scenarios](#scenarios)
- [Property tests](#property-tests)
- [Assertions](#assertions)
- [What it is for](#what-it-is-for)
- [Limits](#limits)
- [Testing](#testing)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## Installation

```toml
[dev-dependencies]
tpt-window-test-utils = { git = "https://github.com/tpt-solutions/tpt-window" }
```

For property tests, enable the `proptest` feature (see [Property tests](#property-tests)).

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

`headless()` returns an `EventLoop` and a `HeadlessHandle`. The loop is the side your code drives. The handle
is the script side. They are separate values, so a test can inject events from one place and drive the loop
from another.

## API reference

Free functions:

| Item | Purpose |
|------|---------|
| `headless() -> (EventLoop, HeadlessHandle)` | A scripted event loop and its handle. |
| `replay(log: &[u8]) -> Result<(EventLoop, HeadlessHandle), LogError>` | A headless loop that replays a log recorded with `tpt-window-core`'s `Recorder`. |

`HeadlessHandle` methods:

| Method | Effect |
|--------|--------|
| `inject(window, event)` | Queues an event for the next `poll_events` or `step`. |
| `inject_at(frame, window, event)` | Queues an event for a given frame number. |
| `frame() -> u64` | The current frame number. |
| `exit_after(frame)` | Ends the loop after the given frame. |
| `set_monitors(Vec<MonitorInfo>)` | Sets the monitors the headless loop reports. |
| `captured_commands() -> Vec<(WindowId, WindowCommand)>` | The window commands the code under test sent, for assertions. |
| `reserve(additional)` | Pre-allocates space in the injection queue before a measured run. |

Modules and macros:

| Item | Purpose |
|------|---------|
| `scenarios` | Ready-made scripts: `dpi_change`, `two_monitors`, `move_to_display` and an `event` helper. |
| `strategies` (feature `proptest`) | Generators: `any_key` and `any_window_event`. |
| `assert_events!` | Asserts the events in a queue, in order. |

## Frame-numbered runs

Each `poll_events` or `step` is one frame. `inject_at(n, ...)` delivers an event on frame `n`, so a test can
script a sequence over time:

```rust
use tpt_window_core::*;
use tpt_window_test_utils::{assert_events, headless};

let (mut event_loop, handle) = headless();
let window = WindowBuilder::new().build(&event_loop).unwrap();
handle.inject_at(1, window.id(), WindowEvent::Focused(true));

let mut queue = EventQueue::with_capacity(16);
event_loop.set_emit_yield_points(false);
event_loop.poll_events(&mut EventSink::new(&mut queue)); // frame 0: nothing yet
assert_events!(queue, []);
event_loop.poll_events(&mut EventSink::new(&mut queue)); // frame 1
assert_events!(queue, [WindowEvent::Focused(true)]);
```

Turn yield points off with `set_emit_yield_points(false)` when a test does not care about frame boundaries.
Turn them on to check the frame contract (see [What it is for](#what-it-is-for)).

## Recording and replay

A session recorded with `tpt_window_core::record::Recorder` replays through `replay(log)`, with no window:

```rust,ignore
let (mut event_loop, handle) = tpt_window_test_utils::replay(&recorded_bytes)?;
// The loop now produces the recorded events, frame by frame.
```

This is how a bug seen in a real session becomes a regression test.

## Scenarios

`scenarios` holds scripts for common display situations, each a list of events scheduled on frames:

- `dpi_change`: a window's scale changes on a given frame, with its new physical inner size.
- `two_monitors()`: a monitor list for two displays, for use with `set_monitors`.
- `move_to_display`: a window moves to another display and reports the new scale and position.
- `event(window, event)`: builds one `Event` for a script.

## Property tests

With the `proptest` feature, `strategies` generates values for property tests:

```toml
[dev-dependencies]
tpt-window-test-utils = { git = "https://github.com/tpt-solutions/tpt-window", features = ["proptest"] }
```

- `any_key()` generates `KeyCode`s.
- `any_window_event()` generates `WindowEvent`s, which the codec round-trip test uses.

## Assertions

`assert_events!(queue, [ ... ])` checks the events in a queue against a list, in order. It is the usual way to
check what a frame delivered. For commands the code sent, use `captured_commands()` and compare the list.

## What it is for

- **Unit and integration tests** of code that handles `WindowEvent`s, with no display needed. This works on CI
  runners that have no GPU or desktop.
- **Yield-point contracts.** `tests/yield_sync.rs` checks the frame-boundary behaviour of `YieldPoint`: one
  yield per poll, numbered in order, after the OS events of its frame, present on `step` even when idle, and
  lost yields counted in `dropped()` as a gap in the frame numbers.
- **Event queue behaviour.** `tests/user_events.rs` checks that values sent from another thread arrive in
  order, and that a full queue keeps the rest for the next poll.
- **ECS resources.** `tests/ecs.rs` checks the window resource and the input queue, including that a full
  input queue counts the events it loses.
- **Strategy and scenario tests.** `tests/strategies.rs` checks that generated events survive the codec, and
  that DPI changes and a move to a second display are delivered on the right frame.
- **Replay tests.** Recorded sessions replay with `replay(log)`.

`examples/headless_test.rs` shows the pattern for testing application logic in CI: script the events, run the
loop frame by frame, and check what the application did.

## Limits

- It does not create a surface, so there is nothing to hand to a renderer.
- It does not model OS timing or real input devices. Input-device behaviour must be tested against the real
  backend, in the `tests/real_window.rs` files and the other backend tests in each `tpt-window-sys-*` crate.
- It delivers only the events you inject. It does not generate drag and drop, or IME composition, by itself.

## Testing

```sh
cargo test -p tpt-window-test-utils
cargo test -p tpt-window-test-utils --features proptest
cargo run -p tpt-window-test-utils --example headless_test
```

| Test file | What it checks |
|-----------|----------------|
| `tests/yield_sync.rs` | The yield-point contract. |
| `tests/user_events.rs` | Cross-thread user events and a full queue. |
| `tests/ecs.rs` | The ECS resources and input queue overflow. |
| `tests/strategies.rs` | Generated events through the codec, DPI change and display move (needs `proptest`). |

## Requirements

Minimum supported Rust version: **1.85** (edition 2024). Runs on every target, since it has no platform backend.

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Event model and queue: [tpt-window-core](../tpt-window-core/README.md)
- Design: [spec.txt](../spec.txt)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
