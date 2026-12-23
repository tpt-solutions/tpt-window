# Publishing to crates.io

Tracks the first release (`0.1.0`) of the tpt-window workspace to crates.io.
Nothing has been published yet, and no release tag exists. Update the checkboxes and the status table as work lands.

Related: [todo.md](todo.md) (Phase 5 and Phase 6 C, "Publish to crates.io"), [MIGRATION.md](MIGRATION.md), [CONTRIBUTING.md](CONTRIBUTING.md).

## Scope

18 crates are published. Three workspace members are not:

- `tpt-window-bench` (`publish = false`, a benchmark that is never shipped).
- `tpt-window-fuzz` in `fuzz/` (`publish = false`, and excluded from the workspace).
- `tpt-window-raster` (excluded from the workspace, because it depends on `tpt-raster` by a sibling path). It cannot be published until that path dependency is on the registry.

All published crates share `version = "0.1.0"` through `[workspace.package]`, so they are released together at the same version.

## Status

Tiers are set by the workspace path dependencies. A crate is in tier N+1 if it depends on a tier N crate.

| # | Crate | Tier | Depends on (path, published) | Published | Dry-run | Notes |
|---|-------|------|------------------------------|-----------|---------|-------|
| 1 | `tpt-window-core` | 0 | none | [ ] | [x] passes (2026-12-23) | Core types, traits, event queue, protocol |
| 2 | `tpt-window-archon` | 1 | core | [ ] | [x] passes (2026-12-23) | Capability-signed events. Adds `ed25519-dalek` 3 |
| 3 | `tpt-window-gamepad` | 1 | none | [ ] | [x] passes (2026-12-23) | Optional, `gilrs` |
| 4 | `tpt-window-shm` | 1 | none | [ ] | [x] passes (2026-12-23) | Shared-memory transport (Windows) |
| 5 | `tpt-window-memfd` | 1 | none | [ ] | [x] passes (2026-12-23) | Shared-memory transport (Linux) |
| 6 | `tpt-window-test-utils` | 1 | core (dev: core `ecs`) | [ ] | [x] passes (2026-12-23) | Headless backend. Dev-dependency of the facade and bevy |
| 7 | `tpt-window-sys-win32` | 1 | core | [ ] | [x] passes (2026-12-23) | Windows backend |
| 8 | `tpt-window-sys-cocoa` | 1 | core | [ ] | [x] passes (2026-12-23) | macOS backend, compile-checked only |
| 9 | `tpt-window-sys-x11` | 1 | core | [ ] | [x] passes (2026-12-23) | Linux X11 backend |
| 10 | `tpt-window-sys-wayland` | 1 | core | [ ] | [x] passes (2026-12-23) | Linux Wayland backend |
| 11 | `tpt-window-sys-wasm` | 1 | core | [ ] | [x] passes (2026-12-23) | Web backend |
| 12 | `tpt-window-server` | 1 | core | [ ] | [x] passes (2026-12-23) | Display server state machine. No I/O yet |
| 13 | `tpt-window` | 2 | core, archon, gamepad, all sys-* (dev: test-utils) | [ ] | [x] passes (2026-12-23) | Facade. Needs tier 1 on the registry first |
| 14 | `tpt-window-winit-compat` | 3 | tpt-window | [ ] | [x] passes (2026-12-23) | winit 0.30 style `ApplicationHandler` |
| 15 | `tpt-window-bevy` | 3 | tpt-window, core, test-utils (dev) | [ ] | [x] passes (2026-12-23) | Bevy ECS resources and pump |
| 16 | `tpt-window-dx12` | 3 | tpt-window (Windows target only) | [ ] | [x] passes (2026-12-23) | Direct3D 12 presentation helper |
| 17 | `tpt-window-vulkan` | 3 | tpt-window | [ ] | [x] passes (2026-12-23) | Vulkan presentation helper |
| 18 | `tpt-window-metal` | 3 | tpt-window (macOS target only) | [ ] | [x] passes (2026-12-23) | Metal presentation helper, compile-checked only |

Tier 1 crates depend only on `tpt-window-core` or on nothing in the workspace. Tier 3 includes the GPU helpers because they depend on the facade. Confirm the tiers with `cargo tree -p <crate> --depth 1` before publishing.

Dry-runs were re-run on 2026-12-23 after the metadata and README changes, and all 18 crates pass (see the release log). The 2026-11-27 pass predates those changes. Re-run before publishing, because the tree will change again. Cargo resolves the workspace's path dependencies against each other in `--workspace` mode, so no crate has to be on the registry first. The per-crate dry-runs in the publish procedure only work once the tier before is live.

## Blockers

Gating work for the release (Phase 6 A is done):

