# Changelog

All notable changes to this crate are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before
1.0.0, breaking changes may appear in minor releases.

## [Unreleased]

## [0.1.0] - 2026-12-23

### Added
- `SharedMemory`: a named Windows file mapping that implements
  `tpt_window_core::channel::RingMemory`, with `create` and `open`.
- A bare name is placed in the `Local\` namespace.
- Owner-only DACL: `create` sets a protected DACL (`D:P(A;;GA;;;OW)`), so only the owner
  can open the mapping. `tests/owner_only.rs` reads the DACL back to check it.
- `unguessable_name(prefix)`: a prefix followed by 128 random bits from `BCryptGenRandom`,
  for a name that a process without the full name cannot create or open. `tests/unguessable.rs`
  checks the format and that names differ.
- Cross-process test (`tests/cross_process.rs`), using the test binary as the server. It uses an
  unguessable name.
- Tests: a producer and consumer on two views of one mapping, 50 000 frames in order;
  duplicate names refused; a too-small mapping refused.

### Changed
- The cross-process test creates its mapping under an unguessable name rather than a fixed one.

### Fixed
- The crate doc example builds on non-Windows targets, so `cargo test` passes there.
- A broken intra-doc link in the crate docs is fixed.

### Known gaps
- Name squatting is not fully closed. A process that knows the prefix can create the name
  first, and `open` does not check who created the mapping. Same-user processes are outside
  the boundary.
- No launcher generates and passes on the unguessable name yet; the test binary is the only peer.
