# tpt-window

Engine-first windowing, input and surface management for Rust.

`tpt-window` is the crate most applications should depend on. It re-exports the public types of
[`tpt-window-core`](../tpt-window-core), selects the platform backend for the compile target, and
adds two small conveniences: [`run`](#the-run-helper) and [`new_event_loop`](#api-reference). The
same code builds for Windows, macOS, Linux (X11 and Wayland) and the web (`wasm32`).

It is the windowing layer of the TPT AV Stack (tpt-nova, tpt-appfront, tpt-shell, tpt-archon),
but it has no dependency on those projects.

## Contents

- [Why tpt-window](#why-tpt-window)
- [Installation](#installation)
- [Quick start](#quick-start)
- [The event loop, step by step](#the-event-loop-step-by-step)
- [API reference](#api-reference)
- [Events](#events)
- [Input model](#input-model)
- [Window state](#window-state)
- [Cross-thread use](#cross-thread-use)
- [Rendering](#rendering)
- [Feature flags](#feature-flags)
- [Platform support](#platform-support)
- [Pitfalls](#pitfalls)
- [Examples](#examples)
- [Testing your application](#testing-your-application)
- [Architecture](#architecture)
- [Crates in this workspace](#crates-in-this-workspace)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## Why tpt-window

Most window libraries take over the program: you hand them a closure and they run `main`.
tpt-window does the opposite. It is built for engines and compositors that already own their frame
timing, so the caller decides when to read events and when to draw.

- **You own the main loop.** There is no `run(closure)` that takes over `main`. You call
  `poll_events` (or `step`) once per frame and drain the events.
- **No allocation on the event path.** Events go into a queue you allocate up front with
  `EventQueue::with_capacity`. The queue never grows, and a full queue is reported, not hidden.
- **Window state is data.** Size, scale factor, position, focus and visibility are cached
  snapshots, so reading them does not call into the OS. Setters are queued and applied on the next
  poll, so they are safe to call from any thread.
- **Explicit yield points.** Each step produces a `YieldPoint` event with a frame number. A caller
  can run local inference between frames and see from the numbers whether it missed a frame.
- **Permissive dependencies only.** The dependency tree is checked by `cargo-deny` in CI.
  Apache-2.0-only dependencies are banned; dual-licensed `MIT OR Apache-2.0` crates are accepted.

It is not a GUI toolkit (no widgets, layout or theming), not a compositor, and not a game
framework. It is also not a drop-in replacement for winit. See [Scope](../README.md#scope) at the
repository root.

## Installation

The crates are not on crates.io yet, so depend on the repository directly:

```toml
[dependencies]
tpt-window = { git = "https://github.com/tpt-solutions/tpt-window" }
```

Minimum supported Rust version: **1.85** (edition 2024).

No feature is enabled by default. See [Feature flags](#feature-flags) for the optional ones.

## Quick start

The smallest program that keeps a window open until it is closed:

```rust,no_run
use tpt_window::*;

fn main() {
    let mut event_loop = new_event_loop().expect("no windowing backend");
    let _window = WindowBuilder::new()
        .with_title("hello")
        .build(&event_loop)
        .expect("failed to create window");

    let mut queue = EventQueue::with_capacity(DEFAULT_CAPACITY);

    'main: loop {
        // You own the loop: poll, drain, update, render.
        let status = event_loop.poll_events(&mut EventSink::new(&mut queue));

        for ev in queue.drain() {
            if ev.event == WindowEvent::CloseRequested {
                break 'main;
            }
        }

        if status == PollStatus::Exit {
            break;
        }
    }
}
```

`new_event_loop()` picks the backend for the target. On Linux it uses Wayland when
`WAYLAND_DISPLAY` is set and the connection succeeds, and X11 otherwise. On a target with no
backend it returns `WindowError::Unsupported`.

For a short program that needs no loop of its own, see [the run helper](#the-run-helper).

## The event loop, step by step

Each iteration of your loop does four things:

1. **Poll.** `event_loop.poll_events(&mut EventSink::new(&mut queue))` asks the OS for pending
   events and writes them into `queue`. It never blocks. It returns `PollStatus::Events` when at
   least one OS event was delivered, `Idle` when nothing was pending, and `Exit` when the loop was
   asked to stop.
2. **Drain.** `queue.drain()` yields every event written since the last drain, oldest first. Each
   item is an `Event`, which carries the `WindowId` it belongs to and a `WindowEvent`.
3. **Update and render.** Your code runs here. Setters such as `window.set_title` take effect on
   the next poll, not immediately.
4. **Wait (optional).** If there is nothing to do, `event_loop.step(&mut sink, timeout)` blocks
   until an event arrives or the timeout expires. A `timeout` of `Duration::ZERO` makes `step`
   behave like `poll_events`. When a display paces your loop (vsync, a frame timer), pass
   `Duration::ZERO` so the wait does not add latency on top of the frame.

`queue.dropped()` counts the events lost because the queue was full. Check it during development.
A non-zero value means your loop is draining too slowly, or the queue is too small. See
[Events are queued, not lost silently](#events-are-queued-not-lost-silently).

## API reference

The facade re-exports these items from `tpt-window-core`. The core crate documents them in full.

### Creating a window and loop

| Item | Purpose |
|------|---------|
| `new_event_loop() -> Result<EventLoop, WindowError>` | Creates the event loop for the current target's backend. Call it on the thread that will own the window. |
| `WindowBuilder::new()` | Starts a window description with defaults. |
| `WindowBuilder::with_title`, `with_inner_size`, `with_min_size`, `with_max_size`, `with_position` | Initial geometry, in logical units. |
| `WindowBuilder::with_resizable`, `with_visible`, `with_decorations`, `with_transparent`, `with_vsync` | Initial appearance and behaviour. `with_transparent` is not implemented on Win32 (see the [Win32 known gaps](../tpt-window-sys-win32/README.md#known-gaps)). |
| `WindowBuilder::with_capability(token)` | Attaches a capability token. Used with the `archon` feature. |
| `WindowBuilder::build(&event_loop) -> Result<Window, WindowError>` | Creates the window. Dropping the `Window` closes it. |

### The loop

| Item | Purpose |
|------|---------|
| `EventLoop::poll_events(&mut EventSink) -> PollStatus` | Non-blocking pump. |
| `EventLoop::step(&mut EventSink, timeout) -> PollStatus` | Pump that waits up to `timeout` when nothing is pending. |
| `EventLoop::set_emit_yield_points(bool)` | Turns the per-step `YieldPoint` events on or off. |
| `EventLoop::available_monitors() -> Vec<MonitorInfo>` | Monitors known to the loop. |
| `EventLoop::proxy() -> EventLoopProxy` | A `Send` handle that wakes the loop from another thread. |
| `EventLoop::request_exit()` | Asks the loop to stop; the next poll returns `PollStatus::Exit`. |
| `PollStatus` | `Events`, `Idle` or `Exit`. |

### The queue

| Item | Purpose |
|------|---------|
| `EventQueue` | The caller-owned event queue. Create it with `EventQueue::with_capacity(n)`. |
| `EventQueue::drain()` | Iterates and removes every queued event. |
| `EventQueue::dropped()` | Count of events lost since the queue was created. |
| `EventSink` | The write side of the queue, passed to the poll functions. |
| `EventStatus` | `Accepted`, `BufferFull` or `Captured`. Seen when a sink is used directly. |
| `DEFAULT_CAPACITY` | The default queue size, in events. |
| `OverflowPolicy` | `DropNewest` (the default) or `DropOldest`, for `RingBuffer` users. |

### The window

| Item | Purpose |
|------|---------|
| `Window::id()` | The `WindowId` that events for this window carry. |
| `Window::size()`, `logical_size()`, `scale_factor()`, `position()` | Cached geometry. Reads do not call the OS. |
| `Window::is_focused()`, `is_visible()` | Cached state. |
| `Window::set_title`, `set_size`, `set_position`, `set_visible` | Queued setters. |
| `Window::set_min_size`, `set_max_size`, `set_resizable` | Size limits and resizing. |
| `Window::set_maximized`, `set_minimized`, `set_fullscreen`, `set_decorations`, `set_always_on_top` | Window state. |
| `Window::set_cursor_visible`, `set_cursor_grab` | Pointer behaviour. |
| `Window::set_icon` | Window icon, from an `Icon`. |
| `Window::set_ime_cursor_area` | Where an input method draws its candidate window. Used on Win32. |
| `Window::current_monitor()`, `theme()` | Monitor and light or dark theme. |
| `Window::request_redraw()` | Asks for a `RedrawRequested` event. |
| `Window::present_rgba(frame, width, height)` | Shows a top-down RGBA8 CPU frame. See [Rendering](#rendering). |
| `Window::raw_window_handle()`, `raw_display_handle()`, `surface_handle()` | Handles for a renderer. |

### Facade-only items

| Item | Purpose |
|------|---------|
| `run(builder, handler)` | Runs one window with a built-in loop. See [the run helper](#the-run-helper). |
| `Flow` | `Continue` or `Exit`, returned by the `run` handler. |
| `SurfaceTarget::new(&window)` | Borrows a window as a `raw-window-handle` target, so a renderer can create a surface without `unsafe`. |
| `prelude` | `use tpt_window::prelude::*;` brings in the names most programs need. |
| `archon` (feature) | The capability bridge. See [`tpt-window-archon`](../tpt-window-archon). |
| `gamepad` (feature) | Gamepad input. See [`tpt-window-gamepad`](../tpt-window-gamepad). |

### The run helper

For a program with one window and no frame timing of its own, `run` does the loop:

```rust,no_run
use tpt_window::prelude::*;

run(WindowBuilder::new().with_title("hello"), |_window, ev| {
    if ev.event == WindowEvent::CloseRequested { Flow::Exit } else { Flow::Continue }
})
.unwrap();
```

`run` is a convenience, and it has limits. It hides the queue and the wait, it handles one window,
and it returns when the handler returns `Flow::Exit`. The handler receives every event, including
`YieldPoint`s. For anything larger, write the loop yourself. The loop wakes at least every 100 ms
when nothing happens, and an event wakes it at once.

## Events

Every event is an `Event`: a `WindowId` and a `WindowEvent`. All of them are `Copy`, so they can be
queued and recorded without allocation. The main variants:

| Variant | When it arrives |
|---------|-----------------|
| `CloseRequested` | The user asked to close the window. The window stays open until you drop it, so you can veto a close. |
| `Destroyed` | The window has gone. |
| `Resized(PhysicalSize)` | The client area changed size. On Wayland this is how size changes arrive. |
| `Moved(PhysicalPosition)` | The window moved. |
| `ScaleFactorChanged { .. }` | The DPI scale changed, for example when moved to another monitor. |
| `Focused(bool)`, `Occluded(bool)` | Focus and occlusion. |
| `KeyboardInput { state, key_code, physical_key }` | A key went down or up (`state`). Held keys send further `Pressed` events. |
| `ModifiersChanged(ModifiersState)` | Shift, Control, Alt or Super changed. |
| `Ime(ImeEvent)` | Input-method text: `Preedit` while composing, `Commit` when text is final. |
| `CursorMoved`, `CursorEntered`, `CursorLeft` | Pointer position and whether it is over the window. |
| `MouseInput { .. }`, `MouseWheel { .. }` | Buttons and the wheel. |
| `Touch(TouchEvent)` | Touch contacts, with a `TouchPhase`. |
| `RawMouseMotion { .. }` | Unaccelerated motion, where the backend supports it. |
| `FileHovered`, `FileDropped`, `FileHoverCancelled` | Files dragged over the window and dropped on it. Paths arrive in chunks; `PathAssembler` rebuilds them. |
| `ThemeChanged(Theme)` | The system switched between light and dark. |
| `RedrawRequested` | The window needs a new frame. |
| `User(u64)` | A value sent with `EventLoopProxy::send_user`. |
| `YieldPoint { .. }` | Once per step, numbered. A gap in the numbers means a step was missed. |

`WindowEvent` is not `#[non_exhaustive]`, so a new variant is a breaking change before 1.0. Match
on the variants you use and add a `_ => {}` arm only if you want to ignore the rest on purpose.

### Events are queued, not lost silently

The caller's queue is drop-newest by default. When `push` is refused, the event is not discarded
at once. The backend keeps it in its own pending queue, which holds up to 4096 events and retries
on the next poll. Only when that pending queue overflows is its oldest event evicted, and each
eviction is counted in `queue.dropped()`.

In practice: a slow loop does not lose input immediately, and a loop that falls far behind loses
the oldest events first, and `dropped()` tells you it happened. Drain the queue every frame, and
treat a rising `dropped()` as a sign the loop is too slow.

## Input model

- **Keys have two codes.** `physical_key` is the position on the keyboard (`PhysicalKey`), the same
  on every layout. `key_code` is what the layout produces (`KeyCode`). Use `physical_key` for
  game controls and `key_code` for shortcuts and text commands.
- **Modifiers are events.** `ModifiersChanged` reports Shift, Control, Alt and Super. Track them
  from this event, not from the key events, so a modifier pressed before the window had focus is
  still known once it changes.
- **Held keys repeat.** On Win32, X11 and Wayland a held key sends repeated `Pressed` events. The
  repeat includes text, so a text field needs no separate repeat logic.
- **Text comes from `Ime`.** Use `ImeEvent::Commit` for text. Composition (`Preedit`) is implemented
  on Win32 only. The other backends deliver committed text.
- **`InlineText` and `ImeText`** are fixed-size buffers for building text without allocating.

## Window state

Reading state never calls the OS. `size()`, `scale_factor()`, `position()`, `is_focused()` and
`is_visible()` return the last value the backend reported.

Setters are different. `set_title`, `set_size`, `set_fullscreen` and the others queue a command and
return at once. The backend applies it on its next poll. So a setter followed by a read in the same
frame still shows the old value. Use the `Resized`, `Moved` and `Focused` events to learn the
outcome.

Some requests have no effect on some platforms. On Wayland, `set_size`, `set_position` and
`set_visible` are ignored, and so are resizable and always-on-top, because the protocol gives the
client no say. The root [feature matrix](../README.md#feature-status) says which feature works
where.

## Cross-thread use

`Window` setters may be called from any thread. The loop itself stays on the thread that created it,
because the window system requires that. To wake the loop from another thread, use the proxy:

```rust,ignore
let proxy = event_loop.proxy();
std::thread::spawn(move || {
    // ... work ...
    proxy.send_user(42); // arrives as WindowEvent::User(42)
});
```

`EventLoopProxy` also has `wake()`, which wakes the loop without sending a value, and
`request_exit()`, which asks the loop to stop from another thread. The proxy wakes a waiting `step`
at once on Win32. On the other backends the wake-up is seen at the next poll or idle tick.

## Rendering

There are three ways to draw, and each is a separate crate:

| Path | Crate | Platform |
|------|-------|----------|
| Direct3D 12 | [`tpt-window-dx12`](../tpt-window-dx12) | Windows |
| Vulkan 1.3 | [`tpt-window-vulkan`](../tpt-window-vulkan) | Windows, Linux |
| Metal | [`tpt-window-metal`](../tpt-window-metal) | macOS |
| CPU (RGBA8) | [`tpt-window-raster`](../tpt-window-raster), or `Window::present_rgba` directly | Win32, X11, Wayland, Cocoa |

`SurfaceTarget` lets a renderer that understands `raw-window-handle` create a surface from a
`Window` without `unsafe` code in your application.

`Window::present_rgba(frame, width, height)` takes top-down RGBA8 bytes that are not
premultiplied. The frame size is checked first; a mismatch returns `WindowError::InvalidFrame`. The
default implementation returns `WindowError::Unsupported`, so a backend opts in by overriding it.
The web backend does not implement it yet.

## Feature flags

| Feature | Effect |
|---------|--------|
| `ecs` | Re-exports `WindowResource` and `InputEventQueue` from `tpt-window-core` for ECS engines. |
| `archon` | Re-exports the capability bridge as `tpt_window::archon`. |
| `gamepad` | Re-exports gamepad input as `tpt_window::gamepad`. |

None is on by default. Enable one with `features = ["ecs"]` in your dependency.

## Platform support

| Target | Backend crate | Status |
|--------|---------------|--------|
| Windows (x86_64, i686) | `tpt-window-sys-win32` | Implemented and tested on a real desktop. Touch (down, move and lift) and raw mouse are tested. File drop reports hover and drop through OLE; a real drag from Explorer is not yet tested. Pen and transparency are not implemented. |
| macOS | `tpt-window-sys-cocoa` | Implemented, including close veto, cursor enter and leave, theme and CPU frames. Compile-checked and clippy-checked only; the CI test has not yet been seen passing. |
| Linux, X11 | `tpt-window-sys-x11` | Implemented, including key repeat and window state. The lifecycle test runs under Xvfb in CI. |
| Linux, Wayland | `tpt-window-sys-wayland` | Implemented, including key repeat and CPU frames. The test runs under headless Weston in CI. Not yet run on a desktop compositor. |
| Web (`wasm32-unknown-unknown`) | `tpt-window-sys-wasm` | Rendering checked in Edge with WebGPU. Pointer, wheel, keyboard, text and resize checked in Chromium. Firefox and Safari not checked. |
| Anything else | none | `new_event_loop()` returns `WindowError::Unsupported`. |

The per-feature detail, with the level of checking for each cell, is in the
[feature matrix](../README.md#feature-status).

## Pitfalls

Read these before you ship. They differ from most window libraries.

1. **Pass `Duration::ZERO` to `step` when a display paces the loop.** `step(timeout)` waits its full
   timeout when nothing happens. A non-zero timeout in a vsync-paced loop adds latency.
2. **Check `queue.dropped()`.** A growing count means the loop is slower than the input. Drain every
   frame, and size the queue for your worst frame.
3. **Windows stops the loop while the user drags or resizes.** The window is modal in that state,
   so your loop does not run until the drag ends. Anything that must keep animating during a
   resize needs its own timer on another thread, or a redraw triggered from the `Resized` event.
4. **On the web, drive the loop from `requestAnimationFrame`.** A browser cannot block, so `wait`
   behaves like `poll`. Calling `poll` from a tight `loop` freezes the page.
5. **On Wayland, do not assume a request took effect.** `set_size`, `set_position` and `set_visible`
   are ignored. Read `Resized` and `Moved` instead.
6. **Setters apply on the next poll.** Reading a value straight after setting it returns the old
   one.
7. **Keep the event loop on one thread.** Create it, poll it and drop it on the thread that owns the
   window. Setters and the `EventLoopProxy` are the parts meant for other threads.

## Examples

Each example opens a window. Set `TPT_EXAMPLE_SECONDS=5` to have it exit by itself.

| Example | Shows |
|---------|-------|
| `hello_window` | The smallest caller-owned loop. |
| `hello_run` | The same window with a loop written as a `run` function. |
| `event_dump` | Every event as it arrives, except per-frame yield points. Useful for checking a backend. |
| `input_state` | Held keys and mouse buttons, folded from the event stream. |
| `multi_window` | Two windows on one event loop and one queue. |
| `ime_text_field` | A text field fed by an input method: preedit printed, committed text appended. |
| `file_drop` | Paths of files dropped on the window, rebuilt with `PathAssembler`. Prints drops only; hover is reported on Windows. |
| `record_replay` | Records a session to a file, then replays it with no window. |
| `ecs_resource` (`ecs`) | A window and input queue kept as ECS resources. |
| `gamepad` (`gamepad`) | Gamepad buttons and sticks, which run without a window. |

```sh
cargo run -p tpt-window --example hello_window
cargo run -p tpt-window --example event_dump
cargo run -p tpt-window --example input_state
cargo run -p tpt-window --example multi_window
cargo run -p tpt-window --example hello_run
cargo run -p tpt-window --example ime_text_field
cargo run -p tpt-window --example file_drop
cargo run -p tpt-window --example record_replay
cargo run -p tpt-window --features ecs --example ecs_resource
cargo run -p tpt-window --features gamepad --example gamepad
```

## Testing your application

Do not test application logic against a real display. Use
[`tpt-window-test-utils`](../tpt-window-test-utils), which provides a headless backend. It injects
events, runs the loop frame by frame and captures the commands your code sent. It works on CI
runners that have no GPU or desktop. See that crate's README for the full API.

## Architecture

```text
your application
      │  poll_events / step, EventQueue, Window
      ▼
tpt-window (this facade)          selects the backend for the target
      │  re-exports
      ▼
tpt-window-core                   events, traits, queue, protocol (no unsafe, no OS calls)
      ▲  implements EventLoopBackend and WindowBackend
      │
tpt-window-sys-{win32,cocoa,x11,wayland,wasm}   OS message pumps and windows
tpt-window-test-utils                           headless backend for tests
```

The core crate holds all the types and never calls the OS. Each backend owns the unsafe FFI for
one platform and translates OS messages into `Event`s. The facade connects the two at compile
time, so your code depends only on the facade.

## Crates in this workspace

| Crate | Use it for |
|-------|------------|
| `tpt-window` | This facade. Start here. |
| `tpt-window-core` | Platform-agnostic types, traits, the event queue and the display protocol wire format. |
| `tpt-window-sys-*` | Platform backends. Normally used through this facade. |
| `tpt-window-test-utils` | A headless backend for tests, CI and fuzzing. |
| `tpt-window-gamepad` | Optional gamepad input over `gilrs`. |
| `tpt-window-archon` | Capability bridge to tpt-archon: signed input and a gated router. Works without tpt-archon. |
| `tpt-window-shm` | Shared-memory transport for the display protocol (Windows). |
| `tpt-window-memfd` | Shared-memory transport for the display protocol (Linux). |
| `tpt-window-server` | Display server side of the protocol: the session state machine. |
| `tpt-window-bevy` | Bevy ECS integration. |
| `tpt-window-winit-compat` | A winit 0.30 style `ApplicationHandler` for migrating apps. |
| `tpt-window-dx12`, `-vulkan`, `-metal` | GPU presentation helpers for each platform. |
| `tpt-window-raster` | CPU presentation through `present_rgba`. |

## Requirements

- Rust **1.85** or later, edition 2024.
- A windowing system at run time: Win32 on Windows, AppKit on macOS, X11 or Wayland on Linux, or a
  browser with a canvas on the web.
- Platform notes are in each backend's README.

## Documentation

- Migrating from winit 0.30: [MIGRATION.md](../MIGRATION.md), covering the event and window mapping
  and the known gaps.
- Design specification: [spec.txt](../spec.txt).
- Implementation status and open decisions: [todo.md](../todo.md).
- API docs: `cargo doc -p tpt-window --open`.
- Changes: [CHANGELOG.md](CHANGELOG.md).

## Testing

```sh
cargo test -p tpt-window
```

The facade's own test, `tests/surface_target.rs` (Windows only), checks that `SurfaceTarget`
exposes the Win32 window and display handles. Backend behaviour is tested in each `tpt-window-sys-*`
crate against a real desktop.

## Contributing

This project accepts issues only. Please open an issue for bugs, feature requests and questions at
<https://github.com/tpt-solutions/tpt-window/issues>. See [CONTRIBUTING.md](../CONTRIBUTING.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
