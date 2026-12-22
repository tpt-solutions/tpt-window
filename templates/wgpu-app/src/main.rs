// The GPU backend depends on the system: Direct3D 12 on Windows, Vulkan on Linux, Metal on macOS.

#[cfg(windows)]
use tpt_window::prelude::*;
#[cfg(windows)]
use tpt_window_dx12::create;

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut event_loop = new_event_loop()?;
    let window = WindowBuilder::new()
        .with_title("{{project-name}}")
        .build(&event_loop)?;
    let (mut gpu, mut swapchain) = create(&window)?;

    let mut queue = EventQueue::with_capacity(DEFAULT_CAPACITY);
    'frames: loop {
        // The present waits for the display, so the loop does not wait here.
        event_loop.poll_events(&mut EventSink::new(&mut queue));
        for ev in queue.drain() {
            match ev.event {
                WindowEvent::CloseRequested => break 'frames,
                WindowEvent::Resized(size) => swapchain.resize(&mut gpu, size)?,
                _ => {}
            }
        }
        swapchain.render(&mut gpu, |list, rtv| unsafe {
            // Clears to a colour. Draw your scene here, after the clear.
            list.ClearRenderTargetView(rtv, &[0.1, 0.2, 0.3, 1.0], None);
        })?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
use tpt_window::prelude::*;
#[cfg(target_os = "linux")]
use tpt_window_vulkan::create;

#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut event_loop = new_event_loop()?;
    let window = WindowBuilder::new()
        .with_title("{{project-name}}")
        .build(&event_loop)?;
    let (mut gpu, mut swapchain) = create(&window)?;

    let mut queue = EventQueue::with_capacity(DEFAULT_CAPACITY);
    'frames: loop {
        // The present waits for the display, so the loop does not wait here.
        event_loop.poll_events(&mut EventSink::new(&mut queue));
        for ev in queue.drain() {
            match ev.event {
                WindowEvent::CloseRequested => break 'frames,
                WindowEvent::Resized(size) => swapchain.resize(&mut gpu, size)?,
                _ => {}
            }
        }
        // Clears to a colour. Draw your scene in the closure, after the clear.
        swapchain.render(&mut gpu, [0.1, 0.2, 0.3, 1.0], |_frame| {})?;
    }
    swapchain.destroy(&mut gpu)?;
    Ok(())
}

#[cfg(target_os = "macos")]
use tpt_window::prelude::*;
#[cfg(target_os = "macos")]
use tpt_window_metal::create;

// Metal Shading Language, compiled when the pipeline is created. Put your shaders here.
#[cfg(target_os = "macos")]
const MSL: &str = r#"
#include <metal_stdlib>
using namespace metal;
struct VsOut { float4 position [[position]]; };
vertex VsOut vs_main(uint vertex_id [[vertex_id]]) {
    constant float2 corners[3] = { float2(0.0, 0.6), float2(-0.6, -0.5), float2(0.6, -0.5) };
    VsOut out;
    out.position = float4(corners[vertex_id], 0.0, 1.0);
    return out;
}
fragment float4 fs_main(VsOut in [[stage_in]]) {
    return float4(0.2, 0.4, 1.0, 1.0);
}
"#;

#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut event_loop = new_event_loop()?;
    let window = WindowBuilder::new()
        .with_title("{{project-name}}")
        .build(&event_loop)?;
    let (gpu, mut surface) = create(&window)?;
    let pipeline = gpu.create_pipeline(MSL, "vs_main", "fs_main")?;

    let mut queue = EventQueue::with_capacity(DEFAULT_CAPACITY);
    'frames: loop {
        // The drawable wait paces the loop, so it does not wait here.
        event_loop.poll_events(&mut EventSink::new(&mut queue));
        for ev in queue.drain() {
            match ev.event {
                WindowEvent::CloseRequested => break 'frames,
                WindowEvent::Resized(size) => surface.resize(size),
                _ => {}
            }
        }
        // Clears to a colour, then draws the triangle.
        surface.render(&gpu, [0.1, 0.2, 0.3, 1.0], |frame| unsafe {
            pipeline.draw(frame, 3);
        })?;
    }
    Ok(())
}

// The template needs Windows (Direct3D 12), Linux (Vulkan) or macOS (Metal). It builds elsewhere
// so that `cargo check` passes everywhere, but it opens no window there.
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn main() {
    eprintln!("{{project-name}} needs Windows, Linux or macOS");
}
