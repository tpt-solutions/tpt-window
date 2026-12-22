// SPDX-License-Identifier: MIT OR Apache-2.0
//! Window-state requests on a real X server. Maximize, fullscreen and always-on-top are sent as
//! `_NET_WM_STATE` client messages to the root window; decorations are set through the Motif
//! hints property on the window. A second connection selects SubstructureRedirect on the root
//! window, so it receives the requests, and the test checks their contents. This needs an X
//! server with no window manager running (Xvfb in CI), so the test skips when one is present.
#![cfg(target_os = "linux")]

use std::ffi::{c_int, c_long, c_uchar, c_ulong};
use std::time::{Duration, Instant};

use raw_window_handle::RawWindowHandle;
use tpt_window_core::*;
use tpt_window_sys_x11::new_event_loop;
use x11_dl::xlib;

/// Atoms the test needs, interned on its own connection.
struct Atoms {
    state: c_ulong,
    horz: c_ulong,
    vert: c_ulong,
    fullscreen: c_ulong,
    above: c_ulong,
    motif: c_ulong,
    supporting_wm: c_ulong,
}

/// One state request as the monitor connection saw it.
#[derive(Debug, PartialEq)]
struct StateRequest {
    window: c_ulong,
    action: c_long,
    first: c_ulong,
    second: c_ulong,
}

fn pump(el: &mut EventLoop, q: &mut EventQueue) {
    el.poll_events(&mut EventSink::new(q));
    q.drain().for_each(drop);
}

