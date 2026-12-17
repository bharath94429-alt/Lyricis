use serde::{Deserialize, Serialize};

/// Pages available inside the expanded Notch Island.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum IslandPage {
    Player,
    Lyrics,
    Glow,
}

/// Visual states of the Notch Island.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum IslandMode {
    Closed,
    Peek,
    Expanded,
}

/// Island surface material style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum IslandLook {
    Black,
    Glass,
}

/// Island attachment shape relative to the screen top edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum IslandShapeChoice {
    Classic,
    Floating,
}

/// Full-desktop wallpaper stage presentation modes (matching Needle's Desktop modes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum DesktopStyle {
    Turntable,
    Sleeve,
    Aura,
    Lyrics,
    Live,
}

/// Desktop canvas window stacking relative to Finder desktop icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum DesktopLayerMode {
    BelowDesktopIcons,
    AboveDesktopIcons,
}

/// 18 kinetic visual typography presets (13 Needle classics + 5 expressive Music Lyrics styles).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum LyricsStyle {
    Lines,
    BigWords,
    Lens,
    Stars,
    Terminal,
    Chrome,
    FlyThrough,
    Tunnel,
    Spiral,
    Globe,
    Zoom,
    Waveform,
    Collage,
    EmojiPop,
    NeonPulse,
    StageSpotlight,
    VinylPoetry,
    PrismFloat,
    FlyCamera,
}

/// Arrival choreography mode for the `FlyCamera` lyrics style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FlyCameraArrivalMode {
    RandomSidesToCenter,
    ZDepthTunnel,
    WideRandomWings,
}

/// Background renderer behind kinetic lyrics (Desktop Wallpaper, Lock Screen, Settings Preview).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum LyricsBackdropMode {
    Black,
    White,
    Cover,
    Aura,
    Live,
}

/// Lyric foreground text color mode (`FromAlbum` or 10 curated solid swatches).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum LyricsTextColorMode {
    FromAlbum,
    White,
    Black,
    Sand,
    Amber,
    Coral,
    Pink,
    Lavender,
    Sky,
    Teal,
    Mint,
}

/// Expressive font preset for Desktop, Lock Screen & Notch Lyrics.
/// `RandomMix` cycles deterministically per word across all curated display/script fonts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum LyricsFontPreset {
    RandomMix,
    Amsterdam,
    BeautifulPeople,
    BeautyMountains,
    BiteChocolate,
    BlackberryJam,
    BorderWall,
    DontClickMe,
    SignPainter,
    SnellRoundhand,
    Zapfino,
    DidotBold,
    MarkerFelt,
    Phosphate,
    SystemRounded,
}

/// Animated nature/music visual displayed during instrumental breaks or tracks without lyrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum InterludeVisualMode {
    CherryBlossom,
    ButterflyFlower,
    Butterfly,
    BloomingFlower,
    ClassicNotes,
}

/// Density of contextual emoji & animated floating elements woven into lyrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum EmojiIntensity {
    Off,
    Subtle,
    Balanced,
    Lively,
}

/// Lock screen card material style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum LockGlass {
    Liquid,
    Frosted,
    Dark,
}

/// Lock screen clock typography preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum LockClockFont {
    Breeze,
    Crown,
    Fall,
    Flow,
    Fog,
    Gust,
    Petal,
}

/// Clean-room procedural Metal shader scenes for Lock Screen & Lyrics Live backdrops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum LiveSceneKind {
    Aurora,
    Silk,
    Tide,
    InkBloom,
    Kaleidoscope,
    Marble,
    Meadow,
    MoonSea,
    Rain,
    Snow,
}

/// Screen-edge / Neon Ring ambient glow style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum BeatGlowStyle {
    NeonRing,
    SoftRim,
    EdgeAura,
    PulseBars,
    CornerBloom,
    PrismRim,
    CalmAmbient,
}

/// Motion envelope applied to screen-edge ambient light.
/// Smooth ambient modes (`CalmFlow`, `Steady`, `Orbit`, `Breathe`, `Wave`) require zero audio capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum GlowMotion {
    CalmFlow,
    Steady,
    Orbit,
    Wave,
    Breathe,
    Heartbeat,
    Reactive,
}

/// RGB triple with normalized `[0.0, 1.0]` channels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct RgbColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

/// Four-stop palette extracted from album artwork or chosen by user settings.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ColorPalette {
    pub primary: RgbColor,
    pub secondary: RgbColor,
    pub accent: RgbColor,
    pub quaternary: RgbColor,
}

/// Complete persistent configuration for Music Lyrics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default, rename_all = "camelCase")]
pub struct NeedleSettings {
    // Notch Island
    pub island_enabled: bool,
    pub island_look: IslandLook,
    pub island_shape: IslandShapeChoice,
    pub float_gap: f64,
    pub glass_tint: f64,
    pub island_scale: f64,
    pub island_on_top: bool,
    pub island_on_main: bool,
    pub simulate_notch: bool,
    pub expand_on_hover: bool,
    pub hover_speed: f64,
    pub like_button: bool,
    pub browser_videos: bool,

