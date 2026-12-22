# tpt-window-core

The platform-agnostic core of [tpt-window](../tpt-window): event and window types, the traits every
backend implements, a pre-allocated event queue, record and replay, and the version 1 display
protocol wire format.

Most applications should depend on [`tpt-window`](../tpt-window) instead. It re-exports everything in
this crate and adds the platform backend. Depend on `tpt-window-core` directly when you are writing
a backend, a test double, or an engine integration that must not pull in a platform backend.

## Contents

- [What it contains](#what-it-contains)
- [Event types](#event-types)
- [The event loop contract](#the-event-loop-contract)
- [The event queue in detail](#the-event-queue-in-detail)
- [Writing a backend](#writing-a-backend)
- [Recording, replay and taps](#recording-replay-and-taps)
- [Input and text types](#input-and-text-types)
- [Display protocol](#display-protocol)
- [Shared-memory frame ring](#shared-memory-frame-ring)
- [Capability types](#capability-types)
- [Features](#features)
- [Platform notes](#platform-notes)
- [Status and stability](#status-and-stability)
- [Testing](#testing)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## What it contains

- **Events** (`Event`, `WindowEvent`): all `Copy`, so they can be queued and recorded without
  allocation.
- **A caller-owned queue** (`EventQueue`, `EventSink`): storage you allocate up front. A full queue
  reports the refusal and never grows.
- **Backend traits** (`EventLoopBackend`, `WindowBackend`) for implementing a platform.
- **Window commands** (`WindowCommand`) applied on the loop thread during the next poll, so setters
  are safe from any thread.
- **Yield points** (`YieldPoint`) once per step, numbered, so a missed step shows as a gap.
- **Input model**: physical and layout key codes, modifier state, touch, raw mouse motion, and the
  held-key state folded from events.
- **Text**: `ImeEvent` with preedit and commit, and fixed-size inline text buffers.
- **Record and replay**, and a tap that observes messages as they pass.
- **Display protocol**: the version 1 wire format, a binary event codec, and `FrameRing` over shared
  memory.
- **Capability types** for gating access to windows, input and displays.
- **Optional ECS resources** behind the `ecs` feature.

## What is in here

| Module | Contents |
|--------|----------|
| `event` | `Event`, `WindowEvent`. All events are `Copy`. |
| `event_loop` | `EventLoop`, the per-thread pump, and the `YieldPoint` emitted once per step. |
| `window` | `Window` (cached state plus queued setters, `set_ime_cursor_area`, and CPU frames through `present_rgba`) and `WindowBuilder`. |
| `backend` | `EventLoopBackend` and `WindowBackend` traits, `WindowAttributes`, `PollStatus`. |
| `sink` | `EventQueue` (caller-owned storage), `EventSink` (the write side) and `EventStatus`. |
| `ring` | `RingBuffer` and `OverflowPolicy`. `DEFAULT_CAPACITY` is the default size. |
| `input` | `KeyCode`, `PhysicalKey`, `ElementState`, `MouseButton`, `MouseScrollDelta`, `ModifiersState`, `TouchEvent`, `TouchPhase`, `CursorGrab`, `GamepadId`. |
| `text` | `ImeEvent` (`Preedit`, `Commit`), `InlineText<N>`, and `ImeText`. |
| `dpi` | `PhysicalSize`, `LogicalSize`, `PhysicalPosition`, `LogicalPosition`, and the `Size` and `Position` enums. |
| `security` | `CapabilityToken`, `WindowScope`, `InputScope`, `DisplayScope`, `SurfaceHandle`. |
| `protocol` | Version 1 wire format for the display-server protocol: `Message`, `encode`, a length-checked `decode`, and `negotiate`. It has no transport. |
| `codec` | Binary wire codec for events and records. Decoding rejects bytes the encoder never writes. |
| `channel` | `RingMemory`, the trait for shared-memory regions, and `FrameRing` over it. |
| `keymap` | Layout key-code tables used by the backends. |
| `theme` | `Theme` (light or dark). |
| `monitor` | `MonitorInfo`. |
| `icon` | `Icon` and `IconError` for window icons. |
| `proxy` | `EventLoopProxy`, for waking the loop from another thread. |
| `record` | `Recorder`, `read_log` and the record log format. |
| `tap` | `Tap`, which observes display-protocol messages as they pass. |
| `ids` | `WindowId`. |
| `error` | `WindowError`, including `Unsupported` and `InvalidFrame`. |
| `ecs` (feature) | `WindowResource` and `InputEventQueue` for ECS engines. |

## Event types

`WindowEvent` is the enum of everything a window can report. The variants are listed in
[the facade's events section](../tpt-window/README.md#events), which is the public view of the same
type. A few details matter to backend authors:

- `Resized` and `Moved` carry physical units.
- `FileHovered`, `FileDropped` and `FileHoverCancelled` carry path chunks. `PathAssembler` joins
  them back into whole paths, so a path longer than one chunk is never split for the caller.
- `YieldPoint` is emitted by the loop, not by a backend, once per step, unless
  `set_emit_yield_points(false)` turns it off.
- `User(u64)` is the only variant a program sends to itself, through `EventLoopProxy::send_user`.

`WindowEvent` is not `#[non_exhaustive]`, so adding a variant is a breaking change before 1.0.
`WindowError`, `WindowCommand` and `KeyCode` are `#[non_exhaustive]`, so adding to those is not.

## The event loop contract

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

- `poll_events` never blocks. `step(sink, timeout)` blocks until an event arrives or the timeout
  expires. A `Duration::ZERO` timeout makes `step` the same as `poll_events`.
- `PollStatus` is `Events` when at least one OS event was delivered, `Idle` when nothing was pending,
  and `Exit` after `request_exit` or the platform asking the application to stop. Stop calling poll
  after `Exit`.
- Events are written into the queue you pass in. The core never allocates on that path.
- Each step emits a `YieldPoint` (numbered, with a drop count). A missed step shows up as a gap in
  the frame numbers.

## The event queue in detail

There are two queues, and it helps to know which is which.

**The caller's queue** (`EventQueue`, a `RingBuffer<Event>`) is the one you create with
`EventQueue::with_capacity(n)`. Its default overflow policy is `DropNewest`: a push onto a full queue
is refused, and the producer sees `EventStatus::BufferFull`. `dropped()` counts refusals and
evictions.

**The backend's pending queue** sits between the OS and your queue. It holds `PENDING_CAPACITY`
events (4096) and uses `DropOldest`. Each poll moves events from pending into the sink, oldest first,
and stops at the first refusal. Events the sink refuses stay in pending and are delivered on a later
poll, once you have drained your queue. Only when pending itself overflows is its oldest event
evicted, and that eviction is recorded in your queue's `dropped()` count.

So a full caller queue delays events rather than losing them, until the backend's pending queue
also fills. `EventSink::remaining()` tells a backend how much room is left, and
`EventSink::accepted_count()` reports how many events a poll delivered.

`EventSink::capture()` lets a caller ask the backend to stop delivering for the rest of the poll.
Pushes after a capture return `EventStatus::Captured`. The rest of the events stay pending.

## Writing a backend

A backend implements two traits:

- **`EventLoopBackend`** drives the OS message pump and writes events into the sink. It is wrapped by
  `EventLoop::with_backend`.
- **`WindowBackend`** owns one native window. It holds a `SharedWindowState` snapshot that the public
  `Window` reads without a system call. Setters are sent as `WindowCommand` values and applied on the
  loop thread during the next poll.
- `WindowBackend::present_rgba` takes a top-down RGBA8 frame for CPU rendering. Its default returns
  `WindowError::Unsupported`, so a backend opts in by overriding it. A mismatch between the frame
  length and its stated size is an `InvalidFrame` error, checked before the backend sees the bytes.

`WindowBackend` requires `Send + Sync`. The `RawWindowHandle` and `RawDisplayHandle` types, re-exported
from `raw-window-handle`, let a renderer create a surface from the window.

Rules a backend should follow, consistent with the existing backends:

1. Do all OS calls on the thread that created the loop. Other threads only queue commands.
2. Keep the `SharedWindowState` snapshot current on every event that changes size, position, focus,
   visibility, scale or theme, so reads stay free.
3. Push into the sink with `EventSink::push`, and on `BufferFull` keep the event pending. Do not drop
   it yourself.
4. Never allocate on the event path. Size the pending queue at construction.

## Recording, replay and taps

- **`Recorder`** writes events to a byte log with the magic `TPTREC01`. Call `record` for one event,
  or `record_queue` to drain a queue into the log. `into_bytes` or `as_bytes` gives the log.
- **`read_log`** parses a log back into `Vec<Event>`, rejecting a bad header or a malformed record.
- The record log is what `tpt-window-test-utils::replay` reads, so a recorded session runs with no
  window.
- **`Tap`** observes display-protocol `Message`s as they pass, keeping `TapEntry` records.
  `describe` and `describe_stream` produce readable traces, which helps when debugging a peer.

## Input and text types

- `KeyCode` is the layout-translated key. `PhysicalKey` is the key position. `key_tag` and
  `key_from_tag` convert `KeyCode` to and from the wire tag.
- `ModifiersState` holds the four modifier flags. The codec rejects any byte with bits outside them.
- `TouchEvent` carries a `TouchPhase`: `Started`, `Moved`, `Ended` or `Cancelled`.
- `ImeEvent` has `Enabled` and `Disabled`, which bracket an input method session, and two chunked
  variants. `Preedit { text, continued }` is the composition in progress. `Commit { text, continued }`
  is final text. `continued` is true when more chunks of the same preedit or commit follow.
- `InlineText<N>` stores up to `N` bytes of UTF-8 in place. `InlineText::take_chunk` copies as much of
  a string as fits without splitting a character, and returns the rest. File paths and IME text are
  delivered this way.
- `CursorGrab` is `None`, `Confined` or `Locked`. A backend applies the ones it supports.

## Display protocol

The `protocol` module defines version 1 of the display-server protocol. It is a wire format and a
state rule set. It has no transport. The transports are [`tpt-window-shm`](../tpt-window-shm) (Windows)
and [`tpt-window-memfd`](../tpt-window-memfd) (Linux), and the server-side state machine is
[`tpt-window-server`](../tpt-window-server).

- `PROTOCOL_VERSION` is `1`.
- `Message` has five variants: `Hello` and `Welcome` for the handshake, `SurfaceReady` when a window's
  surface exists, `FramePresented` for each frame, and `CloseWindow`.
- `encode(&Message, &mut Vec<u8>)` writes one message. `decode(&[u8])` returns the message and the
  number of bytes it used, or a `DecodeError`.
- `decode` refuses a declared length above `MAX_FRAME_LEN` (4096 bytes) and does not allocate for it.
  A peer cannot make the decoder reserve memory by sending a large length. The fuzz target checks
  this.
- `negotiate(client, server)` returns the common version, or a `NegotiateError`. Version 1 must match
  exactly.

Every decoder path is fuzzed. See the [fuzz crate](../fuzz).

## Shared-memory frame ring

`channel` provides a single-producer, single-consumer ring of protocol frames over any memory that
implements `RingMemory`. The ring logic is safe Rust. The memory is an OS mapping in production and a
`Vec` in tests. The ring keeps a header of `HEADER_LEN` (16) bytes in the region: the producer's
write count and the consumer's read count, as little-endian `u32`s that wrap modulo 2^32.

- `FrameRing::new(memory)` validates the header, or returns a `RingError`. `reset` sets it up once,
  by the side that created the memory.
- `push(&Message)` writes one frame. `pop()` reads one, or returns `Ok(None)` when the ring is empty.
- `capacity()` and `queued_bytes()` report the space and the backlog.
- `into_memory()` gives the memory back, for example to unmap it.

The ring treats the shared bytes as untrusted. A corrupt frame stops the consumer rather than
letting it read past the frame. The `frame_ring` fuzz target checks that.

## Capability types

`security` defines the scopes a holder can be granted:

- `WindowScope`, `InputScope` and `DisplayScope` describe what a token may touch.
- `CapabilityToken` is the value that carries a scope. `WindowBuilder::with_capability` attaches one
  to a window.
- `SurfaceHandle` is a reference to a surface a renderer owns.

These are data. Enforcing them is the job of [`tpt-window-archon`](../tpt-window-archon).

## Features

| Feature | Default | Effect |
|---------|---------|--------|
| `ecs` | off | Adds `ecs::WindowResource` and `ecs::InputEventQueue`. No extra dependencies. |

## Platform notes

- On `wasm32`, `Instant` is replaced by `web-time`, because `std::time::Instant` panics in the
  browser.
- The crate uses `#![forbid(unsafe_code)]`. All `unsafe` FFI lives in the backends, the shared-memory
  crates and the GPU helpers.
- `#![warn(missing_docs)]` is enabled, and the crate passes it with no suppressions.

## Status and stability

Pre-release (0.1.0). The `protocol` module is version 1 (`PROTOCOL_VERSION`). Its wire format is
covered by round-trip tests and fuzz targets, but it has no transport or peer in production use yet.

Stability, for the types a backend or application matches on:

| Type | Stability |
|------|-----------|
| `WindowEvent` | Not `#[non_exhaustive]`. A new variant is breaking until 1.0. |
| `WindowError`, `WindowCommand`, `KeyCode` | `#[non_exhaustive]`. New variants are additive. |
| `Message` (protocol) | Version 1 is fixed. Changes need a new version number. |

## Testing

```sh
cargo test -p tpt-window-core
cargo test -p tpt-window-core --features ecs
```

| Test file | What it checks |
|-----------|----------------|
| `tests/properties.rs` | Ring-buffer and event-queue behaviour under property tests. |
| `tests/rt_safety.rs` | An allocation-counting check that the event hot path makes no heap allocations. |
| `tests/codec_roundtrip.rs` | Wire-codec round trips for events and records. |

Unit tests in the source cover the channel, codec, DPI, event, icon, input, keymap, protocol, record,
ring, sink, tap and text modules. Miri runs the library tests in CI. The codec and protocol decoders
are fuzzed; the targets are in the workspace's [`fuzz/`](../fuzz) directory, and CI runs each for a
minute on nightly.

## Requirements

Minimum supported Rust version: **1.85** (edition 2024). No platform dependencies, apart from
`web-time` on `wasm32`.

## Documentation

- Rustdoc: `cargo doc -p tpt-window-core --open`
- Changes: [CHANGELOG.md](CHANGELOG.md)
- Design: [spec.txt](../spec.txt)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
