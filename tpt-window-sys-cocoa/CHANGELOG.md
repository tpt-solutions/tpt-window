# Changelog

All notable changes to this crate are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before
1.0.0, breaking changes may appear in minor releases.

## [Unreleased]

## [0.1.0] - 2026-12-23

### Added
- macOS backend on AppKit through `objc2` and `objc2-app-kit`: window creation,
  queued commands applied on poll, and `NSEvent` input forwarded to
  `NSApplication::sendEvent`.
- A window delegate turns the close button into `CloseRequested` and keeps the window
  open, so the application closes it by dropping its window, as on Win32 and Wayland.
- Cursor enter and leave: a tracking area on the content view reports `CursorEntered`
  and `CursorLeft`.
- `tests/real_window.rs` with a custom `main` (`harness = false`), run on the macOS
  CI runner.
- Window setters are applied on poll, as on the other backends. Compile-checked only.
- Window state setters for minimum and maximum size, resizable, maximize, minimize, decorations
  (`styleMask`) and fullscreen (`toggleFullScreen`). Compile-checked only.
- `RedrawRequested` from `drawRect:` of a content view subclass.
- `Window::present_rgba`: the latest CPU frame is drawn as a `CGImage` in `drawRect:`.
  Compile-checked only; adds `objc2-core-graphics` and `objc2-core-foundation`.
- Theme reported as `ThemeChanged` from `NSAppearance`.
- Key mapping for F13–F20 and the keypad Clear key (as `NumLock`).

### Known gaps
- No IME composition.
- Media and volume keys are not read yet; they report `Unidentified`.
- Compiled for macOS only so far; the changes above have not been run on a Mac.
