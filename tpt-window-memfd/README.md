# tpt-window-memfd

Shared memory for the tpt-window display protocol on Linux, built on `memfd_create`.

`MemfdMemory` implements `tpt_window_core::channel::RingMemory`, so a `FrameRing` of protocol
frames runs over it. Two processes share the region by passing its file descriptor, for example
over a Unix socket with `SCM_RIGHTS`, and each maps the same bytes. This is the Linux counterpart
of [`tpt-window-shm`](../tpt-window-shm), which uses a named file mapping on Windows.

## Features

- `MemfdMemory::create(name, len)` creates an anonymous region with `memfd_create`. It is not
  visible in the file system.
- `MemfdMemory::open(fd)` maps a region from a descriptor received from another process.
- `as_fd` gives the descriptor, to send to a peer.
- The unsafe code is confined to this crate. `tpt-window-core` stays `#![forbid(unsafe_code)]`.

## Quick start

```rust,ignore
use tpt_window_core::channel::FrameRing;
use tpt_window_memfd::MemfdMemory;

// Process A: create the region and send its descriptor to B over a Unix socket.
let region = MemfdMemory::create("tpt-display-0", 64 * 1024)?;
let mut ring = FrameRing::new(region)?;
ring.reset();
// send_fd(socket, region.as_fd())  // SCM_RIGHTS

// Process B: receive the descriptor and map the same bytes.
let region = MemfdMemory::open(received_fd)?;
let peer = FrameRing::new(region)?;
```

## Security

A region is shared only with the process its descriptor is passed to. Access control is the
descriptor's: you cannot reach the region by name, and you cannot open it unless someone hands
you the descriptor. The region is anonymous, so it cannot be squatted by a name collision.

## Status

Compile-checked for Linux. The tests run in CI, which has a real kernel. They have not yet been
run on a developer machine.

## Testing

```sh
cargo test -p tpt-window-memfd
```

## Requirements

Linux only. Minimum supported Rust version: **1.85** (edition 2024).

## Changes

See [CHANGELOG.md](CHANGELOG.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
