# tpt-window-dx12

Direct3D 12 swapchain and frame presentation for [tpt-window](../tpt-window) windows on
Windows. It is the in-house replacement for the wgpu helper crate that has been removed: no wgpu, no naga, no GL.

What it does today:

- Picks the hardware adapter with the most dedicated video memory.
- Creates a D3D12 device (feature level 11_0), a direct command queue, a command list and a fence.
- Creates a flip-model DXGI swapchain on the window's HWND, with two back buffers.
- Records one frame per call to `Swapchain::render`: barrier to render target, your draw
  closure, barrier to present, `Present(1, 0)`.
- Resizes the swapchain on `Resized` events, and ignores zero-sized (minimized) windows.

- Builds a graphics pipeline from compiled shaders, and draws triangle lists. The vertex shader
  reads `SV_VertexID`, so no vertex buffer is needed yet.

What it does not do yet: vertex and index buffers, textures, constant buffers, depth, and
multiple frames in flight. The GPU is fenced once per frame, which is correct but not pipelined.

```rust,no_run
let (mut gpu, mut swapchain) = tpt_window_dx12::create(&window)?;
let pipeline = gpu.create_pipeline(VS_BYTES, PS_BYTES)?;
let size = swapchain.size();
swapchain.render(&mut gpu, |list, rtv| unsafe {
    list.ClearRenderTargetView(rtv, &[0.1, 0.1, 0.2, 1.0], None);
    pipeline.draw(list, rtv, size, 3);
})?;
```

## Example

```sh
cargo run -p tpt-window-dx12 --example dx12_clear
```

Set `TPT_EXAMPLE_SECONDS=5` to auto-exit. It clears to an animated colour and draws an RGB
triangle over it.

Tested: on an NVIDIA GeForce RTX 3050, the window shows the RGB triangle over the animated
clear colour, and frames present without errors. Not yet tested: resizing, minimizing, and
device removal.

## Shaders

The shaders are HLSL in `shaders/triangle.hlsl`. They are compiled to SM 5.1 DXBC with the
Windows SDK `fxc`, and the `.cso` files are embedded with `include_bytes!`. There is no build
script. DXBC needs no signing, unlike DXIL, which needs `dxil.dll` to sign it.

```sh
fxc /nologo /T vs_5_1 /E vs_main /O3 /Fo shaders/triangle_vs.cso shaders/triangle.hlsl
fxc /nologo /T ps_5_1 /E ps_main /O3 /Fo shaders/triangle_ps.cso shaders/triangle.hlsl
```

## Platform

Windows only. On other platforms the crate compiles to nothing.

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at your option.
