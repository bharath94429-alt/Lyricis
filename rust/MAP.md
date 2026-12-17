# Music Lyrics Whole-App Map

Goal: Full-Desktop Wallpaper Lyrics (center-tunnel Fly-Through + radial star streaks), Custom Live Video Wallpaper with music fade, 18 kinetic styles + Rust emoji FX, `ytm-rs` cache catching, Lock Screen 3-state Cover Flow, Start-at-Login (`SMAppService`), and 4-color Playback-Only Neon Ring Ambient Light in `/Users/bharath/Documents/Private /YT #/Needle/`.

## Index
- Architecture & decisions: [DECISIONS.md](DECISIONS.md)
- Domain terms: [GLOSSARY.md](GLOSSARY.md)
- Engineering rules: [RULES.md](RULES.md)
- Behavioral specification: [../docs/SPEC.md](../docs/SPEC.md)
- Primary-source research: [research/macos-system-apis.md](research/macos-system-apis.md), [research/external-apis.md](research/external-apis.md)

## Modules

| Unit / Module | Owner Paths | State | Notes |
| --- | --- | --- | --- |
| `needle-core` (`types`, `geometry`, `state`, `settings`) | `rust/needle-core/src/` | done | `#![forbid(unsafe_code)]`, UniFFI `0.32.2`, 18 `LyricsStyle`, 5 `DesktopStyle`, Live Wallpaper & Eco FPS config |
| `needle-core` (`lyrics`, `lyrics_fx`, `ytm_rs`, `now_playing`, `audio_dsp`) | `rust/needle-core/src/` | done | Contextual emoji & mood enricher, crossfade & decoder-pause controller, `ytm-rs` RON/gzip parser |
| `needle-cli` (deterministic CLI harness) | `rust/needle-cli/src/` | done | `selftest` + `settings` commands |
| Metal Shaders (`LiveShaders.metal`, `LyricsShaders.metal`) | `macos/Resources/Shaders/` | done | 4-stop multi-color Neon Ring (`glowMultiColor`, `quaternaryColor`, notch hug) + Aura pinpoint stardust & radial warp streaks |
| Wallpaper, Kinetic Lyrics, Lock Screen & Settings UI | `macos/Sources/Visuals/`, `macos/Sources/Island/`, `macos/Sources/Settings/` | done | Center-tunnel Fly-Through (`glowHalo`, `motionBlur`), 3-state Lock Screen cover flow, `SMAppService` Start at Login, frosted full-control UI |
| Verification & `.app`/`.dmg` packaging | `scripts/run_tests.sh`, `build/` | done | Rust checks (`15/15` unit tests, `clippy -D warnings`), `xcodebuild` Release arm64, `MusicLyrics.app`, `MusicLyrics-Rust.dmg` |
