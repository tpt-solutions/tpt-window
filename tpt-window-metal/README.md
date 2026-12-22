# tpt-window-metal

Metal presentation for [tpt-window](../tpt-window) windows on macOS. It is the Metal half of the
in-house replacement for the wgpu helper crate that has been removed, next to
[tpt-window-dx12](../tpt-window-dx12) (Windows) and [tpt-window-vulkan](../tpt-window-vulkan)
(Windows and Linux).

What it does:

- Creates the system Metal device and a command queue.
- Attaches a `CAMetalLayer` to the window's `NSView`, with BGRA8 and framebuffer-only drawables.
- Each frame takes a drawable, clears it, runs your draw closure in a render encoder, and
  presents it through a command buffer.
- Resizes the layer's drawable size on `Resized` events, and ignores zero sizes.
- Compiles Metal Shading Language at run time with `newLibraryWithSource`, so there is no build
  step.

```rust,no_run
let (gpu, mut surface) = tpt_window_metal::create(&window)?;
let pipeline = gpu.create_pipeline(MSL, "vs_main", "fs_main")?;
// on Resized: surface.resize(size);
surface.render(&gpu, [0.1, 0.1, 0.2, 1.0], |frame| unsafe {
    pipeline.draw(frame, 3);
})?;
```

## Status

The example runs in CI on a macOS runner: the `presentation-macos` job of run 51023155197 on
`fe31d9b` finished with overall status success. That run is the only evidence so far. The
window and picture have not been checked by eye on a Mac, and the job's own log was not read.

```sh
cargo run -p tpt-window-metal --example metal_triangle
```

The wgpu helper crate has been removed, so nothing in the workspace depends on wgpu any more.

## Not done

Vertex buffers, textures, depth, and multiple frames in flight. The frame is not waited on, so
the layer's drawable count limits how far the CPU can run ahead.

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at your option.
