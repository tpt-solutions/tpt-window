// SPDX-License-Identifier: MIT OR Apache-2.0
//! Web (WASM) backend for tpt-window, using `web-sys` and a `<canvas>` per window.
//!
//! * DOM listeners push into a pre-allocated ring; `poll` drains it into the caller's
//!   sink. A browser cannot block, so `wait` behaves like `poll`.
//! * Each window owns one canvas appended to `<body>`. The canvas backing store is sized
//!   in physical pixels (`css size * devicePixelRatio`).
//! * Listener closures are intentionally leaked (`forget`) for the page lifetime.
//! * `WindowBackend` requires `Send + Sync`; wasm32-unknown-unknown is single-threaded
//!   (no `atomics` target feature), which is what makes the `unsafe impl`s below sound.
//!
//! **Status:** rendering verified in Edge (WebGPU). Input and resize verified in Chromium with the
//! `browser-check` harness. Firefox and Safari are not verified (see todo.md).
#![cfg(target_arch = "wasm32")]
#![warn(missing_docs)]

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, WebCanvasWindowHandle, WebDisplayHandle,
};
use tpt_window_core::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;
use web_sys::{
    Document, Event as DomEvent, EventTarget, FocusEvent, HtmlCanvasElement, KeyboardEvent,
    MouseEvent, TouchEvent, WheelEvent,
};

type Pending = Rc<RefCell<EventQueue>>;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Creates an [`EventLoop`] backed by the browser.
pub fn new_event_loop() -> Result<EventLoop, WindowError> {
    let window = web_sys::window().ok_or(WindowError::Unsupported("no global window"))?;
    window
        .document()
        .ok_or(WindowError::Unsupported("no document"))?;
    Ok(EventLoop::with_backend(Box::new(WebEventLoop {
        // Shared with every window through the same thread-local ring.
        pending: PENDING.with(|p| p.clone()),
        exit: Arc::new(AtomicBool::new(false)),
    })))
}

struct WebEventLoop {
    pending: Pending,
    exit: Arc<AtomicBool>,
}

impl WebEventLoop {
    fn deliver(&self, sink: &mut EventSink<'_>) -> PollStatus {
        let delivered = sink.drain_pending(&mut self.pending.borrow_mut());
        if self.exit.load(Ordering::Acquire) {
            PollStatus::Exit
        } else if delivered {
            PollStatus::Events
        } else {
            PollStatus::Idle
        }
    }
}

impl EventLoopBackend for WebEventLoop {
    fn monitors(&self) -> Vec<tpt_window_core::MonitorInfo> {
        // The page sees the screen it is on. Its size is in CSS pixels, so it is scaled by the
        // device pixel ratio to match the physical sizes the windows report.
        let Some(screen) = web_sys::window().and_then(|w| w.screen().ok()) else {
            return Vec::new();
        };
        let dpr = Ctx::dpr();
        let w = screen.width().unwrap_or(0).max(0) as f64 * dpr;
        let h = screen.height().unwrap_or(0).max(0) as f64 * dpr;
        vec![tpt_window_core::MonitorInfo {
            name: None,
            position: PhysicalPosition::new(0, 0),
            size: PhysicalSize::new(w.round() as u32, h.round() as u32),
            scale_factor: dpr,
            primary: true,
        }]
    }

    fn poll(&mut self, sink: &mut EventSink<'_>) -> PollStatus {
        self.deliver(sink)
    }

    fn wait(&mut self, sink: &mut EventSink<'_>, _timeout: Duration) -> PollStatus {
        // Browsers cannot block the main thread; behave like poll.
        self.deliver(sink)
    }

    fn request_exit(&self) {
        self.exit.store(true, Ordering::Release);
    }

