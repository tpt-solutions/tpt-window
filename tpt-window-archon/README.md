# tpt-window-archon

The capability bridge between [tpt-window](../tpt-window) and
[tpt-archon](https://github.com/tpt-solutions/tpt-archon). It maps window access onto
archon's capabilities, signs input events, and routes them only to holders of a live
capability. It works without tpt-archon: the authority is a trait, and the tests use a mock.

## Features

- **Capability mapping.** tpt-window's `CapabilityToken` scopes become archon's channel and
  device resources. Child-window scopes are rejected, not granted.
- **Signed input.** Input events are signed with Ed25519 by the trusted router. Applications
  verify them with the public key only.
- **Replay and reorder protection.** Each signature covers the window id, a per-window sequence
  number and a canonical encoding of the event, so altered, moved or replayed events fail.
- **A gated router.** `WindowRouter` checks a capability on every delivery and every receive,
  signs what it delivers, and keeps one inbox per window.
- **Revocation.** A revoked capability is refused at once, on the next check.
- **Session logs.** A signed log of a session, with a verifier, so a recorded run can be
  checked afterwards. The verifier is fuzzed.
- **Zeroized keys.** Signing keys are wiped from memory when dropped.

## What it provides

| Module | Contents |
|--------|----------|
| `capability` | Maps window scopes onto archon's `Resource::Channel` and `Resource::Device`. Global input and any-display placement each need one device read. |
| `envelope` | `EventSigner`, `EventVerifier`, `SignedEvent`. Events are encoded with `tpt-window-core`'s codec. |
| `router` | `WindowRouter` and `RouteError`, generic over an `Authority`. |
| `harness` | A headless harness that checks capability routing and revocation end to end. |
| `session_log` | A signed session log and its verification. |

The three properties the tests check:

- **View-only tokens.** A read-only capability lets an observer receive a window's events and
  nothing else. The router refuses its input (`tests/harness.rs`,
  `an_agent_without_write_rights_cannot_send_input`).
- **Sandboxed plugin windows.** A window scoped to its own input, with no global input and no
  display device, receives only its own events. Global input also needs read on the input device
  (`tests/routing.rs`, `global_input_needs_the_input_device_read_as_well`).
- **Revocable remote control.** A source's write capability is refused the moment it is revoked
  (`tests/harness.rs`, `a_revoked_agent_is_refused_at_once`).

## Quick start

```rust,ignore
use tpt_window_archon::{EventSigner, EventVerifier, WindowRouter};

// The router is generic over an Authority, which decides whether a token is live.
let mut router = WindowRouter::new(authority, EventSigner::new(signing_key));
router.open_window(&owner_tokens, window_id, scope_token)?; // the owner must be able to read the channel

// A source delivers an event with the capabilities it holds. The router checks write
// access, signs the event and queues it in the window's inbox.
router.deliver(&source_tokens, window_id, event)?;

// The receiver needs only the router's public key. Keep one verifier for the whole session:
// it tracks sequence numbers, so a replayed event is refused.
let mut verifier = EventVerifier::new(router.verifying_key());

// The window's holder takes its pending events.
for signed in router.receive(&holder_tokens, window_id)? {
    let event = verifier.verify(&signed)?;
}
```

The router is generic over the `Authority` trait. In tpt-archon that trait is implemented
by a small adapter over `CapabilityIssuer::authorizes`. The adapter belongs in tpt-archon, and
this crate does not depend on it. The tests use a mock authority that follows archon's
semantics: a token is live only while not revoked, and `ReadWrite` covers both rights.

## Status

Experimental. The design is tested end to end against the mock authority. It has not been
run against a live tpt-archon.

Not yet done:

- The tpt-archon adapter (`SharedIssuer` to `Authority`).
- Key storage. The signing key is passed in by the caller. It should come from archon's
  protected store.

## Testing

```sh
cargo test -p tpt-window-archon
```

`tests/routing.rs` and `tests/harness.rs` run the router against the mock authority. The
session-log verifier has a fuzz target in the workspace's `fuzz/` directory.

## Requirements

Minimum supported Rust version: **1.85** (edition 2024). Depends on `tpt-window-core`,
`ed25519-dalek` 3 and `zeroize`.

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Plan and open decisions: [todo.md](../todo.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
