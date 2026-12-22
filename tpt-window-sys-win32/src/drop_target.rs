// SPDX-License-Identifier: MIT OR Apache-2.0
//! OLE drop target for a window: reports files as they are dragged over it, when the drag
//! leaves, and when they are dropped.
//!
//! windows-sys has the OLE functions but not the `IDropTarget` or `IDataObject` interfaces,
//! so their vtables are written here by hand. Only the `IDataObject` methods this module
//! calls are declared; the vtable is read only up to `GetData`.
//!
//! The object is reference counted the COM way. It is created with one reference, and
//! `RegisterDragDrop` takes another. The caller then releases its own, so OLE holds the only
//! reference. `RevokeDragDrop` releases that one, and the last release frees the object.

use core::ffi::c_void;
use core::ptr::null_mut;
use std::cell::Cell;

use tpt_window_core::{WindowEvent, WindowId};
use windows_sys::Win32::Foundation::{E_NOINTERFACE, HWND, POINTL, S_OK};
use windows_sys::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, STGMEDIUM, TYMED_HGLOBAL};
use windows_sys::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT_COPY, DROPEFFECT_NONE, OleInitialize, RegisterDragDrop, ReleaseStgMedium,
    RevokeDragDrop,
};
use windows_sys::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows_sys::core::{GUID, HRESULT};

use crate::{push_event, push_path_events};