    // Full-Desktop Wallpaper Canvas & Custom Video Live Wallpaper
    pub desktop_lyrics_enabled: bool,
    pub desktop_style: DesktopStyle,
    pub desktop_layer_mode: DesktopLayerMode,
    pub desktop_album_on_desktop: bool,
    pub desktop_opacity: f64,
    pub live_wallpaper_enabled: bool,
    pub live_wallpaper_path: String,
    pub live_wallpaper_fade_secs: f64,
    pub live_wallpaper_loop_speed: f64,
    pub live_wallpaper_pause_on_music: bool,
    pub live_wallpaper_only_fade_with_lyrics: bool,
    pub live_wallpaper_on_lock: bool,

    // Kinetic Synced Lyrics, Emoji Mix & ytm-rs
    pub lyrics_style: LyricsStyle,
    pub lyrics_backdrop: LyricsBackdropMode,
    pub lyrics_text_color: LyricsTextColorMode,
    pub lyrics_font: LyricsFontPreset,
    pub lyrics_interlude_visual: InterludeVisualMode,
    pub fly_camera_arrival: FlyCameraArrivalMode,
    pub fly_camera_behind_lift: f64,
    pub fly_camera_behind_opacity: f64,
    pub fly_camera_behind_blur: f64,
    pub fly_camera_pass_zoom: f64,
    pub lyrics_scatter: f64,
    pub lyrics_tilt: f64,
    pub lyrics_pos_x: f64,
    pub lyrics_pos_y: f64,
    pub lyrics_spread_x: f64,
    pub lyrics_spread_y: f64,
    pub lyrics_pictures: bool,
    pub lyrics_open_when_locked: bool,
    pub lyrics_on_desktop: bool,
    pub lyrics_emoji_mix: bool,
    pub lyrics_emoji_intensity: EmojiIntensity,
    pub lyrics_floating_elements: bool,
    pub lyrics_word_rise: bool,
    pub lyrics_blur_unsung: bool,
    pub lyrics_show_translations: bool,
    pub lyrics_show_romanization: bool,
    pub lyrics_font_size: f64,
    pub lyrics_glow_halo: f64,
    pub lyrics_motion_blur: f64,
    pub lyrics_shutter_angle: f64,
    pub lyrics_sweep_enabled: bool,
    pub lyrics_sweep_intensity: f64,
    pub lyrics_star_streaks: f64,
    pub lyrics_star_flow_speed: f64,
    pub lyrics_star_density: f64,
    pub lyrics_bokeh_count: u32,
    pub lyrics_third_word_chance: u32,
    pub lyrics_translation_size: f64,
    pub lyrics_bounce_enabled: bool,
    pub lyrics_bounce_amount: f64,
    pub lyrics_centered: bool,
    pub lyrics_offset_secs: f64,
    pub lyrics_keep_screen_on: bool,
    pub ytm_rs_integration: bool,

    // Lock Screen & Live Shaders
    pub lock_screen: bool,
    pub lock_lyrics_open: bool,
    pub lock_glass: LockGlass,
    pub lock_clock_font: LockClockFont,
    pub lock_player_lift: f64,
    pub lock_player_size: f64,
    pub lock_motion_covers: bool,
    pub lock_record_disc: bool,
    pub lock_sounds: bool,
    pub unlock_sound: bool,
    pub live_scene: LiveSceneKind,
    pub live_speed: f64,
    pub live_reaction: f64,

    // Playback-Only Ambient Light (Neon Ring)
    pub beat_glow: bool,
    pub glow_only_when_playing: bool,
    pub glow_sync_to_music: bool,
    pub beat_glow_style: BeatGlowStyle,
    pub glow_motion: GlowMotion,
    pub glow_thickness: f64,
    pub glow_soft_reach: f64,
    pub glow_brightness: f64,
    pub glow_ring_inset: f64,
    pub glow_corner_radius: f64,
    pub glow_core_sharpness: f64,
    pub glow_hug_notch: bool,
    pub glow_notch_width_offset: f64,
    pub glow_notch_height_offset: f64,
    pub glow_all_displays: bool,
    pub glow_calm_when_idle: bool,
    pub glow_on_lock: bool,
    pub glow_own_colors: bool,
    pub glow_multi_color: bool,
    pub glow_first_rgb: u32,
    pub glow_second_rgb: u32,
    pub glow_third_rgb: u32,
    pub glow_fourth_rgb: u32,

    // Custom Album Picture Replacement & Cover Glass Shader Tuning
    pub custom_cover_enabled: bool,
    pub custom_cover_path: String,
    pub custom_cover_only_when_missing: bool,
    pub cover_bg_blur: f64,
    pub cover_bg_brightness: f64,
    pub cover_bg_vignette: f64,
    pub cover_bg_refraction: f64,

    // Dock, Window, Startup Launch at Login & Efficiency
    pub show_in_dock: bool,
    pub show_menu_bar_icon: bool,
    pub open_settings_on_launch: bool,
    pub launch_at_login: bool,
    pub asked_launch_at_login: bool,
    pub eco_fps: u32,
}

