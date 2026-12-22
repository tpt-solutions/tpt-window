# tpt-window

Engine-first windowing, input and surface management for Rust.

`tpt-window` is the crate most users should depend on. It re-exports
[`tpt-window-core`](../tpt-window-core) and selects the platform backend for the
target at compile time, so the same code runs on Windows, macOS, Linux (X11 and
Wayland) and the web (`wasm32`).

It is the windowing layer of the TPT AV Stack (tpt-nova, tpt-appfront, tpt-shell,
tpt-archon), but it has no dependency on those projects.

## Why tpt-window

Most window libraries take over the program: you hand them a closure and they run
`main`. tpt-window does the opposite, and is built for engines and compositors that
already own their frame timing.

- **You own the main loop.** There is no `run(closure)` that takes over your
  `main`. You call `poll_events` (or `step`) once per frame and drain the events.
- **No allocation on the event path.** Events go into a queue you allocate up
  front with `EventQueue::with_capacity`. A full queue returns
  `EventStatus::BufferFull` and counts the drop; it never grows.
- **Window state is data.** Size, scale factor, position and focus are cached
  snapshots, so reading them does not call into the OS. Setters are queued and
  applied on the next poll, so they are safe to call from any thread.
- **Explicit AI-agent yield points.** Each step produces a `YieldPoint`, so a
  caller can run local inference between frames without losing display sync.
- **Permissive dependencies only.** The tree is checked by `cargo-deny` in CI.
  Apache-2.0-only dependencies are banned.

## Features

- Windows with a title, size limits, position, visibility, focus, decorations,
  fullscreen, maximize, minimize, always-on-top, window icons and cursor control.
- Keyboard input by physical position (`physical_key`) and by layout (`key_code`),
  with held-key repeat on Win32, X11 and Wayland.
- Mouse buttons, wheel, touch, raw mouse motion and modifier state.
- Text input, with IME composition and committed text (`ImeEvent`).
- Monitors, the current monitor, light and dark theme, and DPI scale changes.
- File drop, delivered as chunked paths that `PathAssembler` rebuilds.
- Cross-thread wake-up through `EventLoopProxy`.
- CPU frames through `Window::present_rgba`, for software rendering.
- Record and replay of an event stream, without a window.

Which of these works on which platform is listed in the
[feature matrix](../README.md#feature-status) at the repository root.

## Installation

The crates are not on crates.io yet, so depend on the repository directly:

```toml
[dependencies]
tpt-window = { git = "https://github.com/tpt-solutions/tpt-window" }
```

Minimum supported Rust version: **1.85** (edition 2024).

## Quick start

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
`WAYLAND_DISPLAY` is set and the connection succeeds, and X11 otherwise. On targets
with no backend it returns `WindowError::Unsupported`.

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
| `file_drop` | Paths of files dropped on the window, rebuilt with `PathAssembler`. |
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

## Things to know before you ship

Read these three points, which differ from most window libraries:

1. **You own the loop.** Call `poll_events` or `step` yourself. `step(timeout)` waits its full
   timeout when nothing happens, so when a display paces your loop, pass `Duration::ZERO`.
2. **Events go through a queue you own.** `queue.dropped()` counts every event lost on the way.
   Check it while you develop.
3. **Modifiers are events.** `WindowEvent::ModifiersChanged` reports Shift, Control, Alt and
   Super. Keys are reported by physical position (`physical_key`) and by layout (`key_code`).

Pitfalls: on Windows the window is modal while the user drags or resizes it, so your loop
stops. On the web the page must drive `poll` from `requestAnimationFrame`, because a browser
cannot block. Wayland ignores `SetSize`, `SetPosition` and `SetVisible`, so read the resulting
`Resized` and `Moved` events rather than assume a request took effect.

## Feature flags

| Feature   | Effect |
|-----------|--------|
| `ecs`     | Re-exports `WindowResource` and `InputEventQueue` from `tpt-window-core` for ECS engines. |
| `archon`  | Re-exports the capability bridge as `tpt_window::archon`. |
| `gamepad` | Re-exports gamepad input as `tpt_window::gamepad`. |

None is on by default.

## Platform support

| Target                       | Backend crate              | Status |
|------------------------------|----------------------------|--------|
| Windows (x86_64, i686)       | `tpt-window-sys-win32`     | Implemented and tested. Touch (down, move and lift) and raw mouse are tested. File drop reports hover and drop through OLE; a real drag is not yet tested. Pen and transparency are not implemented. |
| macOS                        | `tpt-window-sys-cocoa`     | Implemented, including close veto, cursor enter and leave, theme and CPU frames. Compile-checked only; the CI test has not yet been seen passing. |
| Linux, X11                   | `tpt-window-sys-x11`       | Implemented, including key repeat and window state. The lifecycle test runs under Xvfb in CI. |
| Linux, Wayland               | `tpt-window-sys-wayland`   | Implemented, including key repeat and CPU frames. The test runs under headless Weston in CI. Not yet run on a desktop compositor. |
| Web (`wasm32-unknown-unknown`) | `tpt-window-sys-wasm`    | Rendering checked in Edge with WebGPU. Pointer, wheel, keyboard, text and resize checked in Chromium. Firefox and Safari not checked. |
| Anything else                | none                       | `new_event_loop()` returns `WindowError::Unsupported`. |

Input method composition (`ImeEvent::Preedit`) is implemented on Win32 only. The other
backends deliver committed text through `ImeEvent::Commit`. Win32 also places the IME
candidate window with `Window::set_ime_cursor_area`; the other backends ignore that call.

Held keys send repeated `Pressed` events on Win32, X11 and Wayland.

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

## Testing

```sh
cargo test -p tpt-window
```

The facade's own test (`tests/surface_target.rs`, Windows only) checks that `SurfaceTarget`
exposes the Win32 window and display handles. Backend behaviour is tested in each
`tpt-window-sys-*` crate, against a real desktop. For application code, use [`tpt-window-test-utils`](../tpt-window-test-utils)
instead of a display.

## Documentation

- Migrating from winit 0.30: [MIGRATION.md](../MIGRATION.md), covering the event and window mapping and the known gaps.
- Design specification: [spec.txt](../spec.txt).
- Implementation status and open decisions: [todo.md](../todo.md).
- API docs: `cargo doc -p tpt-window --open`.
- Changes: [CHANGELOG.md](CHANGELOG.md).

## Scope

`tpt-window` is not a GUI toolkit (no widgets, layout or theming), not a
compositor, and not a game framework. It is also not a general-purpose
replacement for winit; it is aimed at engine and compositor workloads.

## Contributing

This project accepts issues only. Please open an issue for bugs, feature
requests and questions at <https://github.com/tpt-solutions/tpt-window/issues>.
See [CONTRIBUTING.md](../CONTRIBUTING.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
