# tpt-window-server

Display server side of the tpt-window display protocol.

`Session` is the server's state for one client connection. It takes the protocol messages a
client sends (`tpt_window_core::protocol::Message`) and returns the reply, or an error that ends
the session. It enforces the version handshake, the lifecycle of each window (opened by
`SurfaceReady`, closed by `CloseWindow`) and the frame rules (the frame names the window's
current surface, and its number increases).

It does no I/O and draws nothing. A transport such as `tpt-window-shm` moves the bytes, and a
compositor sits behind the session once the renderer exists. This crate has no unsafe code and
no platform dependency.

Status: the session state machine is implemented and tested. Compositing, surface allocation and
the server process are not built yet; they wait for the renderer.
