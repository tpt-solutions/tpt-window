# Changelog

All notable changes to this crate are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before
1.0.0, breaking changes may appear in minor releases.

## [Unreleased]

## [0.1.0] - 2026-12-23

### Added
- Win32 backend on `windows-sys`: window procedure, message pump, keyboard, mouse,
  wheel, text from `WM_CHAR`, focus, resize and move, min/max size.
- Per-monitor-v2 DPI awareness, enabled when the loop is created.
- Setters callable from any thread: commands are queued and applied on the loop
  thread.
- Touch down and move from `WM_TOUCH` (`WindowEvent::Touch`).
- Raw mouse motion from `WM_INPUT` (`WindowEvent::RawMouseMotion`). One window per
  process receives it.
- IME composition as `ImeEvent::Preedit`, from `WM_IME_COMPOSITION`.
- IME composition and candidate window placement: `Window::set_ime_cursor_area` is
  applied with `ImmSetCompositionWindow` and `ImmSetCandidateWindow`, so the candidate
  list opens under the text being composed.
- Build and test as `i686-pc-windows-msvc`, with a CI job.
- Modifier state as `WindowEvent::ModifiersChanged` (`tests/modifiers.rs`).
- Window setters for the core state commands: minimum and maximum size, resizable, maximize,
  minimize, always on top, decorations, fullscreen, window icon, cursor visibility and cursor
  grab (`tests/setters.rs`, `always_on_top.rs`, `grab_icon.rs`, `cursor.rs`).
- Monitor enumeration and the current monitor (`tests/monitors.rs`), theme (`tests/theme.rs`)
  and window state read-back (`tests/window_state.rs`).
- Cross-thread `EventLoopProxy` that wakes a waiting loop (`tests/proxy.rs`).
- Vsync control through DWM composition (`tests/vsync.rs`).
- Tests: `real_window.rs`, `raw_input.rs`, `touch.rs` and `ime_area.rs`.
- Touch lift (`TouchPhase::Ended`), tested in `tests/touch.rs`.
- File hover, drop and cancel through an OLE `IDropTarget` (`src/drop_target.rs`), replacing
  `DragAcceptFiles` for hover. Unit tests use a fake `IDataObject`.
- `Window::present_rgba`: CPU frames blitted with GDI.
- Focus and capture release of held keys and buttons (`tests/focus_release.rs`).

### Changed
- `WM_NCDESTROY` clears the window handle held in the shared window data. Raw handles return
  `Destroyed` afterwards, and commands are not posted to a null handle.
- The `real_window` zero-allocation check takes the best of five rounds, so a system message that
  allocates in one round does not fail the test. A real per-message allocation still fails every round.
- `tests/raw_input.rs` and `tests/real_window.rs` are made robust against system and physical input.
- `windows-sys` is 0.101.

### Known gaps
- Pen input is not implemented.
- `transparent` windows are not implemented; they need a renderer-side DXGI
  composition swapchain.
- IME has not been verified with a real input method.
- Minimum and maximum size limits are set but not tested.
- Real drag and drop from Explorer is not tested.
- The CI runner has not yet run the `real_window` allocation check.
