# Needle Engineering Rules

1. `#![forbid(unsafe_code)]` must hold across `rust/needle-core` and `rust/needle-cli` (no unsafe Rust; OS FFI stays strictly in UniFFI-generated glue and Swift/ObjC system shims).
2. Clean-room boundary: zero copied binaries, shaders, `.glb` models, `.mp4` videos, or `.caf` samples from `Needle.dmg`.
3. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` must all pass cleanly on every milestone.
4. No silent panics in runtime parsers (`now_playing`, `timer`, `weather`, `lyrics`, `settings`): malformed external JSON or missing fields must return structured defaults or typed errors (`NeedleError`), never `unwrap()` on untrusted input.
5. All macOS private frameworks (`SkyLight`, `DisplayServices`, `MediaRemote` in helper dylib) must be resolved dynamically via `dlopen`/`dlsym` with explicit fallback paths so OS updates never crash the app at launch.
6. Permissions (Accessibility, Camera, Location, Calendar, Screen/Audio Capture) must never be forced at startup without user context; every feature degrades gracefully when denied.
