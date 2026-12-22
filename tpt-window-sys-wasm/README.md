# tpt-window-sys-wasm

The web backend for [tpt-window](../tpt-window). It targets `wasm32-unknown-unknown` and uses
[`web-sys`](https://crates.io/crates/web-sys) and `wasm-bindgen`. Each window is a `<canvas>` element,
and the backend supplies the web implementation of the `EventLoopBackend` and `WindowBackend` traits
from [tpt-window-core](../tpt-window-core).

Most applications should use the facade, which selects this backend on `wasm32`:

```toml
[dependencies]
tpt-window = { git = "https://github.com/tpt-solutions/tpt-window" }
```

The public surface is `new_event_loop()`, which returns the facade's `EventLoop`, and the `WebWindow`
type. Windows are used through `tpt_window::Window`.

## Contents

- [Features](#features)
- [How it works](#how-it-works)
- [Driving the loop in a browser](#driving-the-loop-in-a-browser)
- [Behaviour to know about](#behaviour-to-know-about)
- [Platform support](#platform-support)
- [Status](#status)
- [Known gaps](#known-gaps)
- [Testing](#testing)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## Features

- **One `<canvas>` per window**, appended to `<body>`, with its backing store sized in physical pixels
  (CSS size times `devicePixelRatio`).
- **Input callbacks.** Keyboard, mouse, wheel, touch, focus and `ResizeObserver` callbacks push into a
  pre-allocated ring. `poll` drains that ring into the caller's sink.
- **Pointer capture by release.** A press that starts on the canvas is released on the document, so a drag
  that ends outside the canvas still reports its release.
- **Prevented keys.** Keys are `preventDefault`ed, except Ctrl and Meta combinations and IME composition,
  so Space and the arrows do not scroll the page.
- **Zero size is quiet.** A zero-sized canvas sends no `Resized` and does not reach the renderer.
- **Window state, cursor, icon, monitor, theme and proxy**, from the core API.

## How it works

- **Listeners live for the page.** Each closure is leaked with `forget`. This is intentional, so the
  listeners last as long as the page.
- **Threads.** `WindowBackend` requires `Send + Sync`. The backend is sound because
  `wasm32-unknown-unknown` is single-threaded without the `atomics` target feature. The `unsafe impl`s
  rely on that, so enabling `atomics` needs a review first.
- **Physical pixels.** `Resized` and the canvas backing store use device pixels. The CSS size is
  `size / devicePixelRatio`.
- **Clock.** The core crate uses `web-time` on this target, because `std::time::Instant` panics in the
  browser.

## Driving the loop in a browser

A browser cannot block, so `wait` behaves like `poll`. Drive the loop from `requestAnimationFrame`, calling
`poll_events` once per frame, rather than writing a blocking `loop`. A blocking loop freezes the page.

```rust,ignore
// Called from requestAnimationFrame: one poll, one draw, then schedule the next frame.
fn frame(state: &mut State) {
    state.event_loop.poll_events(&mut EventSink::new(&mut state.queue));
    for ev in state.queue.drain() { /* handle */ }
    // render here
    request_animation_frame(frame);
}
```

## Behaviour to know about

- **`wait` is `poll`.** A browser cannot sleep the thread. The page's frame callback sets the pace.
- **Device pixel ratio changes** are watched with a resolution media query. The browser check does not
  cover this, because Chromium's emulation does not notify those listeners.

## Platform support

| Browser | Status |
|---------|--------|
| Microsoft Edge | Rendering verified with WebGPU, through tpt-nova (headless Edge via Playwright, on an RTX 3050). A screenshot was checked. |
| Chromium | Input and resize checked by the browser check harness. |
| Firefox, Safari | Not checked. |

## Status

- **Input and resize** are checked in Chromium by the browser check harness: pointer, wheel, keyboard,
  committed text, canvas resize, a press released outside the canvas, prevented default keys, and a
  collapsed canvas.
- **Device pixel ratio changes** are watched with a resolution media query. Not verified: Chromium's
  emulation does not notify those listeners.
- **Window state, cursor, icon, monitor, theme and proxy** are compile-checked. The browser check does
  not cover them yet.

## Known gaps

- **No IME composition.** Only committed text is delivered, so `Preedit` is never produced.
- **No CPU presentation.** `Window::present_rgba` returns `WindowError::Unsupported`. Use a GPU path, or
  draw on a canvas from your own code.
- **Firefox and Safari** are not checked.
- **Window state** and the other compile-checked items above are not exercised in a browser.

## Testing

```sh
cargo check -p tpt-window-sys-wasm --target wasm32-unknown-unknown
cargo clippy -p tpt-window-sys-wasm --target wasm32-unknown-unknown
```

The browser check in [`browser-check/`](browser-check/README.md) runs the backend in Chromium through
Playwright. It is a separate crate outside the workspace. CI runs it in the `browser` job.

## Requirements

A browser with WebAssembly and a canvas. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Open items: [todo.md](../todo.md)
- Event model and queue: [tpt-window-core](../tpt-window-core/README.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
