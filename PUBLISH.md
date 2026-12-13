# Publishing to crates.io

Tracks the first release (`0.1.0`) of the tpt-window workspace to crates.io.
Nothing has been published yet. Update the checkboxes and the status table as work lands.

Related: [todo.md](todo.md) (Phase 5 and Phase 6 C, "Publish to crates.io"), [MIGRATION.md](MIGRATION.md), [CONTRIBUTING.md](CONTRIBUTING.md).

## Scope

15 crates are published. `tpt-window-bench` is excluded (`publish = false`, a benchmark that is never shipped).

All crates share `version = "0.1.0"` through `[workspace.package]`, so they are released together at the same version.

## Status

| # | Crate | Tier | Depends on (path, published) | Published | Dry-run | Notes |
|---|-------|------|------------------------------|-----------|---------|-------|
| 1 | `tpt-window-core` | 0 | none | [ ] | [x] passes (2026-11-27) | Core types, traits, event queue |
| 2 | `tpt-window-archon` | 1 | core | [ ] | [x] | Capability-signed events. Adds `ed25519-dalek` 3 |
| 3 | `tpt-window-gamepad` | 1 | none | [ ] | [x] | Optional, `gilrs` |
| 4 | `tpt-window-shm` | 1 | none | [ ] | [x] | Shared-memory transport (Windows) |
| 5 | `tpt-window-memfd` | 1 | none | [ ] | [x] | Shared-memory transport (Linux) |
| 6 | `tpt-window-test-utils` | 1 | core (dev: core `ecs`) | [ ] | [x] | Dev-dependency of bevy |
| 7 | `tpt-window-sys-win32` | 1 | core | [ ] | [x] | Windows backend |
| 8 | `tpt-window-sys-cocoa` | 1 | core | [ ] | [x] | macOS backend, CI-only check |
| 9 | `tpt-window-sys-x11` | 1 | core | [ ] | [x] | Linux X11 backend |
| 10 | `tpt-window-sys-wayland` | 1 | core | [ ] | [x] | Linux Wayland backend |
| 11 | `tpt-window-sys-wasm` | 1 | core | [ ] | [x] | Web backend |
| 12 | `tpt-window` | 2 | archon, gamepad, all sys-* (dev: test-utils) | [ ] | [x] | Facade. Needs tier 1 on the registry first |
| 13 | `tpt-window-wgpu` | 3 | tpt-window | [ ] | [x] | wgpu surface helpers |
| 14 | `tpt-window-winit-compat` | 3 | tpt-window | [ ] | [x] | winit 0.30 style `ApplicationHandler` |
| 15 | `tpt-window-bevy` | 3 | tpt-window (dev: test-utils) | [ ] | [x] | Bevy ECS resources and pump |

Tier 1 crates depend only on `tpt-window-core` or on nothing in the workspace. Confirm this with `cargo tree -p <crate> --depth 1` before publishing.

All 15 crates pass `cargo publish --dry-run --workspace` (2026-11-27). Cargo resolves the workspace's path dependencies against each other in that mode, so no crate has to be on the registry first. The per-crate dry-runs in the publish procedure only work once the tier before is live.

## Blockers

Gating work for the release (Phase 6 A is done):

- [x] Phase 6 A correctness items (the first three) are done. See [todo.md](todo.md).
- [ ] **crates.io names are free.** Check each name on crates.io before the first publish. A name cannot be reserved without publishing.
- [ ] **Licence texts are in each crate.** `LICENSE-MIT` and `LICENSE-APACHE` live only at the repository root, and `tpt-window-core` packages without them (33 files, no licence). Copy both into each published crate directory (or add them via `include`). The `license = "MIT OR Apache-2.0"` field alone is not enough for the crate tarball.
- [ ] **Decide on the `sys-wasm` `browser-check/` directory.** It is nested under `tpt-window-sys-wasm/` and is not a workspace member. Confirm it does not end up in the package (`cargo package --list -p tpt-window-sys-wasm` showed only `src/`, `Cargo.toml`, `README.md`, `CHANGELOG.md` and `Cargo.lock`, so it is currently excluded).

