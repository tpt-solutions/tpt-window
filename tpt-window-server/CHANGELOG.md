# Changelog

All notable changes to this crate are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before
1.0.0, breaking changes may appear in minor releases.

## [Unreleased]

## [0.1.0] - 2026-12-23

### Added
- `Session`: the server's state for one client connection. It handles the version handshake,
  window open and close, and presented frames, and returns the reply to send.
- `SessionError`: why a session ends, with a `Display` message for each case.
