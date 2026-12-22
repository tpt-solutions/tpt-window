# tpt-window-winit-compat

A winit 0.30 style `ApplicationHandler` over tpt-window. If your application is written against
`winit::application::ApplicationHandler` and `EventLoop::run_app`, this crate lets you keep that shape: implement
the trait, create windows in `resumed`, and call `run_app`.

The loop is still tpt-window's. The windows, events and identifiers are tpt-window's own types, so the port is a
change of imports and a few call sites, not a new model.

## Contents

- [Quick start](#quick-start)
- [Callback order](#callback-order)
- [API reference](#api-reference)
- [Differences from winit](#differences-from-winit)
- [Porting checklist](#porting-checklist)
- [Status](#status)
- [Testing](#testing)
- [Requirements](#requirements)
- [Changes](#changes)
- [License](#license)

## Quick start

```rust,no_run
use tpt_window_winit_compat::{ActiveLoop, ApplicationHandler, run_app};
use tpt_window::{Window, WindowBuilder, WindowEvent, WindowId};

#[derive(Default)]
struct App { window: Option<Window> }

impl ApplicationHandler for App {
    fn resumed(&mut self, ctx: &mut ActiveLoop<'_>) {
        self.window = Some(ctx.create_window(WindowBuilder::new().with_title("app")).unwrap());
    }
    fn window_event(&mut self, ctx: &mut ActiveLoop<'_>, _id: WindowId, ev: WindowEvent) {
        if ev == WindowEvent::CloseRequested { ctx.exit(); }
    }
    fn about_to_wait(&mut self, _ctx: &mut ActiveLoop<'_>) { /* render */ }
}

run_app(&mut App::default()).unwrap();
```

## Callback order

1. `resumed`, once, before the first event.
2. `window_event`, once per event, in arrival order.
3. `about_to_wait`, after each batch of events, and on idle ticks at most every `IDLE_WAIT` (16 ms).
4. `exiting`, once, when the loop stops.

Yield points from tpt-window are not passed on. The handler sees only the events of the winit model.

## API reference

| Item | Purpose |
|------|---------|
| `run_app(&mut A) -> Result<(), WindowError>` | Runs the application until it exits. Takes the handler by mutable reference. |
| `ApplicationHandler` | The trait. `resumed`, `window_event`, `about_to_wait` and `exiting`. Each has a default that does nothing except `window_event`, which you implement. |
| `ActiveLoop<'a>` | The loop, passed to each callback. |
| `ActiveLoop::create_window(WindowBuilder) -> Result<Window, WindowError>` | Creates a window. Keep the returned `Window`; dropping it closes the window. |
| `ActiveLoop::set_control_flow(ControlFlow)` | Sets how the loop waits. |
| `ActiveLoop::control_flow() -> ControlFlow` | The current setting. |
| `ActiveLoop::exit()` | Stops the loop. |
| `ActiveLoop::proxy() -> EventLoopProxy` | A handle that wakes the loop, or stops it, from another thread. |
| `ControlFlow` | `Wait`, `Poll` and `WaitUntil(Instant)`. |
| `IDLE_WAIT` | 16 ms: the longest wait while idle, so `about_to_wait` keeps running. |
| `WindowBuilder`, `WindowEvent`, `WindowError`, `WindowId` | Re-exported from `tpt-window`. |

## Differences from winit

- **Windows are created with `ctx.create_window`** and returned as `tpt_window::Window`. Dropping the handle
  closes the window, as in tpt-window everywhere.
- **Control flow.** `ControlFlow` (`Wait`, `Poll`, `WaitUntil`) is set with `ctx.set_control_flow`, as in winit.
  With `Wait`, the loop still wakes at least every `IDLE_WAIT` (16 ms), so `about_to_wait` keeps running.
- **No user events.** Use `ctx.proxy()` to wake the loop or stop it from another thread. The proxy wakes the
  loop at once on Win32, and at the next idle tick elsewhere.
- **Types are tpt-window's.** `WindowEvent`, `WindowId` and `WindowBuilder` come from `tpt-window`, so some
  variants and fields differ from winit's. See [MIGRATION.md](../MIGRATION.md) for the event mapping.
- **Yield points are skipped.** tpt-window's per-frame `YieldPoint` events are not passed to the handler.
- **One fewer idle callback on exit (Windows).** After `ctx.exit()` is called in `about_to_wait`, winit runs
  `about_to_wait` once more before it stops; this layer stops at once. An application that counts idle ticks,
  or does work in `about_to_wait` after requesting exit, sees one fewer call. `tests/migration.rs` runs the
  same application on winit and on this layer and checks this difference.

## Porting checklist

1. Replace `winit::event_loop::EventLoop::run_app` with `tpt_window_winit_compat::run_app`.
2. Replace `winit::window::Window` and `WindowAttributes` with `tpt_window::Window` and `WindowBuilder`. Create
   windows through `ctx.create_window`.
3. Change `winit::event::WindowEvent` and `WindowId` imports to the `tpt_window` types. Match on the variants
   that exist in `tpt_window::WindowEvent` (see [MIGRATION.md](../MIGRATION.md)).
4. Move any `EventLoopProxy` use to `ctx.proxy()`. Replace user events with `WindowEvent::User` or your own
   channel.
5. Check code that counts `about_to_wait` calls around exit, because of the one-fewer difference above.
6. Run the application on each target you ship. Only Windows has been tested for this layer.

## Status

Pre-release. The migration test shows the same callbacks as winit on Windows, with the one documented difference
on exit. Other platforms have not been tested for this layer.

## Testing

```sh
cargo test -p tpt-window-winit-compat
```

| Test file | What it checks |
|-----------|----------------|
| `tests/run_app.rs` | `callbacks_run_in_order_and_exit_stops_the_loop`: the handler sees `resumed`, `window_event`, `about_to_wait` and `exiting` in order, and `exit` stops the loop. |
| `tests/migration.rs` | `ported_application_matches_winit_callbacks`: one application runs on winit 0.30 and on this layer, and the resumed, exit and window counts match, apart from the documented exit difference. |

Both tests need a display, and run on Windows only for now.

## Requirements

Minimum supported Rust version: **1.85** (edition 2024). Depends on `tpt-window`, not on winit. The winit crate is a
dev-dependency, used only by the migration test.

## Changes

See [CHANGELOG.md](CHANGELOG.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
