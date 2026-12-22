# tpt-window-memfd

Shared memory for the tpt-window display protocol on Linux, built on `memfd_create`. It is the Linux
counterpart of [`tpt-window-shm`](../tpt-window-shm), which uses a named file mapping on Windows.

`MemfdMemory` implements `RingMemory` from [`tpt-window-core`](../tpt-window-core)'s `channel` module, so a
`FrameRing` of protocol frames runs over it. Two processes share the region by passing its file descriptor,
for example over a Unix socket with `SCM_RIGHTS`, and each maps the same bytes. The unsafe code lives in this
crate, and core stays `#![forbid(unsafe_code)]`.

## Contents

- [Why a descriptor, not a name](#why-a-descriptor-not-a-name)
- [Quick start](#quick-start)
- [API reference](#api-reference)
- [Security](#security)
- [Status](#status)
- [Testing](#testing)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## Why a descriptor, not a name

`memfd_create` makes an anonymous region. It has no file system entry and no name anyone else can look up.
The only way to reach it is to be handed the descriptor. That removes two problems the Windows mapping has:
there is no name to squat, and no other process can open the region by guessing. The cost is that the two
processes must be connected somehow, such as a Unix socket, to pass the descriptor.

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

`send_fd` stands for whatever code sends a descriptor over your socket with `SCM_RIGHTS`. It is not part of
this crate.

## API reference

| Item | Purpose |
|------|---------|
| `MemfdMemory::create(name, len) -> io::Result<Self>` | Creates an anonymous region of `len` bytes. `name` is a label for debugging and does not make the region reachable. |
| `MemfdMemory::open(fd: OwnedFd) -> io::Result<Self>` | Maps the region behind a descriptor received from another process. |
| `MemfdMemory::as_fd(&self) -> BorrowedFd` | The descriptor, to send to a peer. |

## Security

A region is shared only with the process its descriptor is passed to. Access control is the descriptor's:

- You cannot reach the region by name, because it has none.
- You cannot open it unless someone hands you the descriptor.
- The region cannot be squatted by a name collision, for the same reason.

Whoever you send the descriptor to can read and write the region. Send it only to the peer you mean.

## Status

Compile-checked for Linux. The tests run in CI, which has a real kernel. They have not yet been run on a
developer machine.

## Testing

```sh
cargo test -p tpt-window-memfd
```

The tests are in `src/lib.rs`. They need a real kernel, so they do not run on other systems.

## Requirements

Linux only. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Protocol and ring format: [tpt-window-core](../tpt-window-core/README.md)
- Session state machine: [tpt-window-server](../tpt-window-server/README.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
