# wasm-browser-check

A browser harness that runs [`tpt-window-sys-wasm`](../README.md) in a real browser and checks the
events it reports for pointer, keyboard, text, wheel, canvas resize, release outside the canvas,
prevented default keys and a collapsed canvas. It is not part of the workspace and is not
published. CI runs it in the `browser` job, in Chromium, after building the wasm harness.

## What it checks

`src/lib.rs` is the wasm test page. `www/index.html` hosts it. `check.mjs` drives it with
Playwright and prints the cumulative event counts after each step. It reports any page errors.
The only console error that can appear is a missing favicon, and the page avoids that.

## Run

Requires `wasm-bindgen-cli` 0.2.130 (the same version as the crate), Node.js and a
Chromium-based browser.

```text
rustup target add wasm32-unknown-unknown
cargo build --target wasm32-unknown-unknown --release
wasm-bindgen --target web --out-dir www/pkg target/wasm32-unknown-unknown/release/wasm_browser_check.wasm
npm install
python -m http.server 8123 --bind 127.0.0.1 --directory www &
CHROME_PATH=/path/to/chrome npm run check
```

Leave `CHROME_PATH` unset to use the browser build that Playwright installs
(`npx playwright install chromium`).

## Not covered

- Firefox and Safari.
- Window state, cursor, icon, monitor, theme and proxy. These are compile-checked only.
- Device pixel ratio changes. Chromium's emulation does not notify those listeners.

## Documentation

- Changes: [CHANGELOG.md](CHANGELOG.md)
- Backend: [tpt-window-sys-wasm](../README.md)

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at your option.
