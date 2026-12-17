# Architectural Decision Records — Music Lyrics (Rust Rebuild)

## ADR-001: Hybrid Rust Core + Thin Swift/AppKit/Metal UI Shell
Status: accepted (2026-12-16)
Context: Providing glitch-free notch geometry, `ytm-rs` RON/gzip cache parsing, LRCLIB parsing, word timing interpolation, audio DSP beat detection, and persistent settings benefits from deterministic memory-safe logic, while macOS overlays (`NSPanel`, desktop-wallpaper window levels, `MTKView`, CoreAudio Process Tap, and `SkyLight`) require native macOS APIs.
Decision: Implement all platform-independent state machines, geometry calculations (`compute_island_layout`, `compute_desktop_lyrics_rect`), protocol/cache parsers (MediaRemote JSON, `ytm-rs` RON/JSON/gzip, LRCLIB), 3-band beat detection (`audio_dsp`), and settings serialization in pure Rust (`rust/needle-core`, `#![forbid(unsafe_code)]`) exposed via UniFFI (`0.32.2`), paired with a thin Swift/AppKit/SwiftUI/Metal shell (`macos/`).
Consequences: Core parsing, geometry, and DSP are fast, deterministic, and unit-tested with `cargo test` and `clippy -D warnings`.

## ADR-002: Clean-Room Reconstruction & Newly Authored Assets
Status: accepted (2026-12-16)
Context: `Needle.dmg` contains closed-source binaries, compiled shaders, `.mp4` videos, `.glb` scenes, and `.caf` sounds.
Decision: Derive only architectural behavior and capability contracts in `docs/SPEC.md`. Write all Rust, Swift, Objective-C bridge, Metal shaders (`LiveShaders.metal`, `LyricsShaders.metal`), and generated `.icns` icon artwork from scratch without copying proprietary assets or decompiled code.
Consequences: 100% clean-room repository safe to build, inspect, and extend.

## ADR-003: Focused Scope — Lyrics + Neon Ring Glow + ytm-rs
Status: accepted (2026-12-16)
Context: Following the initial Needle feature port, the product direction narrowed specifically to `Music Lyrics` (`app.musiclyrics.mac`): Notch Lyrics, Desktop Lyrics (floating & wallpaper levels), Lock Screen Lyrics, and full Neon Ring / screen-edge Ambient Light Glow, with direct lyrics catching from `ytm-rs` and YouTube browsers while dropping unrelated utilities (Timer, Weather, Calendar, Camera Mirror, Notes/Tasks, KeySounds, and System Volume/Brightness HUD).
Decision: Prune non-lyrics/non-glow modules from `needle-core`, `needle-cli`, and `macos/`, keep and deepen `LyricsService` + `ytm_rs` + `DesktopLyricsController` + `BeatGlowWindowController` + `LockScreenController`, and rename the app bundle to `Music Lyrics.app` / `MusicLyrics-Rust.dmg`.
Consequences: Cleaner codebase, focused 3-tab Notch Island (`Player`, `Lyrics`, `Glow`), and dedicated settings for Lyrics, `ytm-rs`, Desktop Lyrics, Neon Ring Glow, and Lock Screen.

## ADR-004: Apple-Signed Perl Host for Clean-Room MediaRemote Bridge
Status: accepted (2026-12-16)
Context: On macOS 15.4+ and macOS 27.2.1, calling `MRMediaRemoteGetNowPlayingInfo` directly from an ad-hoc signed executable returns `nil`, whereas Apple-signed `/usr/bin/perl` via `DynaLoader` successfully loads `MediaRemote.framework` and reports live Now Playing info from `io.github.grapedjuice.ytm-rs`, browsers, Spotify, and Apple Music.
Decision: Host the clean-room Objective-C bridge (`macos/bridge/needle_mr_bridge.m`, compiled as `libneedle_mr_bridge.dylib`) in `/usr/bin/perl` and parse its JSON snapshot inside `needle-core::now_playing`.
Consequences: System-wide Now Playing works out of the box without private Apple entitlements.

## ADR-005: Native `ytm-rs` Local Cache Integration + RON String Parser
Status: accepted (2026-12-16)
Context: `ytm-rs` stores active queue session JSON inside `~/Library/Application Support/ytm-rs/app.ron` using Rust Object Notation (RON) string escapes (`\'`, `\u{...}`), and stores fetched rich/word-synced/translated lyrics under `lyrics/<videoId>.json` and `lyrics_cache/<videoId>-*.json.gz`. Real `app.ron` fails strict `serde_json` due to `\'` and `\u{...}` escapes.
Decision: Implement a safe pure-Rust RON top-level string-map parser inside `needle-core::ytm_rs` supporting `\'`, `\u{...}`, `\xNN`, comments, and trailing commas, match tracks by normalized title/artist/duration from `"session"`, decompress gzip caches via `flate2`, rank sources by word-sync richness, and fall back to LRCLIB + `2.2s`/`2.5s` delayed `ytm-rs` cache retries for newly fetched tracks.
Consequences: Word-synced, duet, romanized, and translated `ytm-rs` lyrics load offline and instantaneously alongside live LRCLIB fallback.

## ADR-006: Runtime Metal Shader Compilation & Notch-Contour Rim Geometry
Status: accepted (2026-12-16)
Context: Xcode builds without an installed standalone `metal` toolchain fail to precompile `.metal` sources into `default.metallib`. Meanwhile, rich Neon Ring customization needs smooth SDF border/notch contouring (`glowInset`, `glowCornerRadius`, `glowCoreSharpness`, notch union) across one or all displays.
Decision: Bundle `LiveShaders.metal` and `LyricsShaders.metal` as app resources and compile them at runtime with `MTLDevice.makeLibrary(source:options:)`, parameterized by synchronized `LiveUniforms` / `MetalLiveUniforms` buffers driving 6 rim styles, 5 motions, notch subtraction, and 10 Lock Screen scenes.
Consequences: Reliable builds on Xcode 27 / macOS 27.2.1 with zero toolchain workarounds and responsive 60fps Metal rendering.

## ADR-007: Dynamic SkyLight Lock Screen Presentation with Live Preview
Status: accepted (2026-12-16)
Context: Standard `NSWindow` instances cannot appear above macOS's lock screen.
Decision: Dynamically resolve `SkyLight.framework` symbols (`SLSMainConnectionID`, `SLSSpaceCreate`, `SLSSpaceSetAbsoluteLevel`, `SLSSpaceAddWindowsAndRemoveFromSpaces`, `SLSShowSpaces`) in `LockScreenController.swift` to render the Lock Screen music/lyrics card and Neon Ring glow on lock, paired with a live interactive Settings Preview window for testing anytime.
Consequences: Safe fallback if `SkyLight` access changes across OS updates, while keeping full lock-screen & preview fidelity.
