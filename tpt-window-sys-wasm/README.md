# tpt-window-sys-wasm

The web backend for [tpt-window](../tpt-window). It targets `wasm32-unknown-unknown` and uses
[`web-sys`](https://crates.io/crates/web-sys) and `wasm-bindgen`. Each window is a `<canvas>`
element.

Most applications should use the facade, which selects this backend on `wasm32`:

```toml
[dependencies]
tpt-window = { git = "https://github.com/tpt-solutions/tpt-window" }
```

## Features

- One `<canvas>` per window, appended to `<body>`, sized in physical pixels (CSS size times
  `devicePixelRatio`).
- Keyboard, mouse, wheel, touch, focus and `ResizeObserver` callbacks feeding a pre-allocated ring
  that `poll` drains.
- A press that starts on the canvas is released on the document, so a drag that ends outside the
  canvas still reports its release.
- Keys are `prevent_default`ed, except Ctrl and Meta combinations and IME composition, so Space and
  the arrows do not scroll the page.
- A zero-sized canvas sends no `Resized`.
- Window state, cursor, icon, monitor, theme and proxy, from the core API.

## How it works

- **Listeners live for the page.** The closures are leaked with `forget`, which is intentional.
- **Threads.** `WindowBackend` requires `Send + Sync`. The backend is sound because
  `wasm32-unknown-unknown` is single-threaded without the `atomics` target feature.

## Driving the loop in a browser

A browser cannot block, so `wait` behaves like `poll`. Drive the loop from
`requestAnimationFrame`, calling `poll` once per frame, rather than in a blocking `loop`. The core
crate uses `web-time` on this target, because `std::time::Instant` panics in the browser.

## Platform support

| Browser | Status |
|---------|--------|
| Microsoft Edge | Rendering verified with WebGPU, through tpt-nova (headless Edge via Playwright, on an RTX 3050). A screenshot was checked. |
| Chromium | Input and resize checked by the browser check harness. |
| Firefox, Safari | Not checked. |

## Status

- **Input and resize** are checked in Chromium by the browser check harness: pointer, wheel,
  keyboard, committed text, canvas resize, a press released outside the canvas, prevented default
  keys, and a collapsed canvas.
- **Device pixel ratio changes** are watched with a resolution media query. Not verified:
  Chromium's emulation does not notify those listeners.
- Window state, cursor, icon, monitor, theme and proxy are compile-checked. The browser check does
  not cover them yet.

## Known gaps

- **No IME composition.** Only committed text is delivered.
- **No CPU presentation.** `Window::present_rgba` returns `WindowError::Unsupported`.

## Testing

```sh
cargo check -p tpt-window-sys-wasm --target wasm32-unknown-unknown
cargo clippy -p tpt-window-sys-wasm --target wasm32-unknown-unknown
```

The browser check in [`browser-check/`](browser-check/README.md) runs the backend in Chromium
through Playwright. It is a separate crate outside the workspace. CI runs it in the `browser`
job.

## Requirements

A browser with WebAssembly and a canvas. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Open items: [todo.md](../todo.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