## Pre-flight checks (run once, before tier 0)

- [ ] `git status` is clean and on `master`, at the commit to be released. Record the SHA here: ________
- [ ] `cargo deny check` passes (licences, bans, sources).
- [ ] `cargo test --workspace` passes on Windows. CI is green on the release commit.
- [ ] `cargo +1.85 test --workspace --no-run` passes (MSRV).
- [ ] `cargo semver-checks` (or the CI `semver` job) passes. Nothing is published yet, so this is a sanity check against the first commit.
- [ ] Every published crate has a `README.md` and a `CHANGELOG.md`. Checked 2026-11-27: all 15 have both.
- [ ] Each crate's `Cargo.toml` has `description`, `keywords` (at most 5), `categories` (valid crates.io slugs) and `repository`.
- [ ] Path dependencies all carry `version = "0.1.0"`, so they resolve from the registry once published.
- [ ] `cargo package --list -p <crate>` is checked per crate. No `target/`, `node_modules/`, `browser-check/` or secrets in the list.
- [ ] Decide whether `0.1.0` is the first public version. The todo marks the API as not yet stable (Phase 4 and the Win32 and Wayland items are still open), so a `0.1.x` line may be the honest choice.

## Publish procedure

Publish strictly in tier order. Wait about a minute after each tier so the registry index updates before the next tier resolves its dependencies.

Dry-run first, then publish. Run from the repository root.

```sh
# tier 0
cargo publish --dry-run -p tpt-window-core
cargo publish -p tpt-window-core

# tier 1 (any order within the tier)
for c in tpt-window-archon tpt-window-gamepad tpt-window-shm tpt-window-memfd \
         tpt-window-test-utils tpt-window-sys-win32 tpt-window-sys-cocoa \
         tpt-window-sys-x11 tpt-window-sys-wayland tpt-window-sys-wasm; do
  cargo publish --dry-run -p "$c" && cargo publish -p "$c"
done

# tier 2
cargo publish --dry-run -p tpt-window && cargo publish -p tpt-window

# tier 3
for c in tpt-window-wgpu tpt-window-winit-compat tpt-window-bevy; do
  cargo publish --dry-run -p "$c" && cargo publish -p "$c"
done
```

Notes:

- `cargo publish` needs a crates.io API token (`cargo login`). Do not paste the token into this file or into a commit.
- Publishing is permanent. A version can be yanked but never deleted or reused. Do not publish until the dry-run output for that crate has been read.
- If a publish fails partway through, do not re-run the whole script. Record which crates are live in the status table, then continue from the first unpublished crate.

## After publishing

- [ ] Tag the release: `git tag v0.1.0` on the published SHA, and push the tag (push is manual).
- [ ] Create a GitHub release for `v0.1.0` that links each crate's crates.io page.
- [ ] Check each crate's docs.rs build. Fix any `docs.rs` failure with a patch release.
- [ ] Update the README install instructions from the git dependency to `tpt-window = "0.1"`.
- [ ] Update the templates in `templates/`. They depend on git URLs today. `scripts/check_templates.py` rewrites those URLs to local paths, so it needs to keep working.
- [ ] Update [todo.md](todo.md): mark "Publish to crates.io" done and record the release date.
- [ ] Decide whether to adopt `release-plz` for later releases. It is out of scope for `0.1.0`, as noted in the CI item of [todo.md](todo.md) (Phase 6 A/B).

## Release log

| Date | Step | Result |
|------|------|--------|
| 2026-11-27 | `cargo publish --dry-run -p tpt-window-core` | Passed (33 files, 180.5 KiB packaged) |
| 2026-11-27 | `cargo publish --dry-run --workspace --allow-dirty` | Exit 0, all 15 crates packaged and verified, no errors or warnings. Verified on Windows only, so Linux, macOS and wasm code paths are not compiled in the verify step. Tracked files were clean; only this untracked PUBLISH.md was present (`--allow-dirty` was passed anyway) |
