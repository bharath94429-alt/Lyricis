# Lyricis (Windows & macOS · Pure-Rust Core)

**Lyricis** (Windows) & **Music Lyrics** (macOS) bring full-desktop kinetic synced lyrics, **Live Video Wallpaper** with automatic music-fade/pause, a **Top Dynamic Island**, **4-Color Ambient Rim Light**, and **Lock Screen** visuals — all powered by a shared safe Rust engine (`needle-core`, `#![forbid(unsafe_code)]`).

- **Downloads (Windows & macOS):** [Latest Releases (`v1.7.0`)](https://github.com/bharath94429-alt/Lyricis/releases)
  - Windows Installer: `Lyricis-Windows-Setup.exe`
  - Windows Standalone: `Lyricis.exe` / `Lyricis-Windows-Portable.zip` (static CRT, zero external DLLs)
  - macOS Universal/arm64 DMG: `MusicLyrics-Rust.dmg`

## Highlights & Features

- **Full-Desktop Wallpaper Lyrics & Live Video Crossfade (`Desktop` & `WorkerW` / `CGDesktopWindowLevel`)**
  - Run any `.mp4` / `.mov` / `.m4v` / `.mkv` video silently as hardware-decoded Live Wallpaper (`Media Foundation` on Windows, `AVQueuePlayer` / VideoToolbox on macOS).
  - Automatically fades and pauses video playback while music plays to save CPU/RAM, crossfading smoothly into desktop lyrics (`Turntable`, `Sleeve`, `Aura`, `Lyrics`, or `Live` GPU shader scene; below or above desktop icons).
- **19 Smooth Kinetic Lyrics Presets (`Fly Camera`, `Fly-Through` & Optical Motion Blur)**
  - Continuous-motion GPU word stages with **Interleaved Gradient Noise (IGN)** directional optical motion blur, tunable **Shutter Exposure Trail**, **Sweeplight** diagonal glow wipe, **Bloom Halo**, warp star trails, translucent glass **Cover Background** mode with custom picture override (`Choose Pic...`), and 5 interlude visuals (`🌸` Cherry Blossom, Butterfly, Blooming Flower, Music Notes).
  - Includes contextual emoji mixing, expressive bundled script/display fonts (with Tamil `Latha` / Unicode support), translations, romanizations, and per-axis X/Y placement sliders.
- **Direct `ytm-rs`, YouTube & System Media Catching**
  - Shared `needle-core` parser supports `ytm-rs` (`app.ron` sessions, `lyrics/*.json`, `lyrics_cache/*.json.gz` word-synced & translated/romanized lyrics), Windows **SMTC** (`GlobalSystemMediaTransportControlsSessionManager`), macOS `MediaRemote` bridge, YouTube browser metadata cleanup, and LRCLIB + iTunes artwork waterfall.
- **4-Color Ambient Rim Light & Notch Contour**
  - Multi-monitor screen-edge neon glow (`Glow`, `Soft Rim`, `Edge Aura`, `Pulse Bars`, `Corner Bloom`, `Prism Rim`, `Calm Ambient`) with 7 smooth motions, album-extracted 4-tone spectrum or 8 custom multi-color presets, optional audio beat reactivity (WASAPI loopback / CoreAudio tap), and fine-tunable top notch cutout hug.
- **Top Dynamic Island & Lock Screen Player**
  - Apple-styled concave-ear `NotchShape` capsule (`Music`, `Lyrics`, `Neon Ring` pages, scrub bar, `-5s`/`+5s` YouTube seek, album drag-to-desktop) + Lock Screen preview and session sounds (`LockGlass`: `Liquid`, `Frosted`, `Dark`).

## Architecture

| Component | Target | Key Stack |
|---|---|---|
| `rust/needle-core` | Shared cross-platform engine | Pure Rust (`#![forbid(unsafe_code)]`), LRC/word sync, `ytm-rs` parser, animations, settings, DSP |
| `rust/needle-win` | Windows 10/11 (`Lyricis.exe`) | Rust, Direct3D 11 + DirectComposition HLSL shaders, Direct2D/DirectWrite, SMTC, WASAPI, Media Foundation, Win32 Acrylic + `egui` Control Panel, NSIS |
| `macos/` | macOS 14+ (`Music Lyrics.app`) | SwiftUI + AppKit + Metal (`LiveShaders.metal`, `LyricsShaders.metal`) + UniFFI (`0.32.2`) bindings |

## Building from Source

### Windows (`Lyricis.exe` + NSIS Installer, cross-compiled on macOS via `cargo-xwin`)

Requires `llvm` (`llvm-rc`, `llvm-readobj`), `lld`, `makensis`, `zip`, `cargo-xwin`, and Rust target `x86_64-pc-windows-msvc`:

```sh
./scripts/build_windows.sh
```

Outputs in `build/windows/`:
- `build/windows/Lyricis.exe`
- `build/windows/Lyricis-Windows-Portable.zip`
- `build/windows/Lyricis-Windows-Setup.exe`

### macOS + Full Rust Verification Suite

```sh
./scripts/run_tests.sh
```

Runs `cargo fmt --check`, workspace `cargo clippy --all-targets -- -D warnings`, workspace `cargo test`, `needle-cli selftest`, and `./scripts/build_app.sh` -> `build/MusicLyrics.app` and `build/MusicLyrics-Rust.dmg`.

## Windows Global Shortcuts

- `Ctrl + Shift + L` — Toggle Desktop Lyrics canvas
- `Ctrl + Shift + G` — Toggle Multi-Monitor Ambient Light glow