impl Default for NeedleSettings {
    fn default() -> Self {
        Self {
            island_enabled: true,
            island_look: IslandLook::Black,
            island_shape: IslandShapeChoice::Classic,
            float_gap: 10.0,
            glass_tint: 0.45,
            island_scale: 1.0,
            island_on_top: true,
            island_on_main: true,
            simulate_notch: true,
            expand_on_hover: true,
            hover_speed: 0.35,
            like_button: true,
            browser_videos: true,

            desktop_lyrics_enabled: true,
            desktop_style: DesktopStyle::Lyrics,
            desktop_layer_mode: DesktopLayerMode::AboveDesktopIcons,
            desktop_album_on_desktop: true,
            desktop_opacity: 1.0,
            live_wallpaper_enabled: true,
            live_wallpaper_path: String::new(),
            live_wallpaper_fade_secs: 0.80,
            live_wallpaper_loop_speed: 1.0,
            live_wallpaper_pause_on_music: true,
            live_wallpaper_only_fade_with_lyrics: false,
            live_wallpaper_on_lock: true,

            lyrics_style: LyricsStyle::FlyCamera,
            lyrics_backdrop: LyricsBackdropMode::Aura,
            lyrics_text_color: LyricsTextColorMode::FromAlbum,
            lyrics_font: LyricsFontPreset::RandomMix,
            lyrics_interlude_visual: InterludeVisualMode::CherryBlossom,
            fly_camera_arrival: FlyCameraArrivalMode::RandomSidesToCenter,
            fly_camera_behind_lift: 0.24,
            fly_camera_behind_opacity: 0.50,
            fly_camera_behind_blur: 0.75,
            fly_camera_pass_zoom: 1.25,
            lyrics_scatter: 0.58,
            lyrics_tilt: 0.40,
            lyrics_pos_x: 0.0,
            lyrics_pos_y: 0.0,
            lyrics_spread_x: 0.72,
            lyrics_spread_y: 0.62,
            lyrics_pictures: true,
            lyrics_open_when_locked: true,
            lyrics_on_desktop: true,
            lyrics_emoji_mix: true,
            lyrics_emoji_intensity: EmojiIntensity::Balanced,
            lyrics_floating_elements: true,
            lyrics_word_rise: true,
            lyrics_blur_unsung: true,
            lyrics_show_translations: true,
            lyrics_show_romanization: true,
            lyrics_font_size: 42.0,
            lyrics_glow_halo: 0.85,
            lyrics_motion_blur: 1.05,
            lyrics_shutter_angle: 0.72,
            lyrics_sweep_enabled: true,
            lyrics_sweep_intensity: 0.95,
            lyrics_star_streaks: 0.78,
            lyrics_star_flow_speed: 1.0,
            lyrics_star_density: 0.72,
            lyrics_bokeh_count: 8,
            lyrics_third_word_chance: 40,
            lyrics_translation_size: 1.0,
            lyrics_bounce_enabled: true,
            lyrics_bounce_amount: 0.65,
            lyrics_centered: true,
            lyrics_offset_secs: 0.0,
            lyrics_keep_screen_on: false,
            ytm_rs_integration: true,

            lock_screen: true,
            lock_lyrics_open: true,
            lock_glass: LockGlass::Liquid,
            lock_clock_font: LockClockFont::Breeze,
            lock_player_lift: 0.25,
            lock_player_size: 1.0,
            lock_motion_covers: true,
            lock_record_disc: false,
            lock_sounds: true,
            unlock_sound: false,
            live_scene: LiveSceneKind::Aurora,
            live_speed: 1.0,
            live_reaction: 0.65,

            beat_glow: true,
            glow_only_when_playing: true,
            glow_sync_to_music: false,
            beat_glow_style: BeatGlowStyle::NeonRing,
            glow_motion: GlowMotion::CalmFlow,
            glow_thickness: 22.0,
            glow_soft_reach: 0.68,
            glow_brightness: 0.92,
            glow_ring_inset: 0.0,
            glow_corner_radius: 26.0,
            glow_core_sharpness: 0.42,
            glow_hug_notch: true,
            glow_notch_width_offset: 0.0,
            glow_notch_height_offset: 0.0,
            glow_all_displays: true,
            glow_calm_when_idle: false,
            glow_on_lock: true,
            glow_own_colors: false,
            glow_multi_color: true,
            glow_first_rgb: 0xFF3E9D,
            glow_second_rgb: 0x3FE0FF,
            glow_third_rgb: 0xFFD166,
            glow_fourth_rgb: 0xA855F7,

            custom_cover_enabled: false,
            custom_cover_path: String::new(),
            custom_cover_only_when_missing: false,
            cover_bg_blur: 0.32,
            cover_bg_brightness: 0.84,
            cover_bg_vignette: 0.30,
            cover_bg_refraction: 0.35,

            show_in_dock: true,
            show_menu_bar_icon: true,
            open_settings_on_launch: true,
            launch_at_login: false,
            asked_launch_at_login: false,
            eco_fps: 60,
        }
    }
}
