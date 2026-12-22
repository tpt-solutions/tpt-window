// SPDX-License-Identifier: MIT OR Apache-2.0
//! Clears a window to an animated colour through Metal and draws an RGB triangle over it.
//!
//! `cargo run -p tpt-window-metal --example metal_triangle`
//!
//! Set `TPT_EXAMPLE_SECONDS=5` to auto-exit. macOS only.

#[cfg(target_os = "macos")]
const MSL: &str = include_str!("../shaders/triangle.metal");

#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::time::{Duration, Instant};

    use tpt_window::prelude::*;
    use tpt_window_metal::create;

    let limit = std::env::var("TPT_EXAMPLE_SECONDS")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .map(Duration::from_secs_f64);
    let started = Instant::now();

    let mut event_loop = new_event_loop()?;
    let window = WindowBuilder::new()
        .with_title("tpt-window: Metal triangle")
        .with_inner_size(LogicalSize::new(640.0, 480.0))
        .build(&event_loop)?;

    let (gpu, mut surface) = create(&window)?;
    println!("device: {}", gpu.adapter_name);
    let pipeline = gpu.create_pipeline(MSL, "vs_main", "fs_main")?;

    let mut queue = EventQueue::with_capacity(DEFAULT_CAPACITY);
    let mut frames: u64 = 0;
    'frames: loop {
        // Never block here: the drawable wait below paces the loop.
        event_loop.poll_events(&mut EventSink::new(&mut queue));
        for ev in queue.drain() {
            match ev.event {
                WindowEvent::CloseRequested => break 'frames,
                WindowEvent::Resized(size) => surface.resize(size),
                _ => {}
            }
        }
        if limit.is_some_and(|l| started.elapsed() >= l) {
            break;
        }

        let t = started.elapsed().as_secs_f64();
        let colour = [
            0.5 + 0.5 * (t * 0.7).sin(),
            0.5 + 0.5 * (t * 1.1).sin(),
            0.5 + 0.5 * (t * 1.7).sin(),
            1.0,
        ];
        if surface.render(&gpu, colour, |frame| unsafe {
            pipeline.draw(frame, 3);
        })? {
            frames += 1;
        }
    }
    println!("presented {frames} frames");
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("tpt-window-metal runs on macOS only");
}
