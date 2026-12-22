# tpt-window-fuzz

Fuzz targets for the parts of tpt-window that read bytes from outside the process: the event codec, the display
protocol decoder, the shared frame ring, and the session-log verifier. This crate is not published and is not part of
the workspace build.

The rule the targets enforce is the same everywhere: bytes from a peer must produce a value or an error, never a
panic, and never a read past the data that was given.

## Contents

- [Targets](#targets)
- [Running](#running)
- [Reading a crash](#reading-a-crash)
- [Adding a target](#adding-a-target)
- [In CI](#in-ci)
- [Documentation](#documentation)
- [License](#license)

## Targets

| Target | Checks |
|--------|--------|
| `codec_decode` | Arbitrary bytes decode to an event or an error, never a panic. A successful decode re-encodes to exactly the bytes it consumed. This found a `ModifiersChanged` byte that decoded by masking. |
| `protocol_decode` | Arbitrary bytes decode to a protocol message or an error, never a panic. The decoder does not allocate for a declared length above the limit. |
| `frame_ring` | Random bytes in a ring's memory, and random push and pop sequences, never panic and never move the consumer past a corrupt frame. |
| `session_log_verify` | Arbitrary bytes verify to an error, never a panic. Only logs signed with the fuzzer's key can verify, so this mainly checks the parser's bounds. |

The targets live in [`fuzz_targets/`](fuzz_targets/). Each one is a `libfuzzer` target, built with `cargo-fuzz`.

Which crate each target exercises:

- `codec_decode`: `tpt_window_core::codec`, the event wire format.
- `protocol_decode`: `tpt_window_core::protocol`, the display protocol messages.
- `frame_ring`: `tpt_window_core::channel`, the shared-memory ring.
- `session_log_verify`: `tpt_window_archon::session_log`, the signed session log.

## Running

Requires nightly Rust and `cargo-fuzz`:

```sh
cargo install cargo-fuzz
cd fuzz
cargo +nightly fuzz run codec_decode -- -max_total_time=60
```

Replace `codec_decode` with any target name. Every target can be run the same way. `cargo fuzz list` shows them all.

Without `-max_total_time`, a target runs until it is stopped or finds a crash. A time limit makes the run repeatable in
CI.

## Reading a crash

When a target finds an input that panics, `cargo-fuzz` writes it to `fuzz/artifacts/<target>/`. Reproduce it with:

```sh
cargo +nightly fuzz run codec_decode fuzz/artifacts/codec_decode/<crash-file>
```

Turn the input into a unit test in the crate it came from before fixing the bug, so the fix stays fixed.

## Adding a target

1. Add a file under `fuzz_targets/` with a `fuzz_target!` body.
2. Add a `[[bin]]` entry for it in `Cargo.toml`.
3. Document the property it checks in the table above, and in the changelog.

Keep the target small: feed the bytes to one decoder, and assert the property. A round-trip assertion is worth adding
where the format allows one, as `codec_decode` does.

## In CI

CI runs every target for 60 seconds on nightly (the `fuzz` job).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Workspace overview: [README.md](../README.md)
- The codec and protocol these targets exercise: [tpt-window-core](../tpt-window-core/README.md)

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at your option.