    fn create_window(
        &self,
        attrs: &WindowAttributes,
    ) -> Result<Arc<dyn WindowBackend>, WindowError> {
        let win = web_sys::window().ok_or(WindowError::Unsupported("no global window"))?;
        let doc: Document = win
            .document()
            .ok_or(WindowError::Unsupported("no document"))?;
        let canvas: HtmlCanvasElement = doc
            .create_element("canvas")
            .map_err(js_err)?
            .dyn_into()
            .map_err(|_| WindowError::Os("not a canvas".into()))?;
        canvas.set_tab_index(0); // focusable, so it receives key events
        let style = canvas.style();
        let logical = attrs.inner_size.unwrap_or(LogicalSize::new(800.0, 600.0));
        style
            .set_property("width", &format!("{}px", logical.width))
            .map_err(js_err)?;
        style
            .set_property("height", &format!("{}px", logical.height))
            .map_err(js_err)?;
        if !attrs.visible {
            style.set_property("display", "none").map_err(js_err)?;
        }
        doc.body()
            .ok_or(WindowError::Unsupported("no body"))?
            .append_child(&canvas)
            .map_err(js_err)?;
        doc.set_title(&attrs.title);

        let dpr = win.device_pixel_ratio();
        let size = logical.to_physical(dpr);
        canvas.set_width(size.width);
        canvas.set_height(size.height);

        let id = WindowId(NEXT_ID.fetch_add(1, Ordering::Relaxed));
        let state = SharedWindowState::new(WindowState {
            size,
            position: PhysicalPosition::new(0, 0),
            scale_factor: dpr,
            focused: false,
            visible: attrs.visible,
        });
        let pending = PENDING.with(|p| p.clone());
        let ctx = Rc::new(Ctx {
            id,
            state: state.clone(),
            pending,
            canvas: canvas.clone(),
            listeners: RefCell::new(Vec::new()),
            modifiers: Cell::new(0),
            observer: RefCell::new(None),
            theme: RefCell::new(None),
            last_theme: Cell::new(None),
            window_listeners: RefCell::new(Vec::new()),
            buttons_pressed: Cell::new(0),
            dpr_query: RefCell::new(None),
            dpr_retired: RefCell::new(Vec::new()),
        });
        install_listeners(&ctx);
        ctx.sync_size();
        ctx.watch_dpr();
        // The page's light or dark preference. It is reported once when the window is made, and
        // again whenever the browser's setting changes.
        if let Some(query) = web_sys::window()
            .and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten())
        {
            ctx.sync_theme(&query);
            let c = ctx.clone();
            let q = query.clone();
            let listener: DomListener =
                Closure::<dyn FnMut(DomEvent)>::new(move |_e: DomEvent| c.sync_theme(&q));
            let _ =
                query.add_event_listener_with_callback("change", listener.as_ref().unchecked_ref());
            *ctx.theme.borrow_mut() = Some((query, listener));
        }
        Ok(Arc::new(WebWindow {
            ctx,
            handle: Box::new(JsValue::from(canvas)),
        }))
    }
}

thread_local! {
    // One ring per page, shared by the event loop and all windows.
    static PENDING: Pending = Rc::new(RefCell::new(new_pending_queue()));
}

fn js_err(e: JsValue) -> WindowError {
    WindowError::Os(format!("{e:?}"))
}

/// A DOM event callback, owned so it can be removed.
type DomListener = Closure<dyn FnMut(DomEvent)>;
/// The ResizeObserver callback.
type ObserverCallback = Closure<dyn FnMut(js_sys::Array)>;

