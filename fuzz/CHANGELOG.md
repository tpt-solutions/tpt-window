# Changelog

All notable changes to this crate are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before
1.0.0, breaking changes may appear in minor releases.

This crate is not published, so its versions are not part of the public API.

## [Unreleased]

### Added
- `codec_decode`: arbitrary bytes decode without panicking, and a successful decode re-encodes to
  the same bytes.
- `protocol_decode`: the display protocol decoder, with no allocation for a declared length above
  the limit.
- `frame_ring`: random ring memory and push and pop sequences, with no panic and no consumer
  advance past a corrupt frame.
- `session_log_verify`: arbitrary bytes verify to an error, never a panic.
- A CI job that runs every target for 60 seconds on nightly, with `cargo-fuzz` installed through
  an action and checked on the path.

### Changed
- Uses `ed25519-dalek` 3, to match `tpt-window-archon`.

### Notes
- Not part of the workspace. The crate has its own `Cargo.lock`.
- The `codec_decode` target found a `ModifiersChanged` byte with bits outside the four modifier flags.
  The codec now rejects it.
