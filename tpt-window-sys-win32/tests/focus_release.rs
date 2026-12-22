// SPDX-License-Identifier: MIT OR Apache-2.0
//! Held keys and buttons are released when the window loses focus or capture.
//!
//! The messages are posted to the window, so the test does not steal the desktop's focus.
//! The window procedure handles a posted `WM_KILLFOCUS` the same way as one from the system.
#![cfg(windows)]

use tpt_window_core::*;
use tpt_window_sys_win32::new_event_loop;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn pump(el: &mut EventLoop, q: &mut EventQueue) -> Vec<WindowEvent> {
    el.poll_events(&mut EventSink::new(q));
    q.drain().map(|e| e.event).collect()
}

fn hwnd_of(w: &Window) -> windows_sys::Win32::Foundation::HWND {
    use raw_window_handle::RawWindowHandle;
    match w.raw_window_handle().unwrap() {
        RawWindowHandle::Win32(h) => h.hwnd.get() as _,
        other => panic!("unexpected handle {other:?}"),
    }
}

#[test]
fn losing_focus_releases_held_keys_and_buttons() {
    let mut el = new_event_loop().unwrap();
    let mut q = EventQueue::with_capacity(256);
    let w = WindowBuilder::new()
        .with_visible(false)
        .build(&el)
        .unwrap();
    let hwnd = hwnd_of(&w);
    pump(&mut el, &mut q); // creation-time events

    // Hold 'A' and the left button.
    unsafe { PostMessageW(hwnd, WM_KEYDOWN, 0x41, 0x1E << 16) };
    unsafe { PostMessageW(hwnd, WM_LBUTTONDOWN, 0, 0) };
    let evs = pump(&mut el, &mut q);
    assert!(
        evs.iter().any(|e| matches!(
            e,
            WindowEvent::KeyboardInput {
                state: ElementState::Pressed,
                key_code: KeyCode::A,
                ..
            }
        )),
        "no key press: {evs:?}"
    );
    assert!(
        evs.contains(&WindowEvent::MouseInput {
            state: ElementState::Pressed,
            button: MouseButton::Left,
        }),
        "no button press: {evs:?}"
    );

    // Focus is lost while both are held: each must be released, and focus reported.
    unsafe { PostMessageW(hwnd, WM_KILLFOCUS, 0, 0) };
    let evs = pump(&mut el, &mut q);
    assert!(evs.contains(&WindowEvent::Focused(false)), "{evs:?}");
    assert!(
        evs.contains(&WindowEvent::KeyboardInput {
            state: ElementState::Released,
            key_code: KeyCode::A,
            physical_key: PhysicalKey::Code(KeyCode::A),
        }),
        "key not released on focus loss: {evs:?}"
    );
    assert!(
        evs.contains(&WindowEvent::MouseInput {
            state: ElementState::Released,
            button: MouseButton::Left,
        }),
        "button not released on focus loss: {evs:?}"
    );

    // Nothing is still held, so a second focus loss adds no release events.
    unsafe { PostMessageW(hwnd, WM_KILLFOCUS, 0, 0) };
    let evs = pump(&mut el, &mut q);
    assert!(
        !evs.iter().any(|e| matches!(
            e,
            WindowEvent::KeyboardInput {
                state: ElementState::Released,
                ..
            } | WindowEvent::MouseInput {
                state: ElementState::Released,
                ..
            }
        )),
        "duplicate release: {evs:?}"
    );

    // Losing mouse capture releases a held button too.
    unsafe { PostMessageW(hwnd, WM_LBUTTONDOWN, 0, 0) };
    pump(&mut el, &mut q);
    unsafe { PostMessageW(hwnd, WM_CAPTURECHANGED, 0, 0) };
    let evs = pump(&mut el, &mut q);
    assert!(
        evs.contains(&WindowEvent::MouseInput {
            state: ElementState::Released,
            button: MouseButton::Left,
        }),
        "button not released on capture loss: {evs:?}"
    );

    drop(w);
    pump(&mut el, &mut q);
}