struct Ctx {
    id: WindowId,
    state: Arc<SharedWindowState>,
    pending: Pending,
    canvas: HtmlCanvasElement,
    /// Canvas listeners, kept so `WebWindow::drop` can remove them. Each closure holds an
    /// `Rc<Ctx>`, so removing them is also what breaks that reference cycle.
    listeners: RefCell<Vec<(&'static str, DomListener)>>,
    /// Last modifier state reported (`ModifiersState` bits), so changes are sent once.
    modifiers: Cell<u8>,
    /// The ResizeObserver and its callback, kept for the same reason.
    observer: RefCell<Option<(web_sys::ResizeObserver, ObserverCallback)>>,
    /// The `prefers-color-scheme` query and its change listener, removed on drop.
    theme: RefCell<Option<(web_sys::MediaQueryList, DomListener)>>,
    /// The last theme reported, so `ThemeChanged` is sent only on a change.
    last_theme: Cell<Option<Theme>>,
    /// Document-level listeners (pointer release outside the canvas), removed on drop.
    window_listeners: RefCell<Vec<(&'static str, DomListener)>>,
    /// Mouse buttons pressed on the canvas (bit = `MouseButton` index), so a release
    /// elsewhere on the page is reported only for a press that started on the canvas.
    buttons_pressed: Cell<u8>,
    /// The `(resolution: Ndppx)` query that tells when the device pixel ratio changes, and its
    /// listener. Replaced each time the ratio changes, since the query names one ratio.
    dpr_query: RefCell<Option<(web_sys::MediaQueryList, DomListener)>>,
    /// Listeners replaced by a new DPR query. They are kept until drop, because a listener
    /// cannot be freed while its own call is still on the stack.
    dpr_retired: RefCell<Vec<(web_sys::MediaQueryList, DomListener)>>,
}

impl Ctx {
    fn push(&self, event: WindowEvent) {
        self.pending.borrow_mut().push(Event {
            window: self.id,
            event,
        });
    }

    fn dpr() -> f64 {
        web_sys::window().map_or(1.0, |w| w.device_pixel_ratio())
    }

    /// Watches for the device pixel ratio to change, which a window moved to another display
    /// causes without any change to the CSS size. A `(resolution)` query names one ratio, so
    /// when it fires the query is replaced for the new ratio.
    fn watch_dpr(self: &Rc<Self>) {
        let Some(win) = web_sys::window() else { return };
        let query_text = format!("(resolution: {}dppx)", Self::dpr());
        let Some(query) = win.match_media(&query_text).ok().flatten() else {
            return;
        };
        let c = self.clone();
        let listener: DomListener = Closure::<dyn FnMut(DomEvent)>::new(move |_e: DomEvent| {
            c.sync_size();
            c.watch_dpr();
        });
        let _ = query.add_event_listener_with_callback("change", listener.as_ref().unchecked_ref());
        if let Some(old) = self.dpr_query.borrow_mut().replace((query, listener)) {
            self.dpr_retired.borrow_mut().push(old);
        }
    }

    /// Re-reads the CSS size and DPR, resizes the backing store, emits events.
    fn sync_size(&self) {
        let dpr = Self::dpr();
        let w = (f64::from(self.canvas.client_width()) * dpr)
            .round()
            .max(0.0) as u32;
        let h = (f64::from(self.canvas.client_height()) * dpr)
            .round()
            .max(0.0) as u32;
        // A hidden or collapsed canvas has no size to draw into. Keep the last real size, so
        // wgpu never sees a zero-sized surface.
        if w == 0 || h == 0 {
            return;
        }
        let size = PhysicalSize::new(w, h);
        let old = self.state.snapshot();
        if w > 0 && h > 0 && (old.size != size || self.canvas.width() != w) {
            self.canvas.set_width(w);
            self.canvas.set_height(h);
        }
        let scale_changed = (old.scale_factor - dpr).abs() > f64::EPSILON;
        self.state.update(|s| {
            s.size = size;
            s.scale_factor = dpr;
        });
        if scale_changed {
            self.push(WindowEvent::ScaleFactorChanged {
                scale_factor: dpr,
                new_inner_size: size,
            });
        }
        if old.size != size {
            self.push(WindowEvent::Resized(size));
        }
    }

    /// Reads the page's light or dark preference and reports it if it changed.
    fn sync_theme(&self, query: &web_sys::MediaQueryList) {
        let theme = if query.matches() {
            Theme::Dark
        } else {
            Theme::Light
        };
        if self.last_theme.replace(Some(theme)) != Some(theme) {
            self.push(WindowEvent::ThemeChanged(theme));
        }
    }

    /// Sends `ModifiersChanged` when the modifier state differs from the last report.
    fn sync_modifiers(&self, mods: ModifiersState) {
        if self.modifiers.replace(mods.bits()) != mods.bits() {
            self.push(WindowEvent::ModifiersChanged(mods));
        }
    }

    fn mouse_pos(&self, e: &MouseEvent) -> PhysicalPosition<f64> {
        let dpr = Self::dpr();
        PhysicalPosition::new(f64::from(e.offset_x()) * dpr, f64::from(e.offset_y()) * dpr)
    }
}

fn listen<E: JsCast + 'static>(ctx: &Ctx, name: &'static str, mut f: impl FnMut(E) + 'static) {
    let closure =
        Closure::<dyn FnMut(DomEvent)>::new(move |e: DomEvent| f(e.unchecked_into::<E>()));
    let target: &EventTarget = ctx.canvas.as_ref();
    let _ = target.add_event_listener_with_callback(name, closure.as_ref().unchecked_ref());
    ctx.listeners.borrow_mut().push((name, closure));
}

/// Like [`listen`], for events that must reach the document (pointer release).
fn listen_window<E: JsCast + 'static>(
    ctx: &Ctx,
    name: &'static str,
    mut f: impl FnMut(E) + 'static,
) {
    let closure =
        Closure::<dyn FnMut(DomEvent)>::new(move |e: DomEvent| f(e.unchecked_into::<E>()));
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        let target: &EventTarget = doc.as_ref();
        let _ = target.add_event_listener_with_callback(name, closure.as_ref().unchecked_ref());
    }
    ctx.window_listeners.borrow_mut().push((name, closure));
}

