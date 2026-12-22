# tpt-window-vulkan

Vulkan swapchain and frame presentation for [tpt-window](../tpt-window) windows, on Windows and Linux. It is the
Vulkan half of the GPU presentation helpers, next to [tpt-window-dx12](../tpt-window-dx12) (Windows only) and
[tpt-window-metal](../tpt-window-metal) (macOS). It uses Vulkan 1.3 dynamic rendering, so there are no render passes
or framebuffers.

## Contents

- [Features](#features)
- [Quick start](#quick-start)
- [API reference](#api-reference)
- [Frame behaviour](#frame-behaviour)
- [Shaders](#shaders)
- [Example](#example)
- [Status](#status)
- [Not done](#not-done)
- [Platform](#platform)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## Features

- Loads the Vulkan library at run time (`ash`), so there is no build script.
- Creates the platform surface from the window's handles: Win32, Xlib, XCB or Wayland.
- Picks a device that has a graphics queue able to present, and prefers discrete GPUs.
- Creates a FIFO swapchain, rebuilds it on resize and when it reports out-of-date, and skips frames that cannot be
  acquired.
- Clears each frame to a colour, then runs your draw closure inside dynamic rendering.
- Builds a graphics pipeline from SPIR-V, with no vertex buffers. The vertex shader reads `gl_VertexIndex`.

## Quick start

```rust,no_run
let (mut gpu, mut swapchain) = tpt_window_vulkan::create(&window)?;
let pipeline = gpu.create_pipeline(swapchain.format(), VS_SPV, FS_SPV)?;
// on Resized: swapchain.resize(&mut gpu, size)?;
swapchain.render(&mut gpu, [0.1, 0.1, 0.2, 1.0], |frame| unsafe {
    pipeline.draw(frame, 3);
})?;
// before dropping `gpu`:
pipeline.destroy(&gpu);
swapchain.destroy(&mut gpu)?;
```

## API reference

| Item | Purpose |
|------|---------|
| `create(&Window) -> Result<(Gpu, Swapchain), VulkanError>` | Creates the `Gpu` (instance, device, queue) and the `Swapchain` for a window. |
| `Gpu::create_pipeline(format, vs, fs)` | Builds a pipeline from SPIR-V shaders for a colour format. |
| `Swapchain::render(&mut gpu, clear, draw)` | Runs one frame. The closure receives a `Frame`. |
| `Swapchain::resize(&mut gpu, size)` | Rebuilds the swapchain for a new size. |
| `Swapchain::format()`, `extent()` | The colour format and extent in use. |
| `Swapchain::destroy(&mut gpu)`, `Pipeline::destroy(&gpu)` | Release Vulkan objects. Destroy them before the `Gpu`. |
| `Pipeline::draw(frame, vertex_count)` | Draws a triangle list inside the frame. Unsafe, because it records raw Vulkan calls. |
| `VulkanError` | Errors from instance, device, swapchain and pipeline creation. |

## Frame behaviour

- Each `render` clears the frame to the colour you pass, then runs your closure inside dynamic rendering.
- A swapchain image that cannot be acquired is skipped for that frame.
- When the swapchain reports out-of-date, it is rebuilt, and `resize` rebuilds it for a new size.
- The GPU is fenced once per frame. That is correct, but it is not pipelined: there is one frame in flight.

## Shaders

The shaders are GLSL in `shaders/`, compiled to SPIR-V with `glslc`, and embedded with `include_bytes!`. There is no
build script.

```sh
glslc -fshader-stage=vert shaders/triangle.vert -o shaders/triangle_vert.spv
glslc -fshader-stage=frag shaders/triangle.frag -o shaders/triangle_frag.spv
```

Because the vertex shader reads `gl_VertexIndex`, the draw call names a vertex count and needs no vertex buffer.

## Example

```sh
cargo run -p tpt-window-vulkan --example vulkan_triangle
```

Set `TPT_EXAMPLE_SECONDS=5` to auto-exit.

## Status

Tested:

- **Windows**: on an NVIDIA GeForce RTX 3050, the window shows the RGB triangle over the animated clear colour
  (checked by screenshot).
- **Windows resize**: the example, resized through the Win32 API to 900x600, 320x240 and 700x500, and minimized and
  restored, runs to completion with no error output. The screenshot shows the triangle redrawn at the new size. The
  DX12 example runs the same sequence without error; its picture was not checked.
- **Linux under Wayland**: the example runs in a nested Weston on WSLg (Ubuntu 26.04) and reports the `llvmpipe`
  software driver. Resizing Weston's window to 900x600 and then 480x360 makes the client redraw at each size
  (captured from the X server). Runs exit 0 with no error output. A `vkQueuePresent` hang after a resize was fixed
  in f883131 (the fence was reset before an out-of-date frame was skipped).
- **Linux under X11**: resizing, minimizing and restoring with `xdotool` completes with exit 0 over three trials, and
  `xwininfo` confirms the sizes. Before the fix the same test hung.
- **Headless Weston on Linux** runs the example in CI (the `presentation-linux` job), using Mesa's software Vulkan
  driver. Not yet run on GitHub's runners.

Not yet tested: device loss, validation layers, and a real GPU on Linux.

## Not done

Vertex and index buffers, textures, descriptors, depth, validation layers, and multiple frames in flight.

## Platform

Windows and Linux. On other systems the crate compiles to nothing. macOS needs MoltenVK and a separate surface path,
which is not written yet; use [tpt-window-metal](../tpt-window-metal) there.

## Requirements

A Vulkan 1.3 driver. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Presentation overview: [tpt-window](../tpt-window/README.md#rendering)

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at your option.
