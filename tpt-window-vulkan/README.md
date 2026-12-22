# tpt-window-vulkan

Vulkan swapchain and frame presentation for [tpt-window](../tpt-window) windows, on Windows and
Linux. It is the Vulkan half of the in-house replacement for the wgpu helper crate that has been removed, next to
[tpt-window-dx12](../tpt-window-dx12) (Windows only). It uses Vulkan 1.3 dynamic rendering,
so there are no render passes or framebuffers.

What it does today:

- Loads the Vulkan library at run time (`ash`), so there is no build script.
- Creates the platform surface from the window's handles: Win32, Xlib, XCB or Wayland.
- Picks a device that has a graphics queue able to present, and prefers discrete GPUs.
- Creates a FIFO swapchain, rebuilds it on resize and when it reports out-of-date, and skips
  frames that cannot be acquired.
- Clears each frame to a colour, then runs your draw closure inside dynamic rendering.
- Builds a graphics pipeline from SPIR-V, with no vertex buffers. The vertex shader reads
  `gl_VertexIndex`.

What it does not do yet: vertex and index buffers, textures, descriptors, depth, validation
layers, and multiple frames in flight. The GPU is fenced once per frame.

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

## Example

```sh
cargo run -p tpt-window-vulkan --example vulkan_triangle
```

Set `TPT_EXAMPLE_SECONDS=5` to auto-exit.

Tested:

- Windows: on an NVIDIA GeForce RTX 3050, the window shows the RGB triangle over the animated
  clear colour (checked by screenshot).
- Windows resize: the example, resized through the Win32 API to 900x600, 320x240 and 700x500,
  and minimized and restored, runs to completion with no error output. The screenshot shows
  the triangle redrawn at the new size. The DX12 example runs the same sequence without error;
  its picture was not checked.
- Linux under Wayland: the example runs in a nested Weston on WSLg (Ubuntu 26.04) and reports
  the `llvmpipe` software driver. Resizing Weston's window to 900x600 and then 480x360 makes the
  client redraw at each size (captured from the X server). Runs exit 0 with no error output.
  A `vkQueuePresent` hang after a resize was fixed in f883131 (the fence was reset before an
  out-of-date frame was skipped).
- Linux under X11: resizing, minimizing and restoring with `xdotool` completes with exit 0 over
  three trials, and `xwininfo` confirms the sizes. Before the fix the same test hung.
- Headless Weston on Linux runs the example in CI (the `presentation-linux` job), using Mesa's
  software Vulkan driver. Not yet run on GitHub's runners.

Not yet tested: device loss, validation layers, and a real GPU on Linux.

## Shaders

The shaders are GLSL in `shaders/`, compiled to SPIR-V with `glslc`, and embedded with
`include_bytes!`. There is no build script.

```sh
glslc -fshader-stage=vert shaders/triangle.vert -o shaders/triangle_vert.spv
glslc -fshader-stage=frag shaders/triangle.frag -o shaders/triangle_frag.spv
```

## Platform

Windows and Linux. On other systems the crate compiles to nothing. macOS needs MoltenVK and a
separate surface path, which is not written yet.

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at your option.