- [x] Phase 6 A correctness items (the first three) are done. See [todo.md](todo.md).
- [x] **crates.io names are free** (checked 2026-12-23 against the crates.io sparse index: all 18 return 404, and a control name that exists returns 200). Re-check immediately before the first publish, since a name can be taken at any time.
- [x] **Licence texts are in each crate** (2026-12-23, commit `b140859`). `LICENSE-MIT` and `LICENSE-APACHE` are copied into each of the 18 published crate directories, and `cargo package --list` shows them.
- [x] **`sys-wasm` `browser-check/` is excluded** (checked 2026-12-23). `cargo package --list -p tpt-window-sys-wasm` shows only `src/`, `Cargo.toml`, `README.md`, `CHANGELOG.md`, licences and `Cargo.lock`. No `browser-check/` file appears.
- [x] **The four crates not in the first list are in scope** (confirmed by the maintainer, 2026-12-23): `tpt-window-server`, `-dx12`, `-vulkan` and `-metal`. Their READMEs state how far each has been verified; Metal is compile-checked only.
- [x] **Changelogs are versioned.** All 18 published crates have `## [0.1.0] - 2026-12-23` with an empty `## [Unreleased]` above it (commit `b140859`).

## Pre-flight checks (run once, before tier 0)

- [x] `git status` is clean and on `master`. Candidate release commit: `b140859`. Not pushed, so CI has not run on it.
- [x] `cargo deny check` passes (2026-12-23, commit `c54d14c`). The `ttf-parser` advisory is gone: winit's default `wayland-csd-adwaita` feature (which pulls `sctk-adwaita` → `ab_glyph` → `owned_ttf_parser` → `ttf-parser`) is off in `tpt-window-winit-compat` and `tpt-window-bench`, which are dev/bench-only. Linux tree checked with `cargo tree -i ttf-parser --target x86_64-unknown-linux-gnu`: no match. Advisories, bans, licences and sources are ok.
- [x] Yanked dependencies are updated (2026-12-23). `cargo update -p` moved `pin-project-lite` to 0.2.19, `serde`, `serde_core` and `serde_derive` to 1.0.230, and `owned_ttf_parser` to 0.25.3 in `Cargo.lock`. The workspace dry-run that followed reports no yanked warnings. Only `Cargo.lock` changed. The yanked versions were a lockfile issue, not a publish blocker.
- [x] `cargo test --workspace` passes on Windows (2026-12-23, commit `dfc9810`). The `touch` tests now poll until delivery (5 s deadline) instead of a fixed 1 s budget. Full run: exit 0, 74 test binaries, no failures. Isolated loop: 100 of 100 passed after the change, against one failure in the earlier 40-run loop. The root cause of the missed delivery is not established. CI has not run on the release commit.
- [x] `cargo +1.85.0 test --workspace --exclude tpt-window-raster --no-run` passes (MSRV, 2026-12-23).
- [ ] `cargo semver-checks`: not run. There is no published 0.1.0 baseline, so the check cannot say anything for a first release. Mark as N/A for `0.1.0` unless a baseline exists.
- [x] Every published crate has a `README.md` and a `CHANGELOG.md`. Checked 2026-12-23: all 18 have both. The READMEs were expanded on 2026-12-23, so re-read them before publishing.
- [x] Each crate's `Cargo.toml` has `description`, `keywords` (at most 5), `categories` and `repository` (checked 2026-12-23 from `cargo metadata` for all 18: every keyword list is at most 5 and every category is a crates.io slug).
- [x] Path dependencies between published crates all carry `version = "^0.1.0"` (checked 2026-12-23 for all 18 from `cargo metadata`).
- [x] `cargo package --list -p <crate>` checked per crate (2026-12-23, all 18). No `target/`, `node_modules/`, `browser-check/`, secrets or `.DS_Store` in any list.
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
         tpt-window-sys-x11 tpt-window-sys-wayland tpt-window-sys-wasm \
         tpt-window-server; do
  cargo publish --dry-run -p "$c" && cargo publish -p "$c"
done

# tier 2
cargo publish --dry-run -p tpt-window && cargo publish -p tpt-window

# tier 3 (any order within the tier)
for c in tpt-window-winit-compat tpt-window-bevy tpt-window-dx12 \
         tpt-window-vulkan tpt-window-metal; do
  cargo publish --dry-run -p "$c" && cargo publish -p "$c"
