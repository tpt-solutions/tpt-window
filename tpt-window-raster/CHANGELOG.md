# Changelog

All notable changes to this crate are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before
1.0.0, breaking changes may appear in minor releases.

## [Unreleased]

### Added
- `CpuFrame`: an owned tpt-raster `Surface<Rgba8>` at the window's size, with `new`, `size`,
  `resize`, `draw`, `pixels`, `present` and `render`.
- `render` clears the frame, runs the caller's drawing, and presents it with
  `Window::present_rgba` as top-down RGBA8, not premultiplied. `draw` and `present` are separate,
  so drawing can be tested without a window.
- Re-exports `tpt_raster`, `tpt_canvas` and `tpt_color`.
- `RasterError` for surface and presentation errors.
- Unit tests that check rasterized pixels: the centre is painted, the corners keep the clear
  colour, and the byte layout is RGBA top-down.
- `cpu_triangle` example.

### Changed
- The crate is excluded from the workspace. It depends on `tpt-raster` by a sibling path that CI
  does not check out, so it is built by hand from a checkout that has `../tpt-raster` beside this
  repository.
- The build output of the standalone crate is ignored by git.
- Replaces the removed `tpt-window-wgpu` helper as the CPU half of the presentation crates.

### Known gaps
- No vertical sync. The example sleeps 16 ms per frame to pace itself.
- `tpt-raster` is not published, and its colour and canvas crates are local stubs, so this crate
  cannot be published until they are.
- Scalar only: tpt-raster's SIMD path is off by default and is not used.
- Per-frame copy on most platforms; see the README.
