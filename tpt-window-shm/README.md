# tpt-window-shm

Shared-memory transport for the tpt-window display protocol on Windows. It is a named file mapping, and
it carries a `FrameRing` of protocol frames between two processes.

`SharedMemory` implements `RingMemory` from [`tpt-window-core`](../tpt-window-core)'s `channel` module, so a
`FrameRing` runs over it without changes. One side creates the mapping and the other opens it by name. The
unsafe code for the mapping, the atomic indices and the release and acquire ordering is confined to this
crate. Core stays `#![forbid(unsafe_code)]`.

The Linux counterpart is [`tpt-window-memfd`](../tpt-window-memfd), which passes a file descriptor instead of
a name.

> **Status: the transport is tested across two processes. No display-server peer exists yet.**

## Contents

- [Naming and access](#naming-and-access)
- [Quick start](#quick-start)
- [API reference](#api-reference)
- [Failure modes](#failure-modes)
- [Security boundary](#security-boundary)
- [Status](#status)
- [Testing](#testing)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## Naming and access

- **Namespace.** A bare name is placed in the session's `Local\` namespace, so the mapping is visible to
  processes in the same logon session only.
- **Owner-only DACL.** `create` gives the mapping a protected DACL that grants access to the owner only
  (`D:P(A;;GA;;;OW)`). Other accounts in the session cannot open it. `tests/owner_only.rs` reads the DACL
  back to check this.
- **Unguessable names.** `unguessable_name(prefix)` adds 128 random bits, from `BCryptGenRandom`, to a
  prefix. A process that does not know the full name cannot create or open the mapping. The parent that
  starts the peer makes the name and hands it over, for example on the command line. No launcher does that
  yet.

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

The creator resets the ring once. The peer opens it with the same size. Both sides must agree on the size;
`open` checks that the mapping is at least as large as the size asked for.

## API reference

| Item | Purpose |
|------|---------|
| `SharedMemory::create(name, len) -> Result<Self, ShmError>` | Creates a mapping of `len` bytes under `name` with the owner-only DACL. Fails if the name already exists. |
| `SharedMemory::open(name, len) -> Result<Self, ShmError>` | Opens an existing mapping. Fails if the mapping is smaller than `len`. |
| `unguessable_name(prefix) -> Result<String, ShmError>` | Returns `prefix` followed by 128 random bits in hex. |
| `ShmError` | Errors from naming, creation and opening, including the Windows error code where there is one. |
| `SharedMemory` (`RingMemory`) | Unmaps its view and closes its handle when dropped. |

## Failure modes

- **`create` on an existing name** fails. A name is used once.
- **`open` on a missing name** fails, and so does `open` with a size larger than the mapping.
- **A mapping too small for one frame** is refused by the ring, not by this crate.
- **Dropping the mapping** unmaps the view for this process only. The other process keeps its view until it
  drops its own.

## Security boundary

Access control is by owner and by name.

- **Other accounts** in the session cannot open the mapping, because of the DACL.
- **Other processes of the same user** are outside the boundary. They can already reach the peer.
- **Name squatting.** A process that knows the prefix can create the name first, and `open` does not check
  who created the mapping. Stopping that needs the protocol to check the creator, which is not designed yet.
  The unguessable suffix makes this hard for a process that does not know the parent's full name, but not
  impossible for one that does.

## Status

The transport is tested with a producer and consumer on two separate views of the same mapping, and across two
processes (the test binary acts as the server, with an unguessable name). The owner-only DACL is read back in
`tests/owner_only.rs`.

No display-server peer exists yet. The transport is ready for one.

## Testing

```sh
cargo test -p tpt-window-shm
```

| Test file | What it checks |
|-----------|----------------|
| `tests/shared_ring.rs` | A producer and consumer on two views of one mapping see 50 000 frames in order. Duplicate names are refused, a missing name is reported, a mapping too small for one frame is refused, and opening with a larger size is refused. |
| `tests/cross_process.rs` | Client and server in separate processes exchange frames over the same ring, using an unguessable name. |
| `tests/owner_only.rs` | A created mapping has the owner-only DACL. |
| `tests/unguessable.rs` | The name has the prefix and 128 random bits in hex; names differ across calls; a generated name creates and opens a mapping. |

## Requirements

Windows 10 or later. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Plan and open decisions: [todo.md](../todo.md)
- Protocol and ring format: [tpt-window-core](../tpt-window-core/README.md)
- Session state machine: [tpt-window-server](../tpt-window-server/README.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
