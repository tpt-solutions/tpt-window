// SPDX-License-Identifier: MIT OR Apache-2.0
//! Clears a window to an animated colour through Direct3D 12, draws a triangle over it, and
//! presents each frame.
//!
//! `cargo run -p tpt-window-dx12 --example dx12_clear`
//!
//! Set `TPT_EXAMPLE_SECONDS=5` to auto-exit.

#[cfg(windows)]
const VS: &[u8] = include_bytes!("../shaders/triangle_vs.cso");
#[cfg(windows)]
const PS: &[u8] = include_bytes!("../shaders/triangle_ps.cso");

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::time::{Duration, Instant};

    use tpt_window::prelude::*;
    use tpt_window_dx12::create;

    let limit = std::env::var("TPT_EXAMPLE_SECONDS")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .map(Duration::from_secs_f64);
    let started = Instant::now();

    let mut event_loop = new_event_loop()?;
    let window = WindowBuilder::new()
        .with_title("tpt-window: DX12 clear")
        .with_inner_size(LogicalSize::new(640.0, 480.0))
        .build(&event_loop)?;

    let (mut gpu, mut swapchain) = create(&window)?;
    println!("adapter: {}", gpu.adapter_name);
    let pipeline = gpu.create_pipeline(VS, PS)?;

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
        let size = swapchain.size();
        swapchain.render(&mut gpu, |list, rtv| unsafe {
            list.ClearRenderTargetView(rtv, &colour, None);
            pipeline.draw(list, rtv, size, 3);
        })?;
        frames += 1;
    }
    println!("presented {frames} frames");
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("tpt-window-dx12 runs on Windows only");
}
