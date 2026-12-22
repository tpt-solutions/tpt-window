# tpt-window-core

The platform-agnostic core of [tpt-window](../tpt-window): event and window types,
the traits that every backend implements, a pre-allocated event queue, and the
version 1 display protocol wire format.

Most applications should depend on [`tpt-window`](../tpt-window) instead, which
re-exports everything in this crate and adds the platform backend. Depend on
`tpt-window-core` directly when you are writing a backend, a test double, or an
engine integration that must not pull in a platform backend.

## Features

- **Events** (`WindowEvent`, `Event`): all `Copy`, so they can be queued and recorded
  without allocation.
- **Caller-owned queue** (`EventQueue`, `EventSink`): storage you allocate up front. A full
  queue counts the drop instead of growing.
- **Backend traits** (`EventLoopBackend`, `WindowBackend`) for implementing a platform.
- **Window commands** applied on the loop thread during the next poll, so setters are safe
  from any thread.
- **Yield points** (`YieldPoint`) once per step, numbered, so a missed step shows as a gap.
- **Input model**: physical and layout key codes, modifier state, touch, raw mouse motion and
  the held-key state folded from events.
- **Text**: `ImeEvent` with preedit and commit, and fixed-size inline text buffers.
- **Record and replay**, and a tap that observes events as they pass.
- **Display protocol**: the version 1 wire format, a binary event codec, and `FrameRing`
  over shared memory.
- **Capability types** for gating access to windows, input and displays.
- **Optional ECS resources** behind the `ecs` feature.

## What is in here

| Module          | Contents |
|-----------------|----------|
| `event`         | `Event`, `WindowEvent`. All events are `Copy`. |
| `event_loop`    | `EventLoop`, the per-thread pump, and the `YieldPoint` emitted once per step. |
| `window`        | `Window` (cached state plus queued setters, including `set_ime_cursor_area`, and CPU frames through `present_rgba`) and `WindowBuilder`. |
| `backend`       | `EventLoopBackend` and `WindowBackend` traits, `WindowAttributes`, `PollStatus`. |
| `sink`          | `EventQueue` (caller-owned storage) and `EventSink` (the write side). |
| `ring`          | `RingBuffer` and `OverflowPolicy`. `DEFAULT_CAPACITY` is the default size. |
| `input`         | `KeyCode`, `PhysicalKey`, `ElementState`, `MouseButton`, `MouseScrollDelta`, `TouchEvent`, `TouchPhase`, `GamepadId`. |
| `text`          | `ImeEvent` (`Preedit`, `Commit`), plus fixed-size inline text buffers. |
| `dpi`           | `PhysicalSize`, `LogicalSize`, `PhysicalPosition`, `LogicalPosition`. |
| `security`      | `CapabilityToken`, `WindowScope`, `InputScope`, `DisplayScope`, `SurfaceHandle`. |
| `protocol`      | Version 1 wire format for the display-server protocol: `Message`, `encode`, a length-checked decoder, and `negotiate`. It has no transport. |
| `codec`         | Binary wire codec for events. Decoding rejects bytes the encoder never writes, and has a round-trip test. |
| `channel`       | `RingMemory`, the trait for shared-memory regions, and `FrameRing` over it. |
| `keymap`        | Layout key-code tables used by the backends. |
| `theme`         | `Theme` (light or dark). |
| `monitor`       | `MonitorInfo`. |
| `icon`          | `Icon` and `IconError` for window icons. |
| `proxy`         | `EventLoopProxy`, for waking the loop from another thread. |
| `record`, `tap` | Record events to a log and replay them; observe events as they pass. |
| `ids`           | `WindowId`. |
| `error`         | `WindowError`, including `Unsupported` and `InvalidFrame`. |
| `ecs` (feature) | `WindowResource` and `InputEventQueue` for ECS engines. |

## Event loop contract

```rust,ignore
use tpt_window_core::*;

let mut queue = EventQueue::with_capacity(1024);
loop {
    let mut sink = EventSink::new(&mut queue);
    if event_loop.poll_events(&mut sink) == PollStatus::Exit {
        break;
    }
    for ev in queue.drain() {
        // handle ev.event
    }
}
```

- `poll_events` never blocks. `step(timeout)` blocks until an event arrives or the
  timeout expires.
- Events are written into the queue you pass in. The core never allocates on that
  path.
- When the queue is full, `EventStatus::BufferFull` is returned and a drop counter
  is incremented. Whether to drop the newest or oldest is a consumer policy
  (`OverflowPolicy`).
- Each step emits a `YieldPoint` (numbered, with a drop count). A missed yield shows
  up as a gap in the frame numbers.

## Writing a backend

A backend implements two traits:

- `EventLoopBackend` drives the OS message pump and writes events into the sink.
- `WindowBackend` owns one native window. It holds a `SharedWindowState` snapshot
  that the public `Window` reads without a syscall. Setters are sent as
  `WindowCommand` values and applied on the loop thread during the next poll.
- `WindowBackend::present_rgba` takes a top-down RGBA8 frame for CPU rendering. Its default
  returns `WindowError::Unsupported`, so a backend opts in by overriding it.

`WindowBackend` requires `Send + Sync`. The `RawWindowHandle` and
`RawDisplayHandle` re-exported from `raw-window-handle` let a renderer create a
surface from the window.

## Features

| Feature | Default | Effect |
|---------|---------|--------|
| `ecs`   | off     | Adds `ecs::WindowResource` and `ecs::InputEventQueue`. |

## Platform notes

- On `wasm32`, `Instant` is replaced by `web-time`, because `std::time::Instant`
  panics in the browser.
- The crate uses `#![forbid(unsafe_code)]`. All `unsafe` FFI lives in the
  backends.
- `#![warn(missing_docs)]` is enabled, and the crate passes it with no suppressions.
- The display protocol decodes frames without allocating from the declared length, so
  a peer cannot make the decoder reserve memory by sending a large length.

## Status

Pre-release (0.1.0). The `protocol` module is version 1 (`PROTOCOL_VERSION`). Its wire format
is covered by round-trip tests and fuzz targets, but it has no transport or peer yet.
`WindowError`, `WindowCommand` and `KeyCode` are `#[non_exhaustive]`, so new variants are
additive. `WindowEvent` is not, so adding a variant is a breaking change until 1.0.

## Testing

```sh
cargo test -p tpt-window-core
cargo test -p tpt-window-core --features ecs
```

The tests cover ring-buffer and event-queue behaviour under property tests
(`tests/properties.rs`) and an allocation-counting check that the event hot path makes no heap
allocations (`tests/rt_safety.rs`). Wire-codec round trips are in `tests/codec_roundtrip.rs`.
The codec and protocol decoders are also fuzzed; the targets are in the workspace's `fuzz/`
directory and CI runs each for a minute on nightly. Miri runs the library tests in CI.

## Requirements

Minimum supported Rust version: **1.85** (edition 2024). No platform dependencies.

## Documentation

- Rustdoc: `cargo doc -p tpt-window-core --open`
- Changes: [CHANGELOG.md](CHANGELOG.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
