# Music Lyrics Glossary

| Domain Term | Meaning | Rust (`needle_core`) | Swift (`MusicLyrics`) |
| --- | --- | --- | --- |
| Live Wallpaper | Custom hardware-decoded MP4/MOV/M4V video looping at desktop/lock wallpaper layer | `NeedleSettings` (`liveWallpaper*`), `WallpaperCrossfadePlan` | `LiveVideoWallpaperLayer`, `DesktopLyricsController` |
| Desktop Canvas | Full-screen wallpaper showcase during playback (`Turntable`, `Sleeve`, `Aura`, `Lyrics`, `Live`) | `DesktopStyle`, `DesktopLayerMode` | `FullDesktopWallpaperView`, `DesktopLyricsController` |
| Kinetic Lyrics | 18 smooth animated lyric styles with 5 backgrounds, `Scatter`/`Tilt`/`Pictures`, and live preview | `LyricsStyle`, `LyricsBackdropMode`, `LyricsTextColorMode` | `KineticLyricsStageView`, `KineticPhraseCanvas` |
| Lyrics FX / Emojis | Pure-Rust mood classification attaching emojis & floating sparkle elements per lyric line | `LyricMood`, `LyricLineFx`, `analyze_lyric_line_fx` | `FloatingAmbientElementsLayer`, `NeedleAppState.lineFxMap` |
| Ambient Light | Playback-only screen-edge / notch Neon Ring glow (`CalmFlow`, `Steady`, `Orbit`, `Wave`, `Breathe`, optional Beat Sync) | `BeatGlowStyle`, `GlowMotion`, `glowOnlyWhenPlaying`, `glowSyncToMusic` | `BeatGlowWindowController`, `BeatGlowMetalView`, `LiveShaders.metal` |
| `ytm-rs` Cache | Local `~/Library/Application Support/ytm-rs` queue + `lyrics/` + `lyrics_cache/*.json.gz` | `load_ytm_rs_lyrics_for_track`, `parse_ytm_rs_lyrics_json` | `LyricsService` |
| Notch Island | Notch-anchored mini-player & 3 tabs (`Player`/`Lyrics`/`Glow`) with drag-cover-to-Desktop | `IslandStateMachine`, `IslandMode`, `IslandPage` | `NotchPanel`, `IslandRootView`, `PlayerPageView` |
| Lock Screen | Full-screen kinetic lyrics + translucent `Liquid`/`Frosted`/`Dark` player card & Ambient Light | `LockGlass`, `LockClockFont`, `LiveSceneKind` | `LockScreenController`, `LockScreenCardSceneView` |
