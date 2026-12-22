# Changelog

All notable changes to this crate are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before
1.0.0, breaking changes may appear in minor releases.

## [Unreleased]

## [0.1.0] - 2026-12-23

### Added
- `create(&Window)`: loads the Vulkan library at run time (`ash`), creates the platform surface
  (Win32, Xlib, XCB or Wayland), picks a device with a graphics queue that can present, and
  prefers discrete GPUs.
- `Swapchain`: a FIFO swapchain, with `format`, `extent`, `resize` and `destroy`.
- `Swapchain::render`: clears each frame and runs the draw closure inside Vulkan 1.3 dynamic
  rendering. Frames that cannot be acquired are skipped.
- `Gpu::create_pipeline`, `Pipeline::draw` and `Pipeline::destroy`: a pipeline from SPIR-V
  shaders, with no vertex buffers (`gl_VertexIndex`).
- `VulkanError` for instance, device, swapchain and pipeline errors.
- `vulkan_triangle` example.
- Headless Weston run of the example in CI (`presentation-linux` job).

### Changed
- Replaces the removed `tpt-window-wgpu` helper. There is no wgpu dependency.

### Fixed
- The frame fence is reset only when a frame is submitted. Before this, a `vkQueuePresent` hang
  followed a resize, because the fence was reset before an out-of-date frame was skipped.

### Notes
- Tested on Windows with an NVIDIA GPU (screenshot), through resize and minimize, and on Linux
  under nested Weston on WSLg and under X11 with `xdotool`.
- Not yet tested: device loss, validation layers, and a real GPU on Linux.

### Known gaps
- No vertex or index buffers, textures, descriptors or depth.
- macOS needs MoltenVK and a separate surface path, which is not written.
