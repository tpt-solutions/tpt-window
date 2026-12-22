# Changelog

All notable changes to this crate are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before
1.0.0, breaking changes may appear in minor releases.

## [Unreleased]

## [0.1.0] - 2026-12-23

### Added
- `create(&Window)`: the system Metal device, a command queue, and a `Surface` that attaches a
  `CAMetalLayer` to the window's `NSView`, with BGRA8 and framebuffer-only drawables.
- `Surface::render`: takes a drawable, clears it, runs the draw closure in a render encoder, and
  presents it through a command buffer.
- `Surface::resize`, which updates the layer's drawable size and ignores zero sizes.
- `Gpu::create_pipeline`: compiles Metal Shading Language at run time with `newLibraryWithSource`.
- `Pipeline::draw` and the `Frame` handed to the draw closure.
- `Surface::view`, the window's `NSView`.
- `MetalError` for device, library and pipeline errors.
- `metal_triangle` example.

### Changed
- The Metal dependency is scoped to macOS, so the workspace builds on other systems.
- Replaces the removed `tpt-window-wgpu` helper. There is no wgpu dependency.

### Fixed
- Function-local shader arrays no longer declare an address space, which Metal rejected.

### Known gaps
- The example runs in CI on a macOS runner. Its window and picture have not been checked by eye,
  and the job's log has not been read.
- No vertex buffers, textures, depth or multiple frames in flight.
