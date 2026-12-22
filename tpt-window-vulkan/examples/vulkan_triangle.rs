// SPDX-License-Identifier: MIT OR Apache-2.0
//! Clears a window to an animated colour through Vulkan and draws an RGB triangle over it.
//!
//! `cargo run -p tpt-window-vulkan --example vulkan_triangle`
//!
//! Set `TPT_EXAMPLE_SECONDS=5` to auto-exit.

#[cfg(any(windows, target_os = "linux"))]
const VS: &[u8] = include_bytes!("../shaders/triangle_vert.spv");
#[cfg(any(windows, target_os = "linux"))]
const FS: &[u8] = include_bytes!("../shaders/triangle_frag.spv");

#[cfg(any(windows, target_os = "linux"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::time::{Duration, Instant};

    use tpt_window::prelude::*;
    use tpt_window_vulkan::create;

    let limit = std::env::var("TPT_EXAMPLE_SECONDS")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .map(Duration::from_secs_f64);
    let started = Instant::now();

    let mut event_loop = new_event_loop()?;
    let window = WindowBuilder::new()
        .with_title("tpt-window: Vulkan triangle")
        .with_inner_size(LogicalSize::new(640.0, 480.0))
        .build(&event_loop)?;

    let (mut gpu, mut swapchain) = create(&window)?;
    println!("adapter: {}", gpu.adapter_name);
    let pipeline = gpu.create_pipeline(swapchain.format(), VS, FS)?;

    let mut queue = EventQueue::with_capacity(DEFAULT_CAPACITY);
    let mut frames: u64 = 0;
    'frames: loop {
        // Never block here: the present below waits for the display, which paces the loop.
        event_loop.poll_events(&mut EventSink::new(&mut queue));
        for ev in queue.drain() {
            match ev.event {
                WindowEvent::CloseRequested => break 'frames,
                WindowEvent::Resized(size) => swapchain.resize(&mut gpu, size)?,
                _ => {}
            }
        }
        if limit.is_some_and(|l| started.elapsed() >= l) {
            break;
        }

        let t = started.elapsed().as_secs_f32();
        let colour = [
            0.5 + 0.5 * (t * 0.7).sin(),
            0.5 + 0.5 * (t * 1.1).sin(),
            0.5 + 0.5 * (t * 1.7).sin(),
            1.0,
        ];
        if swapchain.render(&mut gpu, colour, |frame| unsafe {
            pipeline.draw(frame, 3);
        })? {
            frames += 1;
        }
    }
    println!("presented {frames} frames");
    // The GPU must be idle before these are destroyed; `destroy` waits for it.
    pipeline.destroy(&gpu);
    swapchain.destroy(&mut gpu)?;
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn main() {
    eprintln!("tpt-window-vulkan runs on Windows and Linux only");
}
