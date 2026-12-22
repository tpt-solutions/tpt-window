// SPDX-License-Identifier: MIT OR Apache-2.0
//! Injects a real touch contact into a visible Win32 window and checks the event.
//!
//! Checks the contact (`Started`) at the injected point, and the lift (`Ended`). The
//! lift is injected right after the contact, from the same thread, while the main
//! thread keeps pumping messages. Earlier lift injections returned ERROR_TIMEOUT;
//! the cause was not established.
#![cfg(windows)]

use raw_window_handle::RawWindowHandle;
use tpt_window_core::*;
use tpt_window_sys_win32::new_event_loop;
use windows_sys::Win32::Foundation::{GetLastError, HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::UI::Input::Pointer::{
    InitializeTouchInjection, InjectTouchInput, POINTER_FLAG_DOWN, POINTER_FLAG_INCONTACT,
    POINTER_FLAG_INRANGE, POINTER_FLAG_UP, POINTER_TOUCH_INFO, TOUCH_FEEDBACK_NONE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::PT_TOUCH;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
};

fn contact(x: i32, y: i32) -> POINTER_TOUCH_INFO {
    let mut info = POINTER_TOUCH_INFO::default();
    info.pointerInfo.pointerType = PT_TOUCH;
    info.pointerInfo.pointerId = 0;
    info.pointerInfo.ptPixelLocation = POINT { x, y };
    info.pointerInfo.pointerFlags =
        POINTER_FLAG_DOWN | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT;
    // A zero touch mask (no contact geometry) is the form that injects here. The
    // backend reads only the contact point.
    info.touchMask = 0;
    info
}

/// Both tests inject into the same touch device and create topmost windows, so they
/// must not run at the same time.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// Polls until `done` returns true or a deadline passes, collecting events on the way.
///
/// The deadline is generous: a touch injected from another thread is delivered by
/// the system after `InjectTouchInput` returns, and a fixed count of polls gave up
/// before it arrived under load.
fn collect(
    el: &mut EventLoop,
    q: &mut EventQueue,
    done: impl Fn(&[WindowEvent]) -> bool,
) -> Vec<WindowEvent> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut all = Vec::new();
    loop {
        el.poll_events(&mut EventSink::new(q));
        all.extend(q.drain().map(|e| e.event));
        if done(&all) || std::time::Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    all
}

/// Pumps messages for about a second without waiting for any event.
fn settle(el: &mut EventLoop, q: &mut EventQueue) {
    for _ in 0..100 {
        el.poll_events(&mut EventSink::new(q));
        q.drain().for_each(drop);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// The contact moves across threads, so it needs a `Send` wrapper. Its only pointer
/// field (the HANDLE) is null.
struct SendContact(POINTER_TOUCH_INFO);
// SAFETY: see above; the contact holds no thread-bound resource.
unsafe impl Send for SendContact {}

impl SendContact {
    // A method call makes the closure capture the whole wrapper, not its field.
    fn into_inner(self) -> POINTER_TOUCH_INFO {
        self.0
    }
}

#[test]
fn injected_touch_down_is_reported_at_the_contact_point() {
    let _serial = serial();
    let mut el = new_event_loop().expect("event loop");
    let mut q = EventQueue::with_capacity(1024);
    let w = WindowBuilder::new()
        .with_title("tpt-window touch test")
        .with_position(LogicalPosition::new(100.0, 100.0))
        .with_inner_size(LogicalSize::new(400.0, 300.0))
        .build(&el)
        .expect("window");
    // Let the window come up before touching it. Make it topmost so the contact at
    // its center lands on it and not on another window.
    collect(&mut el, &mut q, |_| w.is_visible());
    if let Ok(RawWindowHandle::Win32(h)) = w.raw_window_handle() {
        let hwnd = h.hwnd.get() as HWND;
        unsafe { SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE) };
    }
    settle(&mut el, &mut q);
    let pos = w.position();
    let size = w.size();
    let (cx, cy) = (
        pos.x + size.width as i32 / 2,
        pos.y + size.height as i32 / 2,
    );

    let ok = unsafe { InitializeTouchInjection(10, TOUCH_FEEDBACK_NONE) };
    assert_ne!(ok, 0, "InitializeTouchInjection failed");

    // InjectTouchInput waits until the target thread handles the contact, so inject
    // from another thread while this one keeps pumping messages.
    let contact = SendContact(contact(cx, cy));
    let injector = std::thread::spawn(move || {
        let arr = [contact.into_inner()];
        let r = unsafe { InjectTouchInput(1, arr.as_ptr()) };
        (r, unsafe { GetLastError() })
    });
    let evs = collect(&mut el, &mut q, |evs| {
        evs.iter()
            .any(|e| matches!(e, WindowEvent::Touch(t) if t.phase == TouchPhase::Started))
    });
    let (r, err) = injector.join().expect("inject thread");
    assert_ne!(r, 0, "touch down injection failed: GetLastError={err}");

    let touches: Vec<TouchEvent> = evs
        .iter()
        .filter_map(|e| match e {
            WindowEvent::Touch(t) => Some(*t),
            _ => None,
        })
        .collect();
    let started = touches
        .iter()
        .find(|t| t.phase == TouchPhase::Started)
        .unwrap_or_else(|| panic!("no Started touch in {evs:?}"));
    // The contact was injected at the center of the outer frame. Client coordinates
    // are relative to the client origin, which sits inside the frame.
    let mut origin = POINT { x: 0, y: 0 };
    if let Ok(RawWindowHandle::Win32(h)) = w.raw_window_handle() {
        unsafe { ClientToScreen(h.hwnd.get() as HWND, &mut origin) };
    }
    let expected = (f64::from(cx - origin.x), f64::from(cy - origin.y));
    assert!(
        (started.position.x - expected.0).abs() <= 2.0
            && (started.position.y - expected.1).abs() <= 2.0,
        "touch at {:?}, expected {expected:?}",
        started.position
    );
}

/// A contact frame with the given flags at the same point (used for the lift).
fn frame(x: i32, y: i32, flags: u32) -> POINTER_TOUCH_INFO {
    let mut info = contact(x, y);
    info.pointerInfo.pointerFlags = flags;
    info
}

#[test]
fn injected_touch_lift_is_reported_as_ended() {
    let _serial = serial();
    let mut el = new_event_loop().expect("event loop");
    let mut q = EventQueue::with_capacity(1024);
    let w = WindowBuilder::new()
        .with_title("tpt-window touch lift test")
        .with_position(LogicalPosition::new(100.0, 100.0))
        .with_inner_size(LogicalSize::new(400.0, 300.0))
        .build(&el)
        .expect("window");
    collect(&mut el, &mut q, |_| w.is_visible());
    if let Ok(RawWindowHandle::Win32(h)) = w.raw_window_handle() {
        let hwnd = h.hwnd.get() as HWND;
        unsafe { SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE) };
    }
    settle(&mut el, &mut q);
    let pos = w.position();
    let size = w.size();
    let (cx, cy) = (
        pos.x + size.width as i32 / 2,
        pos.y + size.height as i32 / 2,
    );

    let ok = unsafe { InitializeTouchInjection(10, TOUCH_FEEDBACK_NONE) };
    assert_ne!(ok, 0, "InitializeTouchInjection failed");

    // One injector thread sends the contact and then the lift, in order. Each call
    // blocks until the target thread handles it, so this thread keeps pumping.
    let down = SendContact(frame(
        cx,
        cy,
        POINTER_FLAG_DOWN | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT,
    ));
    let up = SendContact(frame(cx, cy, POINTER_FLAG_UP));
    let injector = std::thread::spawn(move || {
        let d = [down.into_inner()];
        let r1 = unsafe { InjectTouchInput(1, d.as_ptr()) };
        let e1 = unsafe { GetLastError() };
        let u = [up.into_inner()];
        let r2 = unsafe { InjectTouchInput(1, u.as_ptr()) };
        let e2 = unsafe { GetLastError() };
        (r1, e1, r2, e2)
    });
    let evs = collect(&mut el, &mut q, |evs| {
        evs.iter()
            .any(|e| matches!(e, WindowEvent::Touch(t) if t.phase == TouchPhase::Ended))
    });
    let (r1, e1, r2, e2) = injector.join().expect("inject thread");
    assert_ne!(r1, 0, "touch down injection failed: GetLastError={e1}");
    assert_ne!(r2, 0, "touch lift injection failed: GetLastError={e2}");
    assert!(
        evs.iter()
            .any(|e| matches!(e, WindowEvent::Touch(t) if t.phase == TouchPhase::Ended)),
        "no Ended touch in {evs:?}"
    );
}
