# tpt-window-server

The display server side of the tpt-window display protocol. It is the state machine that decides whether a
client's messages are allowed, and what the server replies.

`Session` is the server's state for one client connection. It takes the protocol messages a client sends
(`tpt_window_core::protocol::Message`) and returns the reply, or an error that ends the session. It enforces
the version handshake, the lifecycle of each window, and the frame rules.

It does no I/O and draws nothing. A transport such as [`tpt-window-shm`](../tpt-window-shm) or
[`tpt-window-memfd`](../tpt-window-memfd) moves the bytes, and a compositor will sit behind the session once
the renderer exists. This crate has no unsafe code and no platform dependency.

> **Status: the state machine is implemented and tested. Nothing runs a server against a real client yet.**

## Contents

- [Features](#features)
- [Quick start](#quick-start)
- [API reference](#api-reference)
- [Rules enforced](#rules-enforced)
- [Lifecycle of a connection](#lifecycle-of-a-connection)
- [Status](#status)
- [Testing](#testing)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## Features

- `Session::new` starts a connection that has not yet negotiated a version.
- `Session::handle(message)` takes one client message and returns the reply to send, if any.
- Queries for the server to inspect state: `version`, `is_open(window)` and `open_windows`.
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

Any error from `handle` ends the session. The server should close the transport and drop the `Session`.

The crate-level doctest shows the handshake on its own:

```rust
use tpt_window_core::protocol::{Message, PROTOCOL_VERSION};
use tpt_window_server::Session;

let mut session = Session::new();
let reply = session.handle(Message::Hello { version: PROTOCOL_VERSION }).unwrap();
assert_eq!(reply, Some(Message::Welcome { version: PROTOCOL_VERSION }));
```

## API reference

| Item | Purpose |
|------|---------|
| `Session::new() -> Session` | A new connection, before the handshake. |
| `Session::handle(Message) -> Result<Option<Message>, SessionError>` | Applies one client message. `Some(reply)` is sent back; `None` means no reply. |
| `Session::version() -> Option<u32>` | The negotiated protocol version, once the handshake has succeeded. |
| `Session::is_open(WindowId) -> bool` | Whether a window is currently open in this session. |
| `Session::open_windows() -> usize` | The number of open windows. |
| `SessionError` | Why the session ended. Every variant is fatal to the session. |

The protocol types (`Message`, `PROTOCOL_VERSION`, `negotiate`) are in
[`tpt-window-core`](../tpt-window-core/README.md#display-protocol).

## Rules enforced

Each rule below ends the session with a `SessionError`:

- **Handshake first.** The first message must be `Hello`, and the version must match exactly (see
  `tpt_window_core::protocol::negotiate`). A client cannot send `Welcome`, and cannot send a second `Hello`.
- **Window lifecycle.** A window opens with `SurfaceReady` and closes with `CloseWindow`. A frame for a
  window that was never opened, or has closed, is an error.
- **Surface.** A frame must name the window's current surface. A new surface resets the frame count.
- **Frame order.** Frame numbers must increase within a surface.

Because every rule is an error, a client cannot put the session into a state the server does not understand:
it is disconnected instead.

## Lifecycle of a connection

1. The client sends `Hello` with its version. The server replies `Welcome` if the versions match, or ends the
   session.
2. The client opens a window with `SurfaceReady`, naming the window and its surface.
3. The client sends `FramePresented` messages for that window and surface, with increasing frame numbers.
4. A new surface for the same window resets the count.
5. The client sends `CloseWindow`. The window is no longer open, and frames for it are refused.

## Status

Pre-release. The session state machine is implemented and tested. Compositing, surface allocation and the
server process are not built yet; they wait for the renderer. Nothing in the repository runs a server against a
real client yet.

## Testing

```sh
cargo test -p tpt-window-server
```

`tests/session.rs` drives the state machine through each part of the protocol:

| Test | What it checks |
|------|----------------|
| `handshake_agrees_on_the_server_version` | The handshake succeeds with a matching version. |
| `a_message_before_hello_ends_the_session` | Any message before `Hello` ends the session. |
| `a_version_mismatch_is_refused_and_ends_the_session` | A different version is refused, and the session ends. |
| `a_client_cannot_send_welcome_or_a_second_hello` | Server-only and repeated messages are refused. |
| `a_window_opens_presents_frames_and_closes` | The normal lifecycle works end to end. |
| `a_frame_for_an_unopened_window_ends_the_session` | A frame for an unknown window is an error. |
| `a_frame_on_a_closed_window_is_refused` | A frame after `CloseWindow` is refused. |
| `a_frame_must_name_the_windows_current_surface` | A frame for an old surface is refused. |
| `frame_numbers_must_increase` | A repeated or lower frame number is refused. |
| `a_new_surface_resets_the_frame_count` | A new surface starts counting again. |

## Requirements

Minimum supported Rust version: **1.85** (edition 2024). Depends on `tpt-window-core` only.

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Protocol: [tpt-window-core](../tpt-window-core/README.md#display-protocol)
- Transports: [tpt-window-shm](../tpt-window-shm/README.md), [tpt-window-memfd](../tpt-window-memfd/README.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