done
```

Notes:

- `cargo publish` needs a crates.io API token (`cargo login`). Do not paste the token into this file or into a commit.
- Publishing is permanent. A version can be yanked but never deleted or reused. Do not publish until the dry-run output for that crate has been read.
- If a publish fails partway through, do not re-run the whole script. Record which crates are live in the status table, then continue from the first unpublished crate.

## After publishing

- [ ] Tag the release: `git tag v0.1.0` on the published SHA, and push the tag (push is manual). No tag exists yet.
- [ ] Create a GitHub release for `v0.1.0` that links each crate's crates.io page.
- [ ] Check each crate's docs.rs build. Fix any `docs.rs` failure with a patch release.
- [ ] Update the README install instructions from the git dependency to `tpt-window = "0.1"`. The crate READMEs and the root README currently give the git URL, and so do the `templates/`.
- [ ] Update the templates in `templates/` (`gpu-app`, `headless-test`, `wasm-app`, `window-minimal`). They depend on git URLs today. `scripts/check_templates.py` rewrites those URLs to local paths, so it needs to keep working.
- [ ] Update [todo.md](todo.md): mark "Publish to crates.io" done and record the release date.
- [ ] Decide whether to adopt `release-plz` for later releases. It is out of scope for `0.1.0`, as noted in the CI item of [todo.md](todo.md) (Phase 6 A/B).

## Release log

| Date | Step | Result |
|------|------|--------|
| 2026-11-27 | `cargo publish --dry-run -p tpt-window-core` | Passed (33 files, 180.5 KiB packaged) |
| 2026-11-27 | `cargo publish --dry-run --workspace --allow-dirty` | Exit 0 with the 15 crates then listed, all packaged and verified, no errors or warnings. Verified on Windows only, so Linux, macOS and wasm code paths are not compiled in the verify step. Tracked files were clean; only this untracked PUBLISH.md was present (`--allow-dirty` was passed anyway) |
| 2026-12-23 | Review of this file against the workspace | Found 18 publishable crates, not 15: `tpt-window-server`, `-dx12`, `-vulkan` and `-metal` were missing. Re-tiered them. Confirmed the licence files are still absent from every crate directory. No dry-run or publish was run |
| 2026-12-23 | `cargo publish --dry-run -p tpt-window-core` | Passed. 33 files, 193.7 KiB packaged, verified. Warns that `pin-project-lite` 0.2.17 in `Cargo.lock` is yanked |
| 2026-12-23 | `cargo publish --dry-run --workspace` | Exit 0. All 18 crates packaged and verified, each aborted at upload as intended. Warnings: `pin-project-lite` 0.2.17, `serde` 1.0.229, `serde_core` 1.0.229 and `serde_derive` 1.0.229 are yanked in `Cargo.lock`. No licence file is in any package, so the licence blocker still holds. Run on Windows only |
| 2026-12-23 | `cargo update -p pin-project-lite -p serde -p serde_core -p serde_derive -p owned_ttf_parser`, then `cargo publish --dry-run --workspace` | Lockfile moved to non-yanked versions. Dry-run exit 0, 18 crates packaged, no yanked warnings. Only `Cargo.lock` and `PUBLISH.md` changed. Licence blocker unchanged |
| 2026-12-23 | Changelog rename and licence copy, commit `b140859` | `## [0.1.0] - 2026-12-23` in all 18 published crates. `LICENSE-MIT` and `LICENSE-APACHE` copied into each. Names confirmed free on the crates.io index |
| 2026-12-23 | Pre-flight run | Failed, publish not started. `cargo deny check`: advisory `RUSTSEC-2026-0192` (`ttf-parser` unmaintained, dev-only path). `cargo test --workspace --no-fail-fast`: passed once; `touch` test failed 1 of 5 isolated runs with `STATUS_STACK_BUFFER_OVERRUN`. MSRV 1.85 test build passes. `cargo semver-checks` not applicable to a first release. CI not run (not pushed) |
| 2026-12-23 | Pushed `83d042f`; CI run 51176567983 | Failed on two jobs: MSRV (`cargo build --workspace --all-targets`) and Ubuntu (`cargo clippy ... -D warnings`). Cause: the lockfile update in `d2e9f2a` moved `owned_ttf_parser` to 0.25.3, which breaks `ab_glyph` 0.2.32 on Linux (a Linux-only path via `sctk-adwaita`). Fixed by updating `ab_glyph` to 0.2.33. Reproduced in WSL Ubuntu: clippy with `-D warnings` and the 1.85 build both pass after the fix. The Windows build also passes. `cargo deny` still fails on RUSTSEC-2026-0192 (see pre-flight) |
| 2026-12-23 | `c54d14c` (winit default features off), `dfc9810` (touch wait) | `cargo deny check` passes. `cargo test --workspace --exclude tpt-window-raster --no-fail-fast` exit 0, 74 binaries. winit-compat tests build on Windows and WSL Ubuntu (no `ttf-parser` in the Linux tree). Not pushed; CI not run on these commits |
| 2026-12-23 | `cargo publish --dry-run --workspace` on `6b09a9b` | Exit 0. All 18 crates packaged and verified, each aborted at upload as intended. No yanked-version warnings. Names re-checked against the sparse index: all 18 return 404 (free). CI still not run on these commits |
