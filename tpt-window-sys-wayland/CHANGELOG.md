# Changelog

All notable changes to this crate are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before
1.0.0, breaking changes may appear in minor releases.

## [Unreleased]

## [0.1.0] - 2026-12-23

### Added
- Wayland backend on `smithay-client-toolkit` 0.19: xdg toplevels, seat keyboard
  and pointer, configure-driven resize, and close requests.
- Client library loaded at runtime (`dlopen`), so building does not need Wayland
  development packages.
- Lifecycle test (`tests/real_window.rs`) in a CI job with headless Weston.
- Key repeat from sctk's repeat timer: a held key sends repeated `Pressed` events
  (text included), sharing the press path with the normal key event.
- Window commands for minimum and maximum size, maximize, minimize, fullscreen and decorations,
  applied through xdg-shell where Wayland allows. Compile-checked from Windows; not yet run on a
  compositor.
- `Window::present_rgba`: CPU frames through a `wl_shm` pool of three frames, with damage.
  Compile-checked from Windows; run under WSLg.

### Fixed
- `present_rgba` waits for the first xdg configure before attaching a buffer. Attaching earlier
  made the compositor disconnect the client (found under WSLg).

### Notes
- `SetSize`, `SetPosition` and `SetVisible` are ignored, because Wayland does not
  let clients set them. Resizable and always on top have no xdg-shell request, so they are ignored too.
- No IME composition yet.
- `RedrawRequested` is never sent.
- Not yet tested on a real compositor.
