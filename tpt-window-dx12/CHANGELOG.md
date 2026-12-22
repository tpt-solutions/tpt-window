# Changelog

All notable changes to this crate are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before
1.0.0, breaking changes may appear in minor releases.

## [Unreleased]

## [0.1.0] - 2026-12-23

### Added
- `create(&Window)`: a `Gpu` (adapter with the most dedicated video memory, D3D12 device at
  feature level 11_0, direct command queue, command list and fence) and a `Swapchain`.
- `Swapchain`: a flip-model DXGI swapchain on the window's HWND with two back buffers, in
  `SWAPCHAIN_FORMAT` (`R8G8B8A8_UNORM`).
- `Swapchain::render`: one frame per call, with barriers to and from the render target and
  `Present(1, 0)`.
- `Swapchain::resize`, and no-op handling of zero-sized (minimized) windows.
- `Gpu::create_pipeline` and `Pipeline::draw`: a graphics pipeline from compiled vertex and pixel
  shaders, drawing triangle lists with no vertex buffer (`SV_VertexID`).
- `Dx12Error` for device, swapchain and pipeline errors.
- `dx12_clear` example: clears to an animated colour and draws an RGB triangle.
- HLSL shaders in `shaders/`, compiled with `fxc` to SM 5.1 DXBC and embedded with
  `include_bytes!`. No build script.

### Changed
- `tpt-window` is a Windows-only dependency, so the crate compiles to nothing elsewhere.
- Replaces the removed `tpt-window-wgpu` helper. The crate has no wgpu, naga or GL dependency.

### Fixed
- A doc link to `Swapchain::render` that no longer resolves is written as plain code.

### Known gaps
- Resizing, minimizing and device removal are not yet tested.
- No vertex or index buffers, textures, constant buffers or depth.
- One frame in flight: the GPU is fenced once per frame.
