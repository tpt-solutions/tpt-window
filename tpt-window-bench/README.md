# tpt-window-bench

A benchmark that runs tpt-window and winit 0.30 on the same work, so their event loops can be compared directly.
It is not published.

## Contents

- [What it measures](#what-it-measures)
- [How the two sides are kept equal](#how-the-two-sides-are-kept-equal)
- [Usage](#usage)
- [Output](#output)
- [Reading the results](#reading-the-results)
- [What it does not measure](#what-it-does-not-measure)
- [Platform](#platform)
- [Requirements](#requirements)
- [Documentation](#documentation)
- [License](#license)

## What it measures

Both sides run the same loop: a caller-owned loop that posts `WM_MOUSEMOVE` to its own hidden window and counts the
cursor-move events it gets back.

- **Throughput:** events per second when posting in batches of 400.
- **Latency:** the time from posting one message until the loop sees its event, reported as p50 and p99.

## How the two sides are kept equal

- **Same work.** Both sides post the same message to a hidden window they own and count the same event back.
- **Same pump.** Both use a zero-timeout pump, so the loop spins instead of blocking. The numbers therefore measure
  the library's per-event overhead, not the wait for the operating system.
- **One library per process.** Both libraries want the thread's message queue, so the benchmark runs one of them
  at a time.

## Usage

Run one library per process:

```sh
cargo run --release -p tpt-window-bench -- tpt
cargo run --release -p tpt-window-bench -- winit
```

The first argument selects the library: `tpt` or `winit`. Any other value prints the usage line,
`usage: tpt-window-bench <tpt|winit>`, and exits.

## Output

Each run reports the throughput and the p50 and p99 latency for its library. Run the two sides one after the other,
on the same machine, with nothing else running. Compare the two runs, not one run against a number from another
machine.

## Reading the results

- Run each side separately, in release mode, on an idle machine. Results depend on the CPU, the display driver and
  background load.
- Compare p50 and p99 as well as throughput. A library can have high throughput and a poor tail.
- Repeat each run a few times. A single run on a busy machine can differ from the next by more than the gap you are
  looking for.
- The numbers are a comparison on one machine, not a claim about either library in general.

## What it does not measure

- **Rendering.** No frame is drawn, so the cost of presenting a frame is not included.
- **Waiting.** The zero-timeout pump never blocks, so the cost of sleeping until an event arrives is not included.
- **Real input.** The events are posted messages, not hardware input, so the driver and input stack are not included.
- **Multiple windows and large queues.** The benchmark uses one window and a small batch size.

## Platform

Windows only. The benchmark posts Win32 messages and creates hidden windows. On other platforms the binary prints a
message and exits.

## Requirements

Windows 10 or later. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Workspace overview: [README.md](../README.md)
- The Win32 backend it measures: [tpt-window-sys-win32](../tpt-window-sys-win32/README.md)

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at your option.
