# Changelog

All notable changes to this crate are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before
1.0.0, breaking changes may appear in minor releases.

This crate is not published, so its versions are not part of the public API.

## [Unreleased]

### Added
- A comparison benchmark of tpt-window against winit 0.30 on the same caller-owned loop
  (`src/main.rs`). It posts `WM_MOUSEMOVE` to a hidden window and counts the cursor-move events
  that come back.
- Two modes, selected by argument: `tpt` and `winit`. One library runs per process.
- Throughput in batches of 400, and latency (p50 and p99) from posting a message to seeing its event.

### Changed
- `windows-sys` is 0.101.

### Notes
- Windows only. On other platforms the binary prints a message and exits.
- Excluded from `cargo-deny` (commit `cc7e2ea`).
