# Changelog

All notable changes to this crate are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before
1.0.0, breaking changes may appear in minor releases.

This crate is not published, so its versions are not part of the public API.

## [Unreleased]

### Added
- Browser check harness for `tpt-window-sys-wasm`: builds a wasm test page (`src/lib.rs`,
  `www/index.html`) and drives it with Playwright (`check.mjs`).
- Checks pointer, wheel, keyboard, committed text and canvas resize.
- Checks a press released outside the canvas, prevented default keys, and a collapsed canvas.
- `package-lock.json`, so the Playwright version is fixed.
- Runs in CI in a `browser` job, in Chromium, after the wasm harness is built.

### Notes
- Not part of the workspace.
- Firefox and Safari are not checked.