/// Index of a button in `Ctx::buttons_pressed` (0..8). Buttons beyond the eighth share bit 7.
fn button_index(b: MouseButton) -> u8 {
    match b {
        MouseButton::Left => 0,
        MouseButton::Middle => 1,
        MouseButton::Right => 2,
        MouseButton::Back => 3,
        MouseButton::Forward => 4,
        MouseButton::Other(n) => (n.min(7)) as u8,
    }
}

fn button(b: i16) -> MouseButton {
    match b {
        0 => MouseButton::Left,
        1 => MouseButton::Middle,
        2 => MouseButton::Right,
        3 => MouseButton::Back,
        4 => MouseButton::Forward,
        n => MouseButton::Other(n.max(0) as u16),
    }
}

fn install_listeners(ctx: &Rc<Ctx>) {
    let c = ctx.clone();
    listen(ctx, "mousemove", move |e: MouseEvent| {
        c.push(WindowEvent::CursorMoved {
            position: c.mouse_pos(&e),
            pressure: 0.0,
        });
    });
    let c = ctx.clone();
    listen(ctx, "mouseenter", move |_: DomEvent| {
        c.push(WindowEvent::CursorEntered)
    });
    let c = ctx.clone();
    listen(ctx, "mouseleave", move |_: DomEvent| {
        c.push(WindowEvent::CursorLeft)
    });
    let c = ctx.clone();
    listen(ctx, "mousedown", move |e: MouseEvent| {
        let b = button(e.button());
        c.buttons_pressed
            .set(c.buttons_pressed.get() | (1 << button_index(b)));
        let _ = c.canvas.focus();
        c.push(WindowEvent::MouseInput {
            state: ElementState::Pressed,
            button: b,
        });
    });
    // Released on the document, not the canvas, so a drag that ends outside the canvas still
    // reports its release. Only a button pressed on the canvas is reported.
    let c = ctx.clone();
    listen_window(ctx, "mouseup", move |e: MouseEvent| {
        let b = button(e.button());
        let bit = 1 << button_index(b);
        if c.buttons_pressed.get() & bit != 0 {
            c.buttons_pressed.set(c.buttons_pressed.get() & !bit);
            c.push(WindowEvent::MouseInput {
                state: ElementState::Released,
                button: b,
            });
        }
    });
    let c = ctx.clone();
    listen(ctx, "contextmenu", move |e: DomEvent| {
        e.prevent_default();
        let _ = &c;
    });
    let c = ctx.clone();
    listen(ctx, "wheel", move |e: WheelEvent| {
        e.prevent_default();
        // Web y grows downwards; flip so positive means "scroll up", matching Win32.
        let delta = if e.delta_mode() == 0 {
            MouseScrollDelta::PixelDelta {
                x: e.delta_x(),
                y: -e.delta_y(),
            }
        } else {
            MouseScrollDelta::LineDelta {
                x: e.delta_x() as f32,
                y: -e.delta_y() as f32,
            }
        };
        c.push(WindowEvent::MouseWheel {
            delta,
            phase: TouchPhase::Moved,
        });
    });

    for (name, state) in [
        ("keydown", ElementState::Pressed),
        ("keyup", ElementState::Released),
    ] {
        let c = ctx.clone();
        listen(ctx, name, move |e: KeyboardEvent| {
            c.sync_modifiers(ModifiersState::new(
                e.shift_key(),
                e.ctrl_key(),
                e.alt_key(),
                e.meta_key(),
            ));
            let key_code = key_code(&e);
            // Keys go to the application, not the page. Shortcuts with Ctrl or Meta keep their
            // browser meaning (reload, tab switch), and IME composition is left alone.
            if state == ElementState::Pressed
                && !e.ctrl_key()
                && !e.meta_key()
                && !e.is_composing()
                && e.key() != "Process"
            {
                e.prevent_default();
            }
            c.push(WindowEvent::KeyboardInput {
                state,
                key_code,
                physical_key: PhysicalKey::Code(code_to_key(&e.code())),
            });
            // Printable single characters become text, unless a shortcut modifier is held.
            if state == ElementState::Pressed && !e.ctrl_key() && !e.meta_key() {
                let k = e.key();
                if k.chars().count() == 1 {
                    c.push(WindowEvent::Ime(ImeEvent::Commit {
                        text: ImeText::new(&k),
                        continued: false,
                    }));
                }
            }
        });
    }

    for name in ["focus", "blur"] {
        let c = ctx.clone();
        let focused = name == "focus";
        listen(ctx, name, move |_: FocusEvent| {
            c.state.update(|s| s.focused = focused);
            if !focused {
                // Keys released while the page is not focused send no events, so clear them.
                c.sync_modifiers(ModifiersState::empty());
            }
            c.push(WindowEvent::Focused(focused));
        });
    }

    for (name, phase) in [
        ("touchstart", TouchPhase::Started),
        ("touchmove", TouchPhase::Moved),
        ("touchend", TouchPhase::Ended),
        ("touchcancel", TouchPhase::Cancelled),
    ] {
        let c = ctx.clone();
        listen(ctx, name, move |e: TouchEvent| {
            e.prevent_default();
            let rect = c.canvas.get_bounding_client_rect();
            let dpr = Ctx::dpr();
            let list = e.changed_touches();
            for i in 0..list.length() {
                if let Some(touch) = list.get(i) {
                    c.push(WindowEvent::Touch(tpt_window_core::TouchEvent {
                        id: touch.identifier() as u64,
                        phase,
                        position: PhysicalPosition::new(
                            (f64::from(touch.client_x()) - rect.left()) * dpr,
                            (f64::from(touch.client_y()) - rect.top()) * dpr,
                        ),
                        force: touch.force(),
                    }));
                }
            }
        });
    }

    // Resize via ResizeObserver (catches container-driven changes too).
    let c = ctx.clone();
    let cb = Closure::<dyn FnMut(js_sys::Array)>::new(move |_entries: js_sys::Array| c.sync_size());
    if let Ok(observer) = web_sys::ResizeObserver::new(cb.as_ref().unchecked_ref()) {
        observer.observe(&ctx.canvas);
        *ctx.observer.borrow_mut() = Some((observer, cb));
    }
}

