# Music Lyrics (Clean-Room Rust Rebuild) — Specification

**Heritage / Inspiration**: `Needle.dmg` (`Needle.app`, bundle ID `app.needle.mac`, v1.7 build 21) -> refactored and extended into focused **`Music Lyrics`** (`MusicLyrics.app`, `MusicLyrics-Rust.dmg`, bundle ID `app.musiclyrics.mac`, arm64 macOS 14.0+, `LSUIElement = true`).
**Implementation policy**: Clean-room specification and code (`#![forbid(unsafe_code)]` Rust core + native Swift/AppKit/Metal shell). Zero proprietary binaries, `.metal` shaders, audio files, or `.mp4`/`.glb` assets are copied from `Needle.dmg`.

---

## 1. Product Overview

**Music Lyrics** is a macOS menu-bar (`LSUIElement`) Lyrics and Neon Ring Ambient Light Glow companion designed around three synchronized presentation surfaces plus direct `ytm-rs` and YouTube lyrics resolution:

1. **Synced Lyrics Stage** (`Notch Island`, `Desktop Lyrics`, and `Lock Screen`)
2. **Direct `ytm-rs` & YouTube Lyrics Catching + LRCLIB Fallback**
3. **Neon Ring / Screen-Edge Ambient Light Glow** (`LiveShaders.metal` + `BeatAudioTap`)
4. **Lock Screen Presentation** (`SkyLight.framework` + interactive Settings Preview)

*(Unrelated Needle utilities — Timer, Weather, Calendar, Camera Mirror, Notes/Tasks, KeySounds, and System Volume/Brightness HUD — are omitted by design.)*

---

## 2. Subsystems & Features

### 2.1 Now Playing & YouTube / `ytm-rs` Catching
- **System-wide Now Playing (`MediaRemoteService` + `libneedle_mr_bridge.dylib`)**:
  - Clean-room Objective-C MediaRemote helper loaded by Apple-signed `/usr/bin/perl` (`DynaLoader`).
  - Identifies `io.github.grapedjuice.ytm-rs` (`is_ytm_rs`), YouTube in browsers (`is_youtube`, browser bundle IDs), Spotify, and Apple Music.
  - Extrapolates smooth real-time playback cursor between polls (`extrapolate_elapsed`).
  - Extracts color palettes from album/video artwork (`extract_palette_from_rgb`) for dynamic Neon Ring, backdrop, and Desktop Lyrics accents.
- **`ytm-rs` Local Cache Lyrics (`needle_core::ytm_rs`)**:
  - Parses `~/Library/Application Support/ytm-rs/app.ron` with a pure-Rust RON string-map parser supporting `\'`, `\u{...}`, `\xNN`, comments, and trailing commas.
  - Matches active `"session"` queue items against normalized title, artist (`- Topic` / YouTube suffixes stripped), and track duration to obtain `<videoId>`.
  - Loads rich lyrics from `lyrics/<videoId>.json` or gzip-compressed `lyrics_cache/<videoId>-*.json.gz` via `flate2`.
  - Preserves per-word/character spans (`parts` + background vocal `bg`), duet vocalists (`agent`: `v1` / `v2`), instrumental break markers, translations, and romanizations (`romanization` & `timed_roman`).
  - Schedules automatic cache re-checks (`2.2s` / `2.5s`) when playing in `ytm-rs` so freshly fetched tracks appear seamlessly without manual refresh, falling back to LRCLIB if unavailable.
- **LRCLIB Fallback & Title Cleanup (`needle_core::lyrics`, `normalize_track_query`)**:
  - Strips YouTube decorations (`(Official Music Video)`, `[Lyrics]`, `(4K Video)`, `- Topic`, etc.) before querying `https://lrclib.net/api/get` and `/api/search`.
  - Caches responses locally under `~/Library/Application Support/MusicLyricsRust/` and synthesizes word-level timing spans from LRC timestamps.

### 2.2 Lyrics Stage & Customization
- Rendered across **Notch Island (`Lyrics` tab)**, **Desktop Lyrics overlay**, and **Lock Screen card** via `SyncedLyricsStageView`:
  - **4 Lyrics Styles** (`Classic`, `Bold`, `Karaoke`, `NeonGlow`) with per-word rise animation (`lyricsWordRise`), blur unsung lines (`lyricsBlurUnsung`), translations (`lyricsShowTranslations`), romanizations (`lyricsShowRomanization`), alignment (`lyricsCentered`), adjustable font size (`lyricsFontSize`), click-to-seek (`MediaRemoteService.seek`), timing offset adjustment (`lyricsOffsetSecs`, `-5s..+5s`), and animated instrumental wait dots.
  - Optional `lyricsKeepScreenOn` keeps displays awake via `IOPMAssertionCreateWithName` (`kIOPMAssertionTypeNoDisplaySleep`) while actively showing lyrics.

