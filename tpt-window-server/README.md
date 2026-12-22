# tpt-window-server

The display server side of the tpt-window display protocol.

`Session` is the server's state for one client connection. It takes the protocol messages a
client sends (`tpt_window_core::protocol::Message`) and returns the reply, or an error that ends
the session. It enforces the version handshake, the lifecycle of each window (opened by
`SurfaceReady`, closed by `CloseWindow`) and the frame rules (the frame names the window's
current surface, and its number increases).

It does no I/O and draws nothing. A transport such as [`tpt-window-shm`](../tpt-window-shm) or
[`tpt-window-memfd`](../tpt-window-memfd) moves the bytes, and a compositor sits behind the
session once the renderer exists. This crate has no unsafe code and no platform dependency.

## Features

- `Session::new` starts a connection that has not yet negotiated a version.
- `Session::handle(message)` takes one client message and returns the reply to send, if any.
- Queries: `version`, `is_open(window)` and `open_windows`, for the server to inspect state.
- `SessionError` says why a session ended, with a message for each case.

## Quick start

```rust,ignore
use tpt_window_server::Session;

let mut session = Session::new();
// For each message received from a client:
if let Some(reply) = session.handle(message)? {
    transport.send(reply)?;
}
```

Any error from `handle` ends the session. The server should close the transport and drop the
`Session`.

## Rules enforced

Each rule below ends the session with a `SessionError`:

- **Handshake first.** The first message must be `Hello`, and the version must match exactly (see
  `tpt_window_core::protocol::negotiate`). A client cannot send `Welcome` or a second `Hello`.
- **Window lifecycle.** A window opens with `SurfaceReady` and closes with `CloseWindow`. A frame
  for a window that was never opened, or has closed, is an error.
- **Surface.** A frame must name the window's current surface. A new surface resets the frame count.
- **Frame order.** Frame numbers must increase.

## Status

Pre-release. The session state machine is implemented and tested. Compositing, surface
allocation and the server process are not built yet; they wait for the renderer. Nothing in the
repository runs a server against a real client yet.

## Testing

```sh
cargo test -p tpt-window-server
```

`tests/session.rs` drives the state machine through the handshake, window lifecycle and frame
rules, including the refusals.

## Requirements

Minimum supported Rust version: **1.85** (edition 2024). Depends on `tpt-window-core` only.

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Protocol: `tpt_window_core::protocol`, documented in the [core README](../tpt-window-core/README.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
