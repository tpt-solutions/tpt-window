# tpt-window-shm

Shared-memory transport for the tpt-window display protocol. Windows only.

`SharedMemory` is a named file mapping. It implements `RingMemory` from
`tpt-window-core::channel`, so a `FrameRing` of protocol frames can run over it. One side
creates the mapping and the other opens it by name. The unsafe code for the mapping, the
atomic indices and the release/acquire ordering is confined to this crate. Core stays
`#![forbid(unsafe_code)]`.

A bare name is placed in the `Local\` namespace, so the mapping is visible to processes in the
same session only.

Access control:

- `create` gives the mapping a protected DACL that grants access to the owner only
  (`D:P(A;;GA;;;OW)`). Other accounts in the session cannot open it.
- `unguessable_name(prefix)` adds 128 random bits to a prefix, from `BCryptGenRandom`. A
  process that does not know the full name cannot create or open the mapping. The parent that
  starts the peer makes the name and hands it over. No launcher does that yet.
- Processes running as the same user are outside this boundary: they can already reach the
  peer. Name squatting by a process that creates the name first is still possible for a
  process that knows the prefix, because `open` does not check who created the mapping. Stopping
  that needs the protocol to check the creator, which is not designed yet.

## Quick start

```rust,ignore
use tpt_window_core::channel::FrameRing;
use tpt_window_shm::{SharedMemory, unguessable_name};

// Parent: make an unguessable name and hand it to the peer (for example as a command-line argument).
let name = unguessable_name("tpt-display")?;
let mut ring = FrameRing::new(SharedMemory::create(&name, 64 * 1024)?)?;
ring.reset();

// Peer: open the same name with the same size.
let peer = FrameRing::new(SharedMemory::open(&name, 64 * 1024)?)?;
```

`create` fails if the name already exists. `open` fails if the mapping is smaller than the size
asked for.

## Status

The transport is tested with a producer and consumer on two separate views of the same mapping,
and across two processes (the test binary as the server, with an unguessable name). The owner-only
DACL is read back in `tests/owner_only.rs`. No display-server peer exists yet.

## Testing

```sh
cargo test -p tpt-window-shm
```

- `tests/shared_ring.rs`: a producer and consumer on two views of one mapping, 50 000 frames in
  order. Duplicate names and a too-small mapping are refused.
- `tests/cross_process.rs`: the same ring across two processes.
- `tests/owner_only.rs`: the DACL on a created mapping.
- `tests/unguessable.rs`: the name format and uniqueness.

## Requirements

Windows 10 or later. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Plan and open decisions: [todo.md](../todo.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
