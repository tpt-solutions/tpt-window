// SPDX-License-Identifier: MIT OR Apache-2.0
//! Draws a triangle with tpt-raster on the CPU and shows it with `present_rgba`.
//!
//! `cargo run -p tpt-window-raster --example cpu_triangle`
//!
//! Set `TPT_EXAMPLE_SECONDS=5` to auto-exit.

use std::time::{Duration, Instant};

use tpt_window::prelude::*;
use tpt_window_raster::CpuFrame;
use tpt_window_raster::tpt_canvas::{Affine2, FillRule, FlattenedPath, Paint};
use tpt_window_raster::tpt_raster::pixel::Rgba8;
use tpt_window_raster::tpt_raster::rasterize::rasterize_path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let limit = std::env::var("TPT_EXAMPLE_SECONDS")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .map(Duration::from_secs_f64);
    let started = Instant::now();

    let mut event_loop = new_event_loop()?;
    let window = WindowBuilder::new()
        .with_title("tpt-window: CPU triangle")
        .with_inner_size(LogicalSize::new(640.0, 480.0))
        .build(&event_loop)?;
    let mut frame = CpuFrame::new(window.size())?;

    let mut queue = EventQueue::with_capacity(DEFAULT_CAPACITY);
    let mut frames: u64 = 0;
    'frames: loop {
        event_loop.poll_events(&mut EventSink::new(&mut queue));
        for ev in queue.drain() {
            match ev.event {
                WindowEvent::CloseRequested => break 'frames,
                WindowEvent::Resized(size) => frame.resize(size)?,
                _ => {}
            }
        }
        if limit.is_some_and(|l| started.elapsed() >= l) {
            break;
        }

        let t = started.elapsed().as_secs_f32();
        let fill = Paint::Solid([
            0.5 + 0.5 * (t * 0.9).sin(),
            0.6,
            0.5 + 0.5 * (t * 1.3).cos(),
            1.0,
        ]);
        frame.render(
            &window,
            Rgba8 {
                r: 20,
                g: 24,
                b: 32,
                a: 255,
            },
            |canvas| {
                // The triangle is in pixels, so it follows the window size.
                let (w, h) = (canvas.width() as f32, canvas.height() as f32);
                let mut path = FlattenedPath::new();
                path.push_contour(vec![
                    [w * 0.5, h * 0.15],
                    [w * 0.15, h * 0.85],
                    [w * 0.85, h * 0.85],
                ]);
                rasterize_path(canvas, &path, &Affine2::IDENTITY, FillRule::NonZero, &fill)
                    .expect("rasterizing the triangle");
            },
        )?;
        frames += 1;

        // No vertical sync on the CPU path, so pace the loop here.
        std::thread::sleep(Duration::from_millis(16));
    }
    println!("presented {frames} frames");
    Ok(())
}
