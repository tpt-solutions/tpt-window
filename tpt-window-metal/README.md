# tpt-window-metal

Metal presentation for [tpt-window](../tpt-window) windows on macOS. It is the Metal half of the
in-house replacement for `tpt-window-wgpu`, next to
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

**Not run.** The crate compiles and passes clippy for `x86_64-apple-darwin`, but nothing has
been run on a Mac. Treat it as unverified until someone runs the example on macOS:

```sh
cargo run -p tpt-window-metal --example metal_triangle
```

Until that works, `tpt-window-wgpu` stays in the workspace, so the Apache-only exceptions in
`deny.toml` stay too.

## Not done

Vertex buffers, textures, depth, and multiple frames in flight. The frame is not waited on, so
the layer's drawable count limits how far the CPU can run ahead.

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at your option.
