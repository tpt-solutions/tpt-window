// SPDX-License-Identifier: MIT OR Apache-2.0
//! The session state machine, driven by protocol messages.

use tpt_window_core::dpi::PhysicalSize;
use tpt_window_core::ids::WindowId;
use tpt_window_core::protocol::{self, Message, NegotiateError, PROTOCOL_VERSION};
use tpt_window_core::security::SurfaceHandle;
use tpt_window_server::{Session, SessionError};

fn hello() -> Message {
    Message::Hello {
        version: PROTOCOL_VERSION,
    }
}

fn open_session() -> Session {
    let mut s = Session::new();
    assert_eq!(
        s.handle(hello()).unwrap(),
        Some(Message::Welcome {
            version: PROTOCOL_VERSION
        })
    );
    s
}

fn surface_ready(window: u64, surface: u64) -> Message {
    Message::SurfaceReady {
        window: WindowId(window),
        surface: SurfaceHandle { id: surface },
        size: PhysicalSize::new(640, 480),
    }
}

fn presented(window: u64, surface: u64, frame: u64) -> Message {
    Message::FramePresented {
        window: WindowId(window),
        surface: SurfaceHandle { id: surface },
        frame,
    }
}

#[test]
fn handshake_agrees_on_the_server_version() {
    let s = open_session();
    assert_eq!(s.version(), Some(PROTOCOL_VERSION));
    assert_eq!(s.open_windows(), 0);
}

#[test]
fn a_message_before_hello_ends_the_session() {
    let mut s = Session::new();
    assert_eq!(
        s.handle(Message::CloseWindow {
            window: WindowId(1)
        }),
        Err(SessionError::HelloFirst)
    );
    assert_eq!(s.handle(hello()), Err(SessionError::Ended));
    assert_eq!(s.version(), None);
}

#[test]
fn a_version_mismatch_is_refused_and_ends_the_session() {
    let mut s = Session::new();
    let wrong = PROTOCOL_VERSION + 1;
    assert_eq!(
        s.handle(Message::Hello { version: wrong }),
        Err(SessionError::Version(NegotiateError::Mismatch {
            client: wrong,
            server: PROTOCOL_VERSION,
        }))
    );
    assert_eq!(s.handle(hello()), Err(SessionError::Ended));
}

#[test]
fn a_client_cannot_send_welcome_or_a_second_hello() {
    let mut s = open_session();
    assert_eq!(
        s.handle(Message::Welcome {
            version: PROTOCOL_VERSION
        }),
        Err(SessionError::UnexpectedMessage)
    );

    let mut s = open_session();
    assert_eq!(s.handle(hello()), Err(SessionError::UnexpectedMessage));
}

#[test]
fn a_window_opens_presents_frames_and_closes() {
    let mut s = open_session();
    assert_eq!(s.handle(surface_ready(1, 10)).unwrap(), None);
    assert!(s.is_open(WindowId(1)));
    assert_eq!(s.handle(presented(1, 10, 1)).unwrap(), None);
    assert_eq!(s.handle(presented(1, 10, 2)).unwrap(), None);
    assert_eq!(
        s.handle(Message::CloseWindow {
            window: WindowId(1)
        })
        .unwrap(),
        None
    );
    assert!(!s.is_open(WindowId(1)));
    assert_eq!(s.open_windows(), 0);
}

#[test]
fn a_frame_for_an_unopened_window_ends_the_session() {
    let mut s = open_session();
    assert_eq!(
        s.handle(presented(7, 10, 1)),
        Err(SessionError::UnknownWindow(WindowId(7)))
    );
    assert_eq!(s.handle(surface_ready(1, 10)), Err(SessionError::Ended));
}

#[test]
fn a_frame_on_a_closed_window_is_refused() {
    let mut s = open_session();
    s.handle(surface_ready(1, 10)).unwrap();
    s.handle(Message::CloseWindow {
        window: WindowId(1),
    })
    .unwrap();
    assert_eq!(
        s.handle(presented(1, 10, 1)),
        Err(SessionError::UnknownWindow(WindowId(1)))
    );
}

#[test]
fn a_frame_must_name_the_windows_current_surface() {
    let mut s = open_session();
    s.handle(surface_ready(1, 10)).unwrap();
    assert_eq!(
        s.handle(presented(1, 99, 1)),
        Err(SessionError::SurfaceMismatch(WindowId(1)))
    );
}

#[test]
fn frame_numbers_must_increase() {
    let mut s = open_session();
    s.handle(surface_ready(1, 10)).unwrap();
    s.handle(presented(1, 10, 5)).unwrap();
    assert_eq!(
        s.handle(presented(1, 10, 5)),
        Err(SessionError::FrameOutOfOrder {
            window: WindowId(1),
            last: 5,
            got: 5,
        })
    );
}

#[test]
fn a_new_surface_resets_the_frame_count() {
    let mut s = open_session();
    s.handle(surface_ready(1, 10)).unwrap();
    s.handle(presented(1, 10, 5)).unwrap();
    // After a resize the window gets a new surface, and its frames start again.
    s.handle(surface_ready(1, 11)).unwrap();
    assert_eq!(s.handle(presented(1, 11, 1)).unwrap(), None);
    assert_eq!(s.open_windows(), 1);
}

#[test]
fn messages_arrive_as_encoded_bytes() {
    // The transport delivers frames as bytes. Decode each one, then hand it to the session.
    let mut s = Session::new();
    let mut wire = Vec::new();
    protocol::encode(&hello(), &mut wire);
    protocol::encode(&surface_ready(3, 30), &mut wire);
    protocol::encode(&presented(3, 30, 1), &mut wire);

    let mut replies = Vec::new();
    let mut at = 0;
    while at < wire.len() {
        let (message, used) = protocol::decode(&wire[at..]).expect("complete frame");
        at += used;
        if let Some(reply) = s.handle(message).expect("valid session") {
            replies.push(reply);
        }
    }
    assert_eq!(
        replies,
        vec![Message::Welcome {
            version: PROTOCOL_VERSION
        }]
    );
    assert!(s.is_open(WindowId(3)));
}
