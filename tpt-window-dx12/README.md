# tpt-window-dx12

Direct3D 12 swapchain and frame presentation for [tpt-window](../tpt-window) windows on Windows. It is the Windows
GPU presentation helper, next to [tpt-window-vulkan](../tpt-window-vulkan) (Windows and Linux) and
[tpt-window-metal](../tpt-window-metal) (macOS).

It does not depend on wgpu, naga or GL. The shaders are compiled ahead of time.

## Contents

- [Features](#features)
- [Quick start](#quick-start)
- [API reference](#api-reference)
- [Frame lifecycle](#frame-lifecycle)
- [Shaders](#shaders)
- [Example](#example)
- [Status](#status)
- [Not done](#not-done)
- [Platform](#platform)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## Features

- Picks the hardware adapter with the most dedicated video memory.
- Creates a D3D12 device (feature level 11_0), a direct command queue, a command list and a fence.
- Creates a flip-model DXGI swapchain on the window's HWND, with two back buffers, in `SWAPCHAIN_FORMAT`
  (`R8G8B8A8_UNORM`).
- Records one frame per call to `Swapchain::render`: barrier to render target, your draw closure, barrier to present,
  `Present(1, 0)`.
- Resizes the swapchain on `Resized` events, and ignores zero-sized (minimized) windows.
- Builds a graphics pipeline from compiled shaders and draws triangle lists. The vertex shader reads `SV_VertexID`, so
  no vertex buffer is needed.

## Quick start

```rust,no_run
let (mut gpu, mut swapchain) = tpt_window_dx12::create(&window)?;
let pipeline = gpu.create_pipeline(VS_BYTES, PS_BYTES)?;
let size = swapchain.size();
swapchain.render(&mut gpu, |list, rtv| unsafe {
    list.ClearRenderTargetView(rtv, &[0.1, 0.1, 0.2, 1.0], None);
    pipeline.draw(list, rtv, size, 3);
})?;
```

Call `Swapchain::resize` with the new size on each `Resized` event.

## API reference

| Item | Purpose |
|------|---------|
| `create(&Window) -> Result<(Gpu, Swapchain), Dx12Error>` | Creates the `Gpu` (device, queue, fence) and the `Swapchain` for a window. |
| `Gpu::create_pipeline(vs, ps)` | Builds a pipeline from compiled vertex and pixel shader bytecode. |
| `Swapchain::render(&mut gpu, draw)` | Runs one frame. The closure receives the command list and the render target view. |
| `Swapchain::resize(&mut gpu, size)` | Resizes the back buffers. |
| `Swapchain::size()`, `hwnd()` | The current size, and the window handle. |
| `Pipeline::draw(list, rtv, size, vertex_count)` | Draws a triangle list into a render target. Unsafe, because it records raw D3D12 calls. |
| `Dx12Error` | Errors from device, swapchain and pipeline creation. |

## Frame lifecycle

1. `render` fences the previous frame before it reuses the command allocator. This is simple and correct, but it is
   not pipelined.
2. The back buffer is transitioned to the render target state.
3. Your closure records commands on the command list.
4. The back buffer is transitioned to the present state, the list is executed, and `Present(1, 0)` is called. The
   `1` paces the loop to the display's vertical blank.

## Shaders

The shaders are HLSL in `shaders/triangle.hlsl`. They are compiled to SM 5.1 DXBC with the Windows SDK `fxc`, and the
`.cso` files are embedded with `include_bytes!`. There is no build script. DXBC needs no signing, unlike DXIL, which
needs `dxil.dll` to sign it.

```sh
fxc /nologo /T vs_5_1 /E vs_main /O3 /Fo shaders/triangle_vs.cso shaders/triangle.hlsl
fxc /nologo /T ps_5_1 /E ps_main /O3 /Fo shaders/triangle_ps.cso shaders/triangle.hlsl
```

## Example

```sh
cargo run -p tpt-window-dx12 --example dx12_clear
```

Set `TPT_EXAMPLE_SECONDS=5` to auto-exit. It clears to an animated colour and draws an RGB triangle over it.

## Status

Pre-release. The triangle example is the only check. There are no unit tests yet.

Tested: on an NVIDIA GeForce RTX 3050, the window shows the RGB triangle over the animated clear colour, and frames
present without errors. The example's resize and minimize sequence also runs without error; its picture was not
checked. Not yet tested: device removal.

## Not done

Vertex and index buffers, textures, constant buffers, depth, and multiple frames in flight. The GPU is fenced once per
frame, which is correct but not pipelined.

## Platform

Windows only. On other platforms the crate compiles to nothing.

## Requirements

Windows 10 or later with a D3D12-capable adapter (feature level 11_0). Minimum supported Rust version: **1.85**
(edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Presentation overview: [tpt-window](../tpt-window/README.md#rendering)

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at your option.
