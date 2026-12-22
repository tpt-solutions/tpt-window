# Changelog

All notable changes to this crate are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before
1.0.0, breaking changes may appear in minor releases.

## [Unreleased]

## [0.1.0] - 2026-12-23

### Added
- `ApplicationHandler` trait and `run_app`, with the callback shape of winit 0.30:
  `resumed`, `window_event`, `about_to_wait` and `exiting`.
- `ActiveLoop`, with `create_window`, `exit`, `proxy`, `set_control_flow` and
  `control_flow`.
- `ControlFlow` (`Wait`, `Poll` and `WaitUntil`), as in winit.
- `IDLE_WAIT` (16 ms): the longest wait while idle, so `about_to_wait` keeps running.
- Test `tests/run_app.rs`. It needs a display and runs on Windows only for now.
- Migration test `tests/migration.rs`: one application runs on winit 0.30 and on this layer.
  Resumed, exiting and window counts match.

### Notes
- After `exit()` is called in `about_to_wait` on Windows, winit runs `about_to_wait` once more.
  This layer stops at once, so an application that counts idle ticks sees one fewer call. The
  migration test checks this difference.