### 2.3 Dedicated Desktop Lyrics Overlay (`DesktopLyricsController`)
- Independent borderless `NSPanel` with drag-to-reposition and corner-resize persisted across launches (`desktopX/Y/Width/Height`).
- **Layer Modes**:
  - `FloatingAboveWindows`: stays visible above app windows across Spaces.
  - `OnDesktopWallpaper`: sits cleanly on the desktop wallpaper layer behind regular windows.
- **4 Desktop Overlay Styles**: `AppleGlass`, `NeonStage`, `MinimalStroke`, and `SpinningVinylBadge`.
- Controls for opacity, click-through lock (`ignoresMouseEvents`), show-only-when-playing, and global menu-bar shortcut (`⌘⇧L`).

### 2.4 Notch Island (`NotchPanel` + `IslandState`)
- Non-activating floating panel anchored to the display's hardware/simulated notch (`Classic` or `Floating` shape, `Black` or `Glass` look, configurable scale and hover timing).
- 3 focused tabs: **`Player`** (artwork, playback & scrub controls, inline Neon Ring quick toggles), **`Lyrics`** (full synced stage + offset badge), and **`Glow`** (quick style/motion/ring controls & Desktop Lyrics toggle).

### 2.5 Neon Ring & Screen-Edge Ambient Light Glow (`LiveShaders.metal` + `BeatAudioTap`)
- **Audio Analysis**: macOS CoreAudio Process Tap (`AudioHardwareCreateProcessTap`) feeds PCM frames to Rust `BeatAnalyzer` (`bass`, `mid`, `treble`, and `beatStrength` envelopes).
- **Metal Rim Renderer (`BeatGlowWindowController` + `BeatGlowMetalView`)**:
  - Multi-display overlay panels (`glowAllDisplays`) running runtime-compiled `needle_glow_rim_fragment`.
  - **6 Glow Styles**: `NeonRing`, `EdgeAura`, `PulseBars`, `CornerBloom`, `PrismRim`, `CalmAmbient`.
  - **5 Motions**: `Reactive`, `Orbit`, `Wave`, `Breathe`, `Heartbeat`.
  - **Geometry & Tuning**: continuous thickness, brightness, screen inset (`glowRingInset`), corner radius (`glowCornerRadius`), core sharpness (`glowCoreSharpness`), notch-contour subtraction (`glowHugNotch`), calm-when-idle breathing (`glowCalmWhenIdle`), custom primary/secondary `ColorPicker` colors & curated neon presets (`Cyan/Violet`, `Cyber Pink/Gold`, `Emerald/Teal`, `Crimson/Amber`), or automatic artwork palette colors, plus active glow on the lock screen (`glowOnLock`) and shortcut `⌘⇧G`.

### 2.6 Lock Screen Card (`LockScreenController`)
- Listens for macOS `screenIsLocked` / `screenIsUnlocked` / screensaver notifications and presents via dynamically resolved `SkyLight.framework` (`SLSMainConnectionID`, `SLSSpaceCreate`, `SLSSpaceSetAbsoluteLevel`, `SLSSpaceAddWindowsAndRemoveFromSpaces`, `SLSShowSpaces`).
- Renders the Lock Screen media/lyrics card with synced lyrics toggle (`lockLyricsOpen`), glass style, card lift & size, spinning vinyl disc (`lockRecordDisc`), 10 procedural Metal backdrop scenes (`Aurora`, `Silk`, `Tide`, `InkBloom`, `Kaleidoscope`, `Marble`, `Rain`, `Snow`, `MoonSea`, `Meadow`), Neon Ring overlay on lock (`glowOnLock`), and an interactive **Lock Screen Preview** inside Settings.

---

## 3. Entitlements & Permissions

- `com.apple.security.automation.apple-events`: optional fallback AppleScript media control.
- `com.apple.security.device.audio-input` / Screen & System Audio Recording: CoreAudio Process Tap for audio-reactive Neon Ring beat visualization.
- No Accessibility, Camera, Calendar, or Location permissions are requested.
