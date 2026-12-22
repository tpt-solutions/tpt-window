# tpt-window-raster

CPU rendering for [tpt-window](../tpt-window). [tpt-raster](../../tpt-raster/tpt-raster) draws
into an RGBA8 buffer the size of the window's client area, and `Window::present_rgba` shows it.
This is the CPU half of the in-house replacement for the wgpu helper crate that has been removed. The GPU halves are
[tpt-window-dx12](../tpt-window-dx12), [tpt-window-vulkan](../tpt-window-vulkan) and
[tpt-window-metal](../tpt-window-metal).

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

## What it does

- Keeps one owned tpt-raster `Surface<Rgba8>` at the window's size. A resize reallocates it, and
  a zero size is ignored.
- Clears, runs your drawing, and hands the bytes to `present_rgba` as top-down RGBA8, not
  premultiplied. The bytes are a view of the surface, so no copy is made in this crate.
- Re-exports `tpt_raster`, `tpt_canvas` and `tpt_color`, so callers need only this crate.

## Status

- Unit tests pass on Windows and Linux. They check real rasterized pixels: the centre is painted,
  the corners keep the clear colour, and the byte layout is RGBA top-down.
- Example on Windows: a triangle is drawn on the CPU and shown in the window. A screenshot
  confirms it, and a resize and minimize run has no errors.
- Example on Linux under WSLg (Wayland): presents frames without errors. This needed a fix in
  `tpt-window-sys-wayland`: a buffer must not be attached before the compositor's first
  configure, so frames before it are now dropped. Before the fix the compositor disconnected the
  client.

## Limitations

- **No vertical sync.** The example sleeps 16 ms per frame to pace itself.
- **Path dependency.** `tpt-raster` is not published (`publish = false` in its repo), and it
  depends on local stub crates for colour and canvas. Those are sibling path dependencies, so
  this crate cannot be published until they are.
- **Scalar only.** tpt-raster's SIMD path is off by default and is not used here.
- **Per-frame copy on most platforms.** The Win32, X11 and Wayland `present_rgba` backends
  reformat the bytes into the platform's pixel order on every frame. Cocoa draws the frame as a
  `CGImage`, which has not been run on a Mac. Web does not implement `present_rgba`.

## Example

```sh
cargo run -p tpt-window-raster --example cpu_triangle
```

Set `TPT_EXAMPLE_SECONDS=5` to auto-exit.

## Testing

```sh
cargo test -p tpt-window-raster
```

Run from a checkout that has `tpt-raster` beside this repository. The crate is not part of the
workspace, so CI does not build it.

## Requirements

Minimum supported Rust version: **1.85** (edition 2024). Needs the sibling `tpt-raster` checkout.

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Presentation: [tpt-window](../tpt-window/README.md)

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at your option.
