# tpt-window-fuzz

Fuzz targets for the parts of tpt-window that read bytes from outside the process: the event
codec, the display protocol decoder, the shared frame ring, and the session-log verifier. This
crate is not published and is not part of the workspace build.

## Targets

| Target | Checks |
|--------|--------|
| `codec_decode` | Arbitrary bytes decode to an event or an error, never a panic. A successful decode re-encodes to exactly the bytes it consumed. This found a `ModifiersChanged` byte that decoded by masking. |
| `protocol_decode` | Arbitrary bytes decode to a protocol message or an error, never a panic. The decoder does not allocate for a declared length above the limit. |
| `frame_ring` | Random bytes in a ring's memory, and random push and pop sequences, never panic and never move the consumer past a corrupt frame. |
| `session_log_verify` | Arbitrary bytes verify to an error, never a panic. Only logs signed with the fuzzer's key can verify, so this mainly checks the parser's bounds. |

The targets live in [`fuzz_targets/`](fuzz_targets/). Each one is a `libfuzzer` target.

## Running

Requires nightly Rust and `cargo-fuzz`:

```sh
cargo install cargo-fuzz
cd fuzz
cargo +nightly fuzz run codec_decode -- -max_total_time=60
```

Replace `codec_decode` with any target name. CI runs every target for 60 seconds on nightly
(the `fuzz` job).

## Adding a target

1. Add a file under `fuzz_targets/` with a `fuzz_target!` body.
2. Add a `[[bin]]` entry for it in `Cargo.toml`.
3. Document the property it checks in the table above, and in the changelog.

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Workspace overview: [README.md](../README.md)

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at your option.