const IID_IUNKNOWN: GUID = GUID {
    data1: 0x0000_0000,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
const IID_IDROPTARGET: GUID = GUID {
    data1: 0x0000_0122,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};

fn guid_eq(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}

/// The `IDropTarget` object. The vtable pointer must stay the first field: OLE calls
/// through the object's address.
#[repr(C)]
struct DropTarget {
    vtbl: *const DropTargetVtbl,
    refs: Cell<u32>,
    window: WindowId,
    /// Whether the current drag carries files, as reported by `DragEnter`.
    hovering: Cell<bool>,
}

#[repr(C)]
struct DropTargetVtbl {
    query_interface:
        unsafe extern "system" fn(*mut DropTarget, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut DropTarget) -> u32,
    release: unsafe extern "system" fn(*mut DropTarget) -> u32,
    drag_enter:
        unsafe extern "system" fn(*mut DropTarget, *mut c_void, u32, POINTL, *mut u32) -> HRESULT,
    drag_over: unsafe extern "system" fn(*mut DropTarget, u32, POINTL, *mut u32) -> HRESULT,
    drag_leave: unsafe extern "system" fn(*mut DropTarget) -> HRESULT,
    dropped:
        unsafe extern "system" fn(*mut DropTarget, *mut c_void, u32, POINTL, *mut u32) -> HRESULT,
}

/// The start of `IDataObject`'s vtable, up to the one method this module calls.
#[repr(C)]
struct DataObjectVtbl {
    query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_data: unsafe extern "system" fn(*mut c_void, *const FORMATETC, *mut STGMEDIUM) -> HRESULT,
}

static VTBL: DropTargetVtbl = DropTargetVtbl {
    query_interface: target_query_interface,
    add_ref: target_add_ref,
    release: target_release,
    drag_enter: target_drag_enter,
    drag_over: target_drag_over,
    drag_leave: target_drag_leave,
    dropped: target_dropped,
};

unsafe extern "system" fn target_query_interface(
    this: *mut DropTarget,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: OLE passes a valid IID and output slot.
    let iid = unsafe { &*iid };
    if guid_eq(iid, &IID_IUNKNOWN) || guid_eq(iid, &IID_IDROPTARGET) {
        unsafe {
            target_add_ref(this);
            *out = this as *mut c_void;
        }
        S_OK
    } else {
        unsafe { *out = null_mut() };
        E_NOINTERFACE
    }
}

unsafe extern "system" fn target_add_ref(this: *mut DropTarget) -> u32 {
    // SAFETY: `this` is a live object; the reference count is only touched from its thread.
    let n = unsafe { (*this).refs.get() } + 1;
    unsafe { (*this).refs.set(n) };
    n
}

unsafe extern "system" fn target_release(this: *mut DropTarget) -> u32 {
    // SAFETY: as in `target_add_ref`.
    let n = unsafe { (*this).refs.get() } - 1;
    unsafe { (*this).refs.set(n) };
    if n == 0 {
        // SAFETY: the last reference is gone, so nothing else can reach the object.
        drop(unsafe { Box::from_raw(this) });
    }
    n
}

unsafe extern "system" fn target_drag_enter(
    this: *mut DropTarget,
    data: *mut c_void,
    _key_state: u32,
    _point: POINTL,
    effect: *mut u32,
) -> HRESULT {
    // SAFETY: OLE calls this with the live object it registered.
    let t = unsafe { &*this };
    let files = unsafe { files_from_data_object(data) };
    for path in &files {
        push_path_events(t.window, path, |chunk, continued| {
            WindowEvent::FileHovered { chunk, continued }
        });
    }
    let hover = !files.is_empty();
    t.hovering.set(hover);
    unsafe { *effect = accept_effect(hover) };
    S_OK
}

unsafe extern "system" fn target_drag_over(
    this: *mut DropTarget,
    _key_state: u32,
    _point: POINTL,
    effect: *mut u32,
) -> HRESULT {
    // SAFETY: as in `target_drag_enter`.
    let t = unsafe { &*this };
    unsafe { *effect = accept_effect(t.hovering.get()) };
    S_OK
}

unsafe extern "system" fn target_drag_leave(this: *mut DropTarget) -> HRESULT {
    // SAFETY: as in `target_drag_enter`.
    let t = unsafe { &*this };
    if t.hovering.replace(false) {
        push_event(t.window, WindowEvent::FileHoverCancelled);
    }
    S_OK
}

unsafe extern "system" fn target_dropped(
    this: *mut DropTarget,
    data: *mut c_void,
    _key_state: u32,
    _point: POINTL,
    effect: *mut u32,
) -> HRESULT {
    // SAFETY: as in `target_drag_enter`.
    let t = unsafe { &*this };
    let files = unsafe { files_from_data_object(data) };
    t.hovering.set(false);
    for path in &files {
        push_path_events(t.window, path, |chunk, continued| {
            WindowEvent::FileDropped { chunk, continued }
        });
    }
    unsafe { *effect = accept_effect(!files.is_empty()) };
    S_OK
}

fn accept_effect(accept: bool) -> u32 {
    if accept {
        DROPEFFECT_COPY
    } else {
        DROPEFFECT_NONE
    }
}

/// Reads the file paths from a data object's `CF_HDROP` format. Returns an empty list when the
/// data has no files.
///
/// # Safety
/// `data` must be null or a live `IDataObject` pointer.
unsafe fn files_from_data_object(data: *mut c_void) -> Vec<String> {
    if data.is_null() {
        return Vec::new();
    }
    let format = FORMATETC {
        cfFormat: CF_HDROP,
        ptd: null_mut(),
        dwAspect: DVASPECT_CONTENT,
        lindex: -1,
        tymed: TYMED_HGLOBAL as u32,
    };
    let mut medium: STGMEDIUM = unsafe { core::mem::zeroed() };
    // SAFETY: the object's first field is its vtable pointer, and `GetData` is in the prefix
    // declared above.
    let vtbl = unsafe { *(data as *const *const DataObjectVtbl) };
    let hr = unsafe { ((*vtbl).get_data)(data, &format, &mut medium) };
    if hr != S_OK {
        return Vec::new();
    }
    // SAFETY: the medium is TYMED_HGLOBAL with a DROPFILES block, as `CF_HDROP` requires.
    let paths = unsafe { hdrop_paths(medium.u.hGlobal as HDROP) };
    // SAFETY: the medium came from GetData and is released exactly once.
    unsafe { ReleaseStgMedium(&mut medium) };
    paths
}

/// The file paths in a drop handle, in order.
///
/// # Safety
/// `drop` must be a live `HDROP`.
pub(crate) unsafe fn hdrop_paths(drop: HDROP) -> Vec<String> {
    // SAFETY: `drop` is a live HDROP, per the caller.
    let count = unsafe { DragQueryFileW(drop, u32::MAX, null_mut(), 0) };
    (0..count)
        .map(|index| {
            // SAFETY: as above; the buffer is sized from the length the system reports.
            let len = unsafe { DragQueryFileW(drop, index, null_mut(), 0) } as usize;
            let mut units = vec![0_u16; len + 1];
            let written =
                unsafe { DragQueryFileW(drop, index, units.as_mut_ptr(), units.len() as u32) }
                    as usize;
            String::from_utf16_lossy(&units[..written.min(len)])
        })
        .collect()
}

thread_local! {
    /// Whether OLE is usable on this thread: 0 not tried, 1 yes, 2 no. Starting it once per
    /// thread keeps a failed start from being retried for every window.
    static OLE_STATE: Cell<u8> = const { Cell::new(0) };
}

/// Starts OLE on this thread, once. Returns whether it is usable.
fn ole_ready() -> bool {
    OLE_STATE.with(|state| {
        if state.get() == 0 {
            // SAFETY: a null reserved pointer is what OLE documents.
            let hr = unsafe { OleInitialize(core::ptr::null()) };
            state.set(if hr >= 0 { 1 } else { 2 });
        }
        state.get() == 1
    })
}

/// Registers `hwnd` as an OLE drop target that reports to `window`. Returns false when OLE
/// cannot take the window (for example, the thread was started in another COM mode); the caller
/// then falls back to `DragAcceptFiles`, which reports drops but not hover.
pub(crate) fn register(hwnd: HWND, window: WindowId) -> bool {
    if !ole_ready() {
        return false;
    }
    let target = Box::into_raw(Box::new(DropTarget {
        vtbl: &VTBL,
        refs: Cell::new(1),
        window,
        hovering: Cell::new(false),
    }));
    // SAFETY: `target` is a live object with the IDropTarget vtable. OLE adds its own
    // reference on success.
    let hr = unsafe { RegisterDragDrop(hwnd, target as *mut c_void) };
    // SAFETY: release our reference. If registration failed, this frees the object.
    unsafe { target_release(target) };
    hr == S_OK
}

/// Removes the drop target, releasing OLE's reference. Call while the window still exists.
pub(crate) fn revoke(hwnd: HWND) {
    // SAFETY: the handle is the window's own; revoking a window that was never registered
    // only returns an error.
    unsafe { RevokeDragDrop(hwnd) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_window_core::PathAssembler;
    use windows_sys::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock,
    };

    /// A DROPFILES block holding the given paths, in the layout `CF_HDROP` uses.
    fn dropfiles_blob(paths: &[&str]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(20u32.to_le_bytes()); // pFiles: the path list starts after the header
        out.extend(0i32.to_le_bytes()); // pt.x
        out.extend(0i32.to_le_bytes()); // pt.y
        out.extend(0i32.to_le_bytes()); // fNC
        out.extend(1i32.to_le_bytes()); // fWide: UTF-16 paths
        for path in paths {
            for unit in path.encode_utf16() {
                out.extend(unit.to_le_bytes());
            }
            out.extend(0u16.to_le_bytes());
        }
        out.extend(0u16.to_le_bytes()); // end of the list
        out
    }

    /// A minimal IDataObject: its GetData hands out a fresh copy of the blob each time,
    /// as the real one does, because the caller frees what it receives.
    #[repr(C)]
    struct FakeData {
        vtbl: *const DataObjectVtbl,
        blob: Vec<u8>,
    }

    unsafe extern "system" fn fake_query_interface(
        _: *mut c_void,
        _: *const GUID,
        out: *mut *mut c_void,
    ) -> HRESULT {
        unsafe { *out = null_mut() };
        E_NOINTERFACE
    }
    unsafe extern "system" fn fake_add_ref(_: *mut c_void) -> u32 {
        1
    }
    unsafe extern "system" fn fake_release(_: *mut c_void) -> u32 {
        1
    }
    unsafe extern "system" fn fake_get_data(
        this: *mut c_void,
        format: *const FORMATETC,
        medium: *mut STGMEDIUM,
    ) -> HRESULT {
        let fake = unsafe { &*(this as *const FakeData) };
        let format = unsafe { &*format };
        if format.cfFormat != CF_HDROP || format.tymed != TYMED_HGLOBAL as u32 {
            return windows_sys::Win32::Foundation::DV_E_FORMATETC;
        }
        let h = unsafe { GlobalAlloc(GMEM_MOVEABLE, fake.blob.len()) };
        let p = unsafe { GlobalLock(h) } as *mut u8;
        unsafe {
            core::ptr::copy_nonoverlapping(fake.blob.as_ptr(), p, fake.blob.len());
            GlobalUnlock(h);
            (*medium).tymed = TYMED_HGLOBAL as u32;
            (*medium).u.hGlobal = h;
            (*medium).pUnkForRelease = null_mut();
        }
        S_OK
    }

    static FAKE_VTBL: DataObjectVtbl = DataObjectVtbl {
        query_interface: fake_query_interface,
        add_ref: fake_add_ref,
        release: fake_release,
        get_data: fake_get_data,
    };

    fn fake_data(paths: &[&str]) -> FakeData {
        FakeData {
            vtbl: &FAKE_VTBL,
            blob: dropfiles_blob(paths),
        }
    }

    /// Drains what this thread queued for the window, as the event loop would.
    fn take_events() -> Vec<WindowEvent> {
        crate::PENDING.with(|p| p.borrow_mut().drain().map(|e| e.event).collect())
    }

    fn new_target(window: WindowId) -> *mut DropTarget {
        Box::into_raw(Box::new(DropTarget {
            vtbl: &VTBL,
            refs: Cell::new(1),
            window,
            hovering: Cell::new(false),
        }))
    }

    fn point() -> POINTL {
        POINTL { x: 0, y: 0 }
    }

    #[test]
    fn enter_over_leave_reports_hover_then_cancel() {
        take_events();
        let window = WindowId(9001);
        let target = new_target(window);
        let data = fake_data(&["C:\\one.txt", "C:\\two.txt"]);
        let data_ptr = &data as *const FakeData as *mut c_void;
        let mut effect = 0u32;

        unsafe { target_drag_enter(target, data_ptr, 0, point(), &mut effect) };
        assert_eq!(effect, DROPEFFECT_COPY);
        unsafe { target_drag_over(target, 0, point(), &mut effect) };
        assert_eq!(effect, DROPEFFECT_COPY);
        unsafe { target_drag_leave(target) };

        let evs = take_events();
        let hovered: Vec<String> = evs
            .iter()
            .filter_map(|e| match e {
                WindowEvent::FileHovered { chunk, .. } => Some(chunk.as_str().to_owned()),
                _ => None,
            })
            .collect();
        assert_eq!(hovered, ["C:\\one.txt", "C:\\two.txt"]);
        assert!(
            matches!(evs.last(), Some(WindowEvent::FileHoverCancelled)),
            "expected a cancel last, got {evs:?}"
        );
        // Each path is one chunk here, so the list has two hover events and one cancel.
        assert_eq!(evs.len(), 3, "got {evs:?}");

        unsafe { target_release(target) };
    }

    #[test]
    fn drop_reports_files_and_clears_hover() {
        take_events();
        let target = new_target(WindowId(9002));
        let data = fake_data(&["D:\\drop.bin"]);
        let data_ptr = &data as *const FakeData as *mut c_void;
        let mut effect = 0u32;

        unsafe { target_drag_enter(target, data_ptr, 0, point(), &mut effect) };
        take_events();
        unsafe { target_dropped(target, data_ptr, 0, point(), &mut effect) };
        assert_eq!(effect, DROPEFFECT_COPY);

        let evs = take_events();
        assert_eq!(evs.len(), 1, "got {evs:?}");
        match &evs[0] {
            WindowEvent::FileDropped { chunk, continued } => {
                assert_eq!(chunk.as_str(), "D:\\drop.bin");
                assert!(!continued);
            }
            other => panic!("expected FileDropped, got {other:?}"),
        }
        // The drop ended the hover, so leaving afterwards reports nothing.
        unsafe { target_drag_leave(target) };
        assert!(take_events().is_empty());

        unsafe { target_release(target) };
    }

    #[test]
    fn a_drag_without_files_is_refused_and_silent() {
        take_events();
        let target = new_target(WindowId(9003));
        let data = fake_data(&[]);
        let data_ptr = &data as *const FakeData as *mut c_void;
        let mut effect = 1u32;

        unsafe { target_drag_enter(target, data_ptr, 0, point(), &mut effect) };
        assert_eq!(effect, DROPEFFECT_NONE);
        unsafe { target_drag_leave(target) };
        assert!(take_events().is_empty());

        unsafe { target_release(target) };
    }

    #[test]
    fn a_long_unicode_path_is_chunked_and_rebuilt_exactly() {
        take_events();
        let target = new_target(WindowId(9004));
        let path = format!("C:\\{}\\\u{e9}t\u{e9}\\file.txt", "x".repeat(80));
        let data = fake_data(&[&path]);
        let data_ptr = &data as *const FakeData as *mut c_void;
        let mut effect = 0u32;

        unsafe { target_dropped(target, data_ptr, 0, point(), &mut effect) };
        let mut asm = PathAssembler::new();
        let mut rebuilt = None;
        for e in take_events() {
            if let WindowEvent::FileDropped { chunk, continued } = e {
                if let Some(p) = asm.push(&chunk, continued) {
                    rebuilt = Some(p);
                }
            }
        }
        assert_eq!(rebuilt.as_deref(), Some(path.as_str()));

        unsafe { target_release(target) };
    }

    #[test]
    fn query_interface_offers_only_unknown_and_drop_target() {
        let target = new_target(WindowId(9005));
        let mut out: *mut c_void = null_mut();
        let hr = unsafe { target_query_interface(target, &IID_IDROPTARGET, &mut out) };
        assert_eq!(hr, S_OK);
        assert_eq!(out, target as *mut c_void);
        // The query added a reference, so release both.
        unsafe { target_release(target) };
        let hr = unsafe {
            target_query_interface(
                target,
                &GUID {
                    data1: 0x1234_5678,
                    data2: 0,
                    data3: 0,
                    data4: [0; 8],
                },
                &mut out,
            )
        };
        assert_eq!(hr, E_NOINTERFACE);
        assert!(out.is_null());
        unsafe { target_release(target) };
    }
}
