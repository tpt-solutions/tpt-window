# Contributing

tpt-window accepts **issues only**. Pull requests are not accepted.

- Bug reports, feature requests and questions: open an issue at
  https://github.com/tpt-solutions/tpt-window/issues.
- Please include your platform, backend, and a minimal reproduction.
- Do not report security problems with exploit details in a public issue; say that
  you have a security concern and a maintainer will follow up.

## Licence

The project is dual-licensed MIT OR Apache-2.0. Dependencies must be MIT,
BSD-2/3-Clause, ISC, Zlib or Unicode-3.0 (no GPL/LGPL/AGPL/MPL/SSPL/BSL),
enforced by `cargo deny check`.

**Apache-2.0-only dependencies are banned.** A crate whose licence is Apache-2.0 alone
is rejected. A dual-licensed crate such as `MIT OR Apache-2.0` is accepted, because its
MIT option is allowed. The existing Apache-only crates are listed as named exceptions in
[deny.toml](deny.toml). Do not add a new exception without maintainer approval.