/// Layout-translated key: single letters/digits from `KeyboardEvent.key`, otherwise by code.
fn key_code(e: &KeyboardEvent) -> KeyCode {
    let k = e.key();
    let mut chars = k.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_alphabetic() {
            return code_to_key(&format!("Key{}", c.to_ascii_uppercase()));
        }
        if c.is_ascii_digit() {
            return code_to_key(&format!("Digit{c}"));
        }
    }
    code_to_key(&e.code())
}

fn code_to_key(code: &str) -> KeyCode {
    use KeyCode::*;
    if let Some(l) = code.strip_prefix("Key") {
        if let Some(c) = l.chars().next().filter(|c| c.is_ascii_uppercase()) {
            return LETTERS[(c as u8 - b'A') as usize];
        }
    }
    if let Some(d) = code.strip_prefix("Digit") {
        if let Some(c) = d.chars().next().filter(char::is_ascii_digit) {
            return DIGITS[(c as u8 - b'0') as usize];
        }
    }
    if let Some(n) = code.strip_prefix("Numpad") {
        if let Some(c) = n.chars().next().filter(char::is_ascii_digit) {
            return NUMPAD[(c as u8 - b'0') as usize];
        }
    }
    if let Some(n) = code.strip_prefix('F') {
        if let Ok(i @ 1..=12) = n.parse::<usize>() {
            return FKEYS[i - 1];
        }
    }
    match code {
        "ArrowUp" => ArrowUp,
        "ArrowDown" => ArrowDown,
        "ArrowLeft" => ArrowLeft,
        "ArrowRight" => ArrowRight,
        "Escape" => Escape,
        "Enter" => Enter,
        "Space" => Space,
        "Tab" => Tab,
        "Backspace" => Backspace,
        "Delete" => Delete,
        "Insert" => Insert,
        "Home" => Home,
        "End" => End,
        "PageUp" => PageUp,
        "PageDown" => PageDown,
        "ShiftLeft" => ShiftLeft,
        "ShiftRight" => ShiftRight,
        "ControlLeft" => ControlLeft,
        "ControlRight" => ControlRight,
        "AltLeft" => AltLeft,
        "AltRight" => AltRight,
        "MetaLeft" => SuperLeft,
        "MetaRight" => SuperRight,
        "CapsLock" => CapsLock,
        "Minus" => Minus,
        "Equal" => Equal,
        "BracketLeft" => BracketLeft,
        "BracketRight" => BracketRight,
        "Backslash" => Backslash,
        "Semicolon" => Semicolon,
        "Quote" => Quote,
        "Backquote" => Backquote,
        "Comma" => Comma,
        "Period" => Period,
        "Slash" => Slash,
        "NumpadAdd" => NumpadAdd,
        "NumpadSubtract" => NumpadSubtract,
        "NumpadMultiply" => NumpadMultiply,
        "NumpadDivide" => NumpadDivide,
        "NumpadEnter" => NumpadEnter,
        "NumpadDecimal" => NumpadDecimal,
        "NumLock" => NumLock,
        "ScrollLock" => ScrollLock,
        "PrintScreen" => PrintScreen,
        "Pause" => Pause,
        "ContextMenu" => Menu,
        "F13" => F13,
        "F14" => F14,
        "F15" => F15,
        "F16" => F16,
        "F17" => F17,
        "F18" => F18,
        "F19" => F19,
        "F20" => F20,
        "F21" => F21,
        "F22" => F22,
        "F23" => F23,
        "F24" => F24,
        "IntlBackslash" => IntlBackslash,
        "MediaPlayPause" => MediaPlayPause,
        "MediaStop" => MediaStop,
        "MediaTrackNext" => MediaTrackNext,
        "MediaTrackPrevious" => MediaTrackPrevious,
        "AudioVolumeUp" => AudioVolumeUp,
        "AudioVolumeDown" => AudioVolumeDown,
        "AudioVolumeMute" => AudioVolumeMute,
        _ => Unidentified,
    }
}

