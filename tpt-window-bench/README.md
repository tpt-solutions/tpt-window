# tpt-window-bench

A benchmark that runs tpt-window and winit 0.30 on the same work, so their event loops can be
compared directly. It is not published.

## What it measures

Both sides run the same loop: a caller-owned loop that posts `WM_MOUSEMOVE` to its own hidden
window and counts the cursor-move events it gets back.

- **Throughput:** events per second when posting in batches of 400.
- **Latency:** the time from posting one message until the loop sees its event, reported as p50
  and p99.

Both sides use a zero-timeout pump, so the loop spins instead of blocking. That measures the
library's overhead, not the wait for the OS.

## Usage

Run one library per process, since both want the thread's message queue:

```sh
cargo run --release -p tpt-window-bench -- tpt
cargo run --release -p tpt-window-bench -- winit
```

The first argument selects the library: `tpt` or `winit`. Any other value prints the usage.

## Platform

Windows only. The benchmark posts Win32 messages and creates hidden windows. On other platforms
the binary prints a message and exits.

## Reading the results

- Run each side separately, in release mode, on an idle machine. Results depend on the CPU, the
  display driver and background load.
- Compare p50 and p99 as well as throughput. A library can have high throughput and a poor tail.
- The numbers are a comparison on one machine, not a claim about either library in general.

## Requirements

Windows 10 or later. Minimum supported Rust version: **1.85** (edition 2024).

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Workspace overview: [README.md](../README.md)

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at your option.
