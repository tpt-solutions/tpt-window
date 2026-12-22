// The GPU backend depends on the system: Direct3D 12 on Windows, Vulkan on Linux.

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

// The template needs Windows (Direct3D 12) or Linux (Vulkan). It builds elsewhere so that
// `cargo check` passes everywhere, but it opens no window there.
#[cfg(not(any(windows, target_os = "linux")))]
fn main() {
    eprintln!("{{project-name}} needs Windows (Direct3D 12) or Linux (Vulkan)");
}