const LETTERS: [KeyCode; 26] = {
    use KeyCode::*;
    [
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    ]
};
const DIGITS: [KeyCode; 10] = {
    use KeyCode::*;
    [
        Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    ]
};
const NUMPAD: [KeyCode; 10] = {
    use KeyCode::*;
    [
        Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9,
    ]
};
const FKEYS: [KeyCode; 12] = {
    use KeyCode::*;
    [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12]
};

/// A canvas-backed window.
pub struct WebWindow {
    ctx: Rc<Ctx>,
    /// Heap-pinned `JsValue` whose address is handed out as the canvas handle.
    handle: Box<JsValue>,
}

// SAFETY: wasm32-unknown-unknown without the `atomics` feature has exactly one thread,
// so no value is ever accessed concurrently.
unsafe impl Send for WebWindow {}
unsafe impl Sync for WebWindow {}

impl Drop for WebWindow {
    fn drop(&mut self) {
        let ctx = &self.ctx;
        let target: &EventTarget = ctx.canvas.as_ref();
        for (name, closure) in ctx.listeners.borrow_mut().drain(..) {
            let _ =
                target.remove_event_listener_with_callback(name, closure.as_ref().unchecked_ref());
        }
        if let Some((observer, _callback)) = ctx.observer.borrow_mut().take() {
            observer.disconnect();
        }
        if let Some((query, listener)) = ctx.theme.borrow_mut().take() {
            let _ = query
                .remove_event_listener_with_callback("change", listener.as_ref().unchecked_ref());
        }
        for (name, closure) in ctx.window_listeners.borrow_mut().drain(..) {
            if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
                let target: &EventTarget = doc.as_ref();
                let _ = target
                    .remove_event_listener_with_callback(name, closure.as_ref().unchecked_ref());
            }
        }
        let current = ctx.dpr_query.borrow_mut().take();
        for (query, listener) in current
            .into_iter()
            .chain(ctx.dpr_retired.borrow_mut().drain(..))
        {
            let _ = query
                .remove_event_listener_with_callback("change", listener.as_ref().unchecked_ref());
        }
        ctx.push(WindowEvent::Destroyed);
    }
}

