# tpt-window-raster

CPU rendering for [tpt-window](../tpt-window). [tpt-raster](../../tpt-raster/tpt-raster) draws into an RGBA8 buffer
the size of the window's client area, and `Window::present_rgba` shows it.

This is the CPU half of the presentation helpers. The GPU halves are [tpt-window-dx12](../tpt-window-dx12),
[tpt-window-vulkan](../tpt-window-vulkan) and [tpt-window-metal](../tpt-window-metal).

> **Not part of the workspace.** It depends on `tpt-raster` by a sibling path that CI does not check out. Build it
> from a checkout that has `../tpt-raster` beside this repository.

## Contents

- [Quick start](#quick-start)
- [API reference](#api-reference)
- [How a frame is made](#how-a-frame-is-made)
- [Pixel format](#pixel-format)
- [Status](#status)
- [Limitations](#limitations)
- [Example](#example)
- [Testing](#testing)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## Quick start

```rust,no_run
use tpt_window_raster::CpuFrame;
use tpt_window_raster::tpt_canvas::{Affine2, FillRule, FlattenedPath, Paint};
use tpt_window_raster::tpt_raster::pixel::Rgba8;
use tpt_window_raster::tpt_raster::rasterize::rasterize_path;

let mut frame = CpuFrame::new(window.size())?;
// on Resized: frame.resize(size)?;
frame.render(&window, Rgba8 { r: 20, g: 24, b: 32, a: 255 }, |canvas| {
    let mut path = FlattenedPath::new();
    path.push_contour(vec![[320.0, 72.0], [96.0, 408.0], [544.0, 408.0]]);
    rasterize_path(canvas, &path, &Affine2::IDENTITY, FillRule::NonZero,
                   &Paint::Solid([0.2, 0.6, 1.0, 1.0])).unwrap();
})?;
```

`CpuFrame::draw` and `CpuFrame::present` are separate, so drawing can be tested without a window.

## API reference

| Item | Purpose |
|------|---------|
| `CpuFrame::new(PhysicalSize<u32>) -> Result<CpuFrame, RasterError>` | Creates a frame of the given size. |
| `CpuFrame::size() -> (u32, u32)` | The current width and height. |
| `CpuFrame::resize(PhysicalSize<u32>) -> Result<(), RasterError>` | Reallocates the frame. A zero size is ignored. |
| `CpuFrame::draw(clear: Rgba8, draw: impl FnOnce(&mut Surface<'static, Rgba8>))` | Clears the frame and runs your drawing on it. Does not present. |
| `CpuFrame::pixels() -> &[u8]` | The frame's bytes, as top-down RGBA8. |
| `CpuFrame::present(&Window) -> Result<(), RasterError>` | Hands the bytes to `Window::present_rgba`. |
| `CpuFrame::render(&Window, clear, draw) -> Result<(), RasterError>` | `draw` followed by `present`, in one call. |
| `RasterError` | Surface and presentation errors. |
| `tpt_raster`, `tpt_canvas`, `tpt_color` | Re-exported, so callers need only this crate. |

## How a frame is made

1. `CpuFrame` keeps one owned tpt-raster `Surface<Rgba8>` at the window's size.
2. `render` clears the surface to the clear colour.
3. Your closure draws into the surface with tpt-raster's rasterizer.
4. `present` passes the surface's bytes to `Window::present_rgba`. The bytes are a view of the surface, so this
   crate makes no copy of its own.

`draw` and `present` are separate so that drawing can be tested without a window: the test reads `pixels()` after
`draw`.

## Pixel format

- Top-down rows, RGBA8, four bytes per pixel, not premultiplied.
- The first byte of the buffer is the top-left pixel's red channel.
- `Window::present_rgba` checks the frame's size before the backend sees it.

## Status

- Unit tests pass on Windows and Linux. They check real rasterized pixels: the centre is painted, the corners keep
  the clear colour, and the byte layout is RGBA top-down.
- Example on Windows: a triangle is drawn on the CPU and shown in the window. A screenshot confirms it, and a resize
  and minimize run has no errors.
- Example on Linux under WSLg (Wayland): presents frames without errors. This needed a fix in
  `tpt-window-sys-wayland`: a buffer must not be attached before the compositor's first configure, so frames before it
  are now dropped. Before the fix the compositor disconnected the client.

## Limitations

- **No vertical sync.** The example sleeps 16 ms per frame to pace itself. The caller paces the loop.
- **Path dependency.** `tpt-raster` is not published (`publish = false` in its repo), and it depends on local stub
  crates for colour and canvas. Those are sibling path dependencies, so this crate cannot be published until they are.
- **Scalar only.** tpt-raster's SIMD path is off by default and is not used here.
- **Per-frame copy on most platforms.** The Win32, X11 and Wayland `present_rgba` backends reformat the bytes into the
  platform's pixel order on every frame. Cocoa draws the frame as a `CGImage`, which has not been run on a Mac. Web
  does not implement `present_rgba`.

## Example

```sh
cargo run -p tpt-window-raster --example cpu_triangle
```

Set `TPT_EXAMPLE_SECONDS=5` to auto-exit.

## Testing

```sh
cargo test -p tpt-window-raster
```

Run from a checkout that has `tpt-raster` beside this repository. The crate is not part of the workspace, so CI does
not build it.

## Requirements

Minimum supported Rust version: **1.85** (edition 2024). Needs the sibling `tpt-raster` checkout.

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Presentation: [tpt-window](../tpt-window/README.md)

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at your option.