/// Reads queued `_NET_WM_STATE` client messages for up to `wait`.
unsafe fn collect_requests(
    xlib: &xlib::Xlib,
    dpy: *mut xlib::Display,
    atoms: &Atoms,
    wait: Duration,
) -> Vec<StateRequest> {
    let mut found = Vec::new();
    let end = Instant::now() + wait;
    loop {
        // SAFETY: `dpy` is open for the whole test, and the event is fully written by XNextEvent
        // before it is read.
        unsafe {
            while (xlib.XPending)(dpy) > 0 {
                let mut ev: xlib::XEvent = std::mem::zeroed();
                (xlib.XNextEvent)(dpy, &mut ev);
                if ev.get_type() == xlib::ClientMessage {
                    let msg = ev.client_message;
                    if msg.message_type == atoms.state {
                        let longs = msg.data.as_longs();
                        found.push(StateRequest {
                            window: msg.window,
                            action: longs[0],
                            first: longs[1] as c_ulong,
                            second: longs[2] as c_ulong,
                        });
                    }
                }
            }
        }
        if Instant::now() >= end {
            return found;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The Motif hints property on `window`: `Some(flags, decorations)` when set, `None` when absent.
unsafe fn motif_hints(
    xlib: &xlib::Xlib,
    dpy: *mut xlib::Display,
    window: c_ulong,
    atoms: &Atoms,
) -> Option<(c_ulong, c_ulong)> {
    let mut actual_type = 0;
    let mut actual_format: c_int = 0;
    let mut nitems = 0;
    let mut after = 0;
    let mut data: *mut c_uchar = std::ptr::null_mut();
    // SAFETY: all out-pointers are valid; the data is freed with XFree below when returned.
    let status = unsafe {
        (xlib.XGetWindowProperty)(
            dpy,
            window,
            atoms.motif,
            0,
            5,
            xlib::False,
            atoms.motif,
            &mut actual_type,
            &mut actual_format,
            &mut nitems,
            &mut after,
            &mut data,
        )
    };
    if status != 0 || actual_type == 0 || nitems < 3 {
        if !data.is_null() {
            unsafe { (xlib.XFree)(data.cast()) };
        }
        return None;
    }
    // Format 32 means each item is a C long, so read them as longs.
    let longs = unsafe { std::slice::from_raw_parts(data.cast::<c_long>(), nitems as usize) };
    let result = (longs[0] as c_ulong, longs[2] as c_ulong);
    unsafe { (xlib.XFree)(data.cast()) };
    Some(result)
}

#[test]
fn window_state_requests_reach_the_window_manager_channel() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("skipping: no DISPLAY");
        return;
    }
    let Ok(xlib) = xlib::Xlib::open() else {
        eprintln!("skipping: libX11 not available");
        return;
    };
    // SAFETY: a null name opens the default display; it is closed at the end of the test.
    let dpy = unsafe { (xlib.XOpenDisplay)(std::ptr::null()) };
    if dpy.is_null() {
        eprintln!("skipping: cannot open display");
        return;
    }

    // SAFETY: `dpy` is live until the close at the end of the test.
    let root = unsafe { (xlib.XDefaultRootWindow)(dpy) };
    let intern =
        |name: &std::ffi::CStr| unsafe { (xlib.XInternAtom)(dpy, name.as_ptr(), xlib::False) };
    let atoms = Atoms {
        state: intern(c"_NET_WM_STATE"),
        horz: intern(c"_NET_WM_STATE_MAXIMIZED_HORZ"),
        vert: intern(c"_NET_WM_STATE_MAXIMIZED_VERT"),
        fullscreen: intern(c"_NET_WM_STATE_FULLSCREEN"),
        above: intern(c"_NET_WM_STATE_ABOVE"),
        motif: intern(c"_MOTIF_WM_HINTS"),
        supporting_wm: intern(c"_NET_SUPPORTING_WM_CHECK"),
    };

    // A window manager advertises itself on the root window. Its requests would be handled by
    // it rather than by us, so skip when one is running.
    let mut actual_type = 0;
    let mut actual_format: c_int = 0;
    let mut nitems = 0;
    let mut after = 0;
    let mut data: *mut c_uchar = std::ptr::null_mut();
    // SAFETY: out-pointers are valid; the property data is freed when returned.
    let wm = unsafe {
        (xlib.XGetWindowProperty)(
            dpy,
            root,
            atoms.supporting_wm,
            0,
            1,
            xlib::False,
            xlib::XA_WINDOW,
            &mut actual_type,
            &mut actual_format,
            &mut nitems,
            &mut after,
            &mut data,
        )
    };
    if !data.is_null() {
        unsafe { (xlib.XFree)(data.cast()) };
    }
    if wm == 0 && actual_type != 0 {
        eprintln!("skipping: a window manager is running");
        unsafe { (xlib.XCloseDisplay)(dpy) };
        return;
    }

    // Take the requests the backend sends to the root window. No window manager runs, so this
    // connection can select SubstructureRedirect there.
    // SAFETY: the root window is valid on this display.
    unsafe { (xlib.XSelectInput)(dpy, root, xlib::SubstructureRedirectMask) };
    unsafe { (xlib.XSync)(dpy, xlib::False) };

    let mut el = new_event_loop().expect("open the X display");
    let mut q = EventQueue::with_capacity(1024);
    let w = WindowBuilder::new()
        .with_title("tpt-window state test")
        .with_inner_size(LogicalSize::new(300.0, 200.0))
        .build(&el)
        .expect("create window");
    let window = match w.raw_window_handle().expect("handle") {
        RawWindowHandle::Xlib(h) => h.window,
        other => panic!("unexpected handle {other:?}"),
    };
    pump(&mut el, &mut q);
    // Drain anything the window created with.
    unsafe { collect_requests(&xlib, dpy, &atoms, Duration::from_millis(50)) };

    // Maximize on, then off. Both are the horizontal and vertical pair.
    w.set_maximized(true);
    pump(&mut el, &mut q);
    let got = unsafe { collect_requests(&xlib, dpy, &atoms, Duration::from_millis(300)) };
    assert!(
        got.contains(&StateRequest {
            window,
            action: 1,
            first: atoms.horz,
            second: atoms.vert,
        }),
        "maximize on not sent: {got:?}"
    );

    w.set_maximized(false);
    pump(&mut el, &mut q);
    let got = unsafe { collect_requests(&xlib, dpy, &atoms, Duration::from_millis(300)) };
    assert!(
        got.contains(&StateRequest {
            window,
            action: 0,
            first: atoms.horz,
            second: atoms.vert,
        }),
        "maximize off not sent: {got:?}"
    );

    w.set_fullscreen(true);
    pump(&mut el, &mut q);
    let got = unsafe { collect_requests(&xlib, dpy, &atoms, Duration::from_millis(300)) };
    assert!(
        got.contains(&StateRequest {
            window,
            action: 1,
            first: atoms.fullscreen,
            second: 0,
        }),
        "fullscreen on not sent: {got:?}"
    );

    w.set_always_on_top(true);
    pump(&mut el, &mut q);
    let got = unsafe { collect_requests(&xlib, dpy, &atoms, Duration::from_millis(300)) };
    assert!(
        got.contains(&StateRequest {
            window,
            action: 1,
            first: atoms.above,
            second: 0,
        }),
        "always on top not sent: {got:?}"
    );

    // Decorations go through the Motif hints on the window itself, which is readable without a
    // window manager.
    w.set_decorations(false);
    pump(&mut el, &mut q);
    unsafe { (xlib.XSync)(dpy, xlib::False) };
    let hints = unsafe { motif_hints(&xlib, dpy, window, &atoms) };
    assert_eq!(
        hints,
        Some((1 << 1, 0)),
        "decorations off should set the Motif hints to no decorations"
    );

    w.set_decorations(true);
    pump(&mut el, &mut q);
    unsafe { (xlib.XSync)(dpy, xlib::False) };
    assert_eq!(
        unsafe { motif_hints(&xlib, dpy, window, &atoms) },
        None,
        "decorations on should delete the Motif hints"
    );

    drop(w);
    unsafe { (xlib.XCloseDisplay)(dpy) };
}
