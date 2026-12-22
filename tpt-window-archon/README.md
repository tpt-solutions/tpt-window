# tpt-window-archon

The capability bridge between [tpt-window](../tpt-window) and
[tpt-archon](https://github.com/tpt-solutions/tpt-archon). It maps window access onto archon's
capabilities, signs input events with a key held by a trusted router, and routes events only to holders
of a live capability.

It works without tpt-archon. The authority that decides whether a capability is live is a trait
(`Authority`). The tests supply a mock authority that follows archon's semantics.

> **Status: experimental.** The design is tested end to end against a mock authority. It has not been run
> against a live tpt-archon, and the tpt-archon adapter is not written yet.

## Contents

- [What it provides](#what-it-provides)
- [The three properties it checks](#the-three-properties-it-checks)
- [Quick start](#quick-start)
- [Capabilities](#capabilities)
- [Signed events](#signed-events)
- [The router](#the-router)
- [Session logs](#session-logs)
- [Harness](#harness)
- [Security notes](#security-notes)
- [Status](#status)
- [Testing](#testing)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## What it provides

| Module | Contents |
|--------|----------|
| `capability` | Maps window scopes (`CapabilityToken`) onto archon's `Resource` and `Right` pairs. `requirements` returns what a scope needs. The `Authority` trait decides whether a token is live. |
| `envelope` | `EventSigner` signs events with Ed25519. `EventVerifier` checks them with the public key only, and enforces sequence numbers. `SignedEvent` is the signed form. |
| `router` | `WindowRouter`, generic over an `Authority`. It registers windows, checks capabilities on delivery and receive, signs what it delivers, and keeps one inbox per window. |
| `session_log` | `SessionLogSigner` writes a signed log of a session. `verify_session_log` checks a log and returns its events. |
| `harness` | `AgentHarness`, a headless harness that drives an agent's observe and act steps through the router. |

Resources and rights:

- A window is a `Resource::Channel(window id)`.
- The input device is `Resource::Device(INPUT_DEVICE)` and the display device is
  `Resource::Device(DISPLAY_DEVICE)`.
- A `Right` is `Read`, `Write` or `ReadWrite`. `ReadWrite` covers both.

## The three properties it checks

Each is covered by a named test:

- **View-only tokens.** A read-only capability on a window's channel lets an observer receive its events
  and nothing else. The router refuses its input
  (`tests/harness.rs`, `an_agent_without_write_rights_cannot_send_input`).
- **Sandboxed plugin windows.** A window scoped to its own input, with no global input and no display
  device, receives only its own events. Global input also needs read on the input device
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

Each call takes the capabilities the caller presents, as a slice of the authority's token type.

## Capabilities

`capability::requirements(&token, window)` returns the `(Resource, Right)` pairs a scope needs, as a
`Requirements` value. The router uses it on every receive.

- A scope that reads the window only needs read on the window's channel.
- A scope with global input also needs read on the input device.
- A scope with any-display placement also needs read on the display device.
- A scope the mapping cannot express is rejected with `ScopeError::Unsupported`, not granted in a weaker
  form. Child-window scopes are in this group.

`Authority::authorizes(&token, resource, right)` is the one method an adapter implements. The router
calls it with each presented token.

## Signed events

- `EventSigner::new(key)` takes an Ed25519 signing key. `verifying_key()` gives the public key to
  receivers. `sign(window, event)` returns a `SignedEvent`.
- Each signature covers the window id, a per-window sequence number, and a canonical encoding of the
  event. The encoding is the `tpt-window-core` codec. A changed, moved or replayed event fails the
  check.
- `EventVerifier::new(key)` checks signatures with the public key only, so a receiver cannot forge events
  for another window. `verify` returns the event, or a `VerifyError`. It refuses a sequence number it has
  already seen, and one that goes backwards.

Keep one `EventVerifier` for the session. A new verifier has no history, so it would accept a replay.

## The router

- `WindowRouter::new(authority, signer)` builds a router.
- `open_window(&owner, window, token)` registers a window. The owner must hold read on the window's
  channel, so only a party given the window can register it. A scope that cannot be routed is refused
  here, not quietly downgraded.
- `deliver(&source, window, event)` checks write access, then signs the event and queues it. Failure leaves
  no signature and uses no sequence number.
- `receive(&caps, window)` returns the pending signed events. The caller must hold every right the window's
  scope needs.
- `close_window(window)` drops the window's pending events. The signer keeps the window's sequence counter,
  so an old event cannot be replayed into a window that is registered again under the same id.
- `verifying_key()` gives the public key to receivers.
- `INBOX_CAPACITY` (1024) bounds each window's inbox.

`RouteError` says why a call failed:

| Variant | Meaning |
|---------|---------|
| `Denied` | No presented capability authorizes the right. |
| `InboxFull` | The window's inbox is full. Nothing was signed or stored; retry after the owner receives. |
| `NoSuchWindow(id)` | The window is not registered. |
| `Scope(ScopeError)` | The window's scope cannot be routed yet. |

## Session logs

`SessionLogSigner` writes a signed log of a session, one event at a time:

1. `header()` writes the magic `TPTSLG01`, which starts every log.
2. `append(&event, &mut out)` adds one signed event.
3. `finish(&mut out)` writes the closing record. A log without it is unfinished.

`verify_session_log(&verifying_key, &bytes)` checks the log's structure and signatures and returns the
events. A bad magic, a truncated log, an unfinished log, trailing data after the end, or a bad signature is
an error, reported as a `LogError`. The verifier is fuzzed (see the [fuzz crate](../fuzz)).

## Harness

`AgentHarness` runs an agent through the router without a display. Its `observe` and `act` methods take the
agent's capabilities and check each step, so the tests can see what an agent is allowed to see and do.
`HarnessError` reports a refused routing call or a failed verification.

## Security notes

- **Keys.** Signing keys are passed in by the caller and zeroized when dropped (the `zeroize` feature of
  `ed25519-dalek`). Key storage is not in this crate yet; the key should come from archon's protected store.
- **Revocation.** The authority decides liveness on every check. A revoked token is refused on its next use,
  not when some cache expires.
- **Forgery.** The receiver holds only the public key, so it cannot sign events itself.
- **Replay and reorder.** Sequence numbers, bound into each signature, stop replays. A verifier that restarts
  loses its history, so restart it only with a fresh router key or a new session.

## Status

Experimental. The design is tested end to end against the mock authority. Not yet done:

- The tpt-archon adapter (`SharedIssuer` to `Authority`). The adapter belongs in tpt-archon, and this crate
  does not depend on it.
- Key storage. The signing key is passed in by the caller.
- Running against a live tpt-archon.

## Testing

```sh
cargo test -p tpt-window-archon
```

| Test file | What it checks |
|-----------|----------------|
| `tests/routing.rs` | Delivery and receive need the right capabilities, owners receive verified events, revoked capabilities stop working at both ends, and global input needs the input device as well. |
| `tests/harness.rs` | Events are cut into frames at yield points; events after the last yield wait for the next frame; another window's events are ignored; a view-only agent cannot send input; a revoked agent is refused at once. |

Unit tests in `capability.rs`, `envelope.rs` and `session_log.rs` cover the mapping, the signature format and the
log format. The mock authority in the tests follows archon's semantics: a token is live only while not revoked,
and `ReadWrite` covers both rights.

## Requirements

Minimum supported Rust version: **1.85** (edition 2024). Depends on `tpt-window-core` and `ed25519-dalek` 3
(with the `zeroize` feature).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Plan and open decisions: [todo.md](../todo.md)
- Event codec used for signing: [tpt-window-core](../tpt-window-core/README.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE))
- MIT license ([LICENSE-MIT](../LICENSE-MIT))

at your option.