impl WindowBackend for WebWindow {
    fn id(&self) -> WindowId {
        self.ctx.id
    }

    fn state(&self) -> &Arc<SharedWindowState> {
        &self.ctx.state
    }

    fn raw_window_handle(&self) -> Result<RawWindowHandle, WindowError> {
        let ptr = NonNull::from(&*self.handle).cast::<c_void>();
        Ok(RawWindowHandle::WebCanvas(WebCanvasWindowHandle::new(ptr)))
    }

    fn raw_display_handle(&self) -> Result<RawDisplayHandle, WindowError> {
        Ok(RawDisplayHandle::Web(WebDisplayHandle::new()))
    }

    fn theme(&self) -> Option<Theme> {
        self.ctx.last_theme.get()
    }

    fn send_command(&self, command: WindowCommand) {
        let ctx = &self.ctx;
        match command {
            WindowCommand::SetTitle(t) => {
                if let Some(d) = web_sys::window().and_then(|w| w.document()) {
                    d.set_title(&t);
                }
            }
            WindowCommand::SetSize(size) => {
                let dpr = Ctx::dpr();
                let style = ctx.canvas.style();
                let _ = style.set_property("width", &format!("{}px", f64::from(size.width) / dpr));
                let _ =
                    style.set_property("height", &format!("{}px", f64::from(size.height) / dpr));
                ctx.sync_size();
            }
            WindowCommand::SetVisible(v) => {
                let _ = ctx
                    .canvas
                    .style()
                    .set_property("display", if v { "" } else { "none" });
                ctx.state.update(|s| s.visible = v);
            }
            WindowCommand::RequestRedraw => {
                let c = ctx.clone();
                let cb = Closure::once_into_js(move || c.push(WindowEvent::RedrawRequested));
                if let Some(w) = web_sys::window() {
                    let _ = w.request_animation_frame(cb.unchecked_ref());
                }
            }
            // A page cannot move its canvas relative to the screen.
            WindowCommand::SetCursorGrab(grab) => {
                // Pointer lock is the browser's version of a locked grab. A browser cannot
                // confine the pointer to the page, so `Confined` has no effect here.
                match grab {
                    CursorGrab::Locked => ctx.canvas.request_pointer_lock(),
                    CursorGrab::None => {
                        if let Some(d) = web_sys::window().and_then(|w| w.document()) {
                            d.exit_pointer_lock();
                        }
                    }
                    CursorGrab::Confined => {}
                }
            }
            // The page's icon is its favicon, which is not set from here.
            WindowCommand::SetIcon(_) => {}
            WindowCommand::SetCursorVisible(visible) => {
                let _ = ctx
                    .canvas
                    .style()
                    .set_property("cursor", if visible { "auto" } else { "none" });
            }
            WindowCommand::SetPosition(_) => {}
            // Not supported on the web; the command is accepted and has no effect.
            WindowCommand::SetImeCursorArea { .. }
            | WindowCommand::SetMinSize(..)
            | WindowCommand::SetMaxSize(..)
            | WindowCommand::SetResizable(..)
            | WindowCommand::SetMaximized(..)
            | WindowCommand::SetMinimized(..)
            | WindowCommand::SetDecorations(..)
            | WindowCommand::SetFullscreen(..)
            | WindowCommand::SetAlwaysOnTop(..) => {}
            _ => debug_assert!(
                false,
                "unhandled WindowCommand: give it an arm in this backend"
            ),
        }
    }
}
