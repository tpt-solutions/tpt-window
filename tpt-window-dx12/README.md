# tpt-window-dx12

Direct3D 12 swapchain and frame presentation for [tpt-window](../tpt-window) windows on Windows.
It is the Windows presentation path for the GPU helpers. It replaces the wgpu helper crate, which
has been removed: there is no wgpu, no naga and no GL.

## Features

- Picks the hardware adapter with the most dedicated video memory.
- Creates a D3D12 device (feature level 11_0), a direct command queue, a command list and a fence.
- Creates a flip-model DXGI swapchain on the window's HWND, with two back buffers, in
  `SWAPCHAIN_FORMAT` (`R8G8B8A8_UNORM`).
- Records one frame per call to `Swapchain::render`: barrier to render target, your draw closure,
  barrier to present, `Present(1, 0)`.
- Resizes the swapchain on `Resized` events, and ignores zero-sized (minimized) windows.
- Builds a graphics pipeline from compiled shaders and draws triangle lists. The vertex shader
  reads `SV_VertexID`, so no vertex buffer is needed.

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

## API overview

| Item | Purpose |
|------|---------|
| `create(&Window)` | Creates the `Gpu` (device, queue, fence) and the `Swapchain` for a window. |
| `Gpu::create_pipeline(vs, ps)` | Builds a pipeline from compiled vertex and pixel shader bytecode. |
| `Swapchain::render(&mut gpu, draw)` | Runs one frame. The closure receives the command list and the render target view. |
| `Swapchain::resize(&mut gpu, size)` | Resizes the back buffers. |
| `Swapchain::size`, `hwnd` | The current size, and the window handle. |
| `Pipeline::draw(list, rtv, size, vertex_count)` | Draws a triangle list into a render target. |
| `Dx12Error` | Errors from device, swapchain and pipeline creation. |

## Example

```sh
cargo run -p tpt-window-dx12 --example dx12_clear
```

Set `TPT_EXAMPLE_SECONDS=5` to auto-exit. It clears to an animated colour and draws an RGB
triangle over it.

Tested: on an NVIDIA GeForce RTX 3050, the window shows the RGB triangle over the animated clear
colour, and frames present without errors. Not yet tested: resizing, minimizing, and device
removal.

## Shaders

The shaders are HLSL in `shaders/triangle.hlsl`. They are compiled to SM 5.1 DXBC with the
Windows SDK `fxc`, and the `.cso` files are embedded with `include_bytes!`. There is no build
script. DXBC needs no signing, unlike DXIL, which needs `dxil.dll` to sign it.

```sh
fxc /nologo /T vs_5_1 /E vs_main /O3 /Fo shaders/triangle_vs.cso shaders/triangle.hlsl
fxc /nologo /T ps_5_1 /E ps_main /O3 /Fo shaders/triangle_ps.cso shaders/triangle.hlsl
```

## Not done

Vertex and index buffers, textures, constant buffers, depth, and multiple frames in flight. The
GPU is fenced once per frame, which is correct but not pipelined.

## Platform

Windows only. On other platforms the crate compiles to nothing.

## Status

Pre-release. The triangle example is the only check. There are no unit tests yet.

## Requirements

Windows 10 or later with a D3D12-capable adapter (feature level 11_0). Minimum supported Rust
version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at your option.
