// SPDX-License-Identifier: MIT OR Apache-2.0
//! Display server side of the tpt-window display protocol.
//!
//! [`Session`] is the server's state for one client connection. It takes the protocol messages
//! the client sends and returns the reply to send back, or an error that ends the session. It
//! does no I/O and draws nothing. A transport (for example `tpt-window-shm`) moves the bytes,
//! and a compositor sits behind this once the renderer exists.
//!
//! The session enforces:
//!
//! - the version handshake first, which must match exactly (see
//!   [`tpt_window_core::protocol::negotiate`]);
//! - a window opens with `SurfaceReady` and closes with `CloseWindow`;
//! - a `FramePresented` names the window's current surface, and its frame number must increase.
//!
//! ```
//! use tpt_window_core::protocol::{Message, PROTOCOL_VERSION};
//! use tpt_window_server::Session;
//!
//! let mut session = Session::new();
//! let reply = session.handle(Message::Hello { version: PROTOCOL_VERSION }).unwrap();
//! assert_eq!(reply, Some(Message::Welcome { version: PROTOCOL_VERSION }));
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::HashMap;
use std::fmt;

use tpt_window_core::dpi::PhysicalSize;
use tpt_window_core::ids::WindowId;
use tpt_window_core::protocol::{self, Message, NegotiateError, PROTOCOL_VERSION};
use tpt_window_core::security::SurfaceHandle;

/// Why a session cannot continue. Any error ends the session: the caller should close the
/// connection, and every later call to [`Session::handle`] returns [`SessionError::Ended`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionError {
    /// The client sent something other than `Hello` before the handshake.
    HelloFirst,
    /// The client sent a message only the server sends, or a second `Hello`.
    UnexpectedMessage,
    /// The client's version does not match the server's.
    Version(NegotiateError),
    /// The message names a window that is not open.
    UnknownWindow(WindowId),
    /// The frame names a surface other than the window's current one.
    SurfaceMismatch(WindowId),
    /// The frame number is not newer than the last one presented for the window.
    FrameOutOfOrder {
        /// The window.
        window: WindowId,
        /// The last frame number presented.
        last: u64,
        /// The frame number that arrived.
        got: u64,
    },
    /// The session already ended with an error.
    Ended,
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionError::HelloFirst => f.write_str("the handshake must come first"),
            SessionError::UnexpectedMessage => f.write_str("message not allowed from a client"),
            SessionError::Version(NegotiateError::Mismatch { client, server }) => {
                write!(f, "client speaks protocol {client}, server speaks {server}")
            }
            SessionError::UnknownWindow(w) => write!(f, "window {} is not open", w.0),
            SessionError::SurfaceMismatch(w) => {
                write!(f, "frame is for a surface window {} does not use", w.0)
            }
            SessionError::FrameOutOfOrder { window, last, got } => write!(
                f,
                "window {} presented frame {got} after frame {last}",
                window.0
            ),
            SessionError::Ended => f.write_str("session already ended"),
        }
    }
}

impl std::error::Error for SessionError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    AwaitingHello,
    Open { version: u32 },
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OpenWindow {
    surface: SurfaceHandle,
    size: PhysicalSize<u32>,
    last_frame: Option<u64>,
}

/// The server's state for one client connection.
#[derive(Debug)]
pub struct Session {
    state: State,
    windows: HashMap<WindowId, OpenWindow>,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    /// A new session that has not yet completed the handshake.
    pub fn new() -> Self {
        Session {
            state: State::AwaitingHello,
            windows: HashMap::new(),
        }
    }

    /// Handles one message from the client. Returns the message to send back, if there is one.
    ///
    /// An error ends the session. The caller should close the connection; further calls return
    /// [`SessionError::Ended`].
    pub fn handle(&mut self, message: Message) -> Result<Option<Message>, SessionError> {
        match self.state {
            State::Failed => Err(SessionError::Ended),
            State::AwaitingHello => self.handshake(message),
            State::Open { .. } => self.open(message),
        }
    }

    /// The negotiated protocol version, once the handshake has completed.
    pub fn version(&self) -> Option<u32> {
        match self.state {
            State::Open { version } => Some(version),
            _ => None,
        }
    }

    /// Whether `window` is open in this session.
    pub fn is_open(&self, window: WindowId) -> bool {
        self.windows.contains_key(&window)
    }

    /// The number of windows open in this session.
    pub fn open_windows(&self) -> usize {
        self.windows.len()
    }

    fn handshake(&mut self, message: Message) -> Result<Option<Message>, SessionError> {
        let Message::Hello { version } = message else {
            return self.fail(SessionError::HelloFirst);
        };
        match protocol::negotiate(version, PROTOCOL_VERSION) {
            Ok(agreed) => {
                self.state = State::Open { version: agreed };
                Ok(Some(Message::Welcome { version: agreed }))
            }
            Err(e) => self.fail(SessionError::Version(e)),
        }
    }

    fn open(&mut self, message: Message) -> Result<Option<Message>, SessionError> {
        match message {
            Message::Hello { .. } | Message::Welcome { .. } => {
                self.fail(SessionError::UnexpectedMessage)
            }
            Message::SurfaceReady {
                window,
                surface,
                size,
            } => {
                // A window may be given a new surface (for example after a resize). The new
                // surface starts with no frame presented.
                self.windows.insert(
                    window,
                    OpenWindow {
                        surface,
                        size,
                        last_frame: None,
                    },
                );
                Ok(None)
            }
            Message::FramePresented {
                window,
                surface,
                frame,
            } => match self.check_frame(window, surface, frame) {
                Ok(()) => Ok(None),
                Err(e) => self.fail(e),
            },
            Message::CloseWindow { window } => {
                if self.windows.remove(&window).is_some() {
                    Ok(None)
                } else {
                    self.fail(SessionError::UnknownWindow(window))
                }
            }
        }
    }

    fn check_frame(
        &mut self,
        window: WindowId,
        surface: SurfaceHandle,
        frame: u64,
    ) -> Result<(), SessionError> {
        let open = self
            .windows
            .get_mut(&window)
            .ok_or(SessionError::UnknownWindow(window))?;
        if open.surface != surface {
            return Err(SessionError::SurfaceMismatch(window));
        }
        if let Some(last) = open.last_frame {
            if frame <= last {
                return Err(SessionError::FrameOutOfOrder {
                    window,
                    last,
                    got: frame,
                });
            }
        }
        open.last_frame = Some(frame);
        Ok(())
    }

    fn fail(&mut self, error: SessionError) -> Result<Option<Message>, SessionError> {
        self.state = State::Failed;
        Err(error)
    }
}
