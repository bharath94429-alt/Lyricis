use crate::fonts::EMBEDDED_FONTS;
use needle_core::audio_dsp::{AudioLevels, BeatAnalyzer};
use needle_core::lyrics::{compute_lyric_frame, LyricPlaybackFrame, LyricsDocument};
use needle_core::lyrics_fx::{
    analyze_lyric_line_fx, build_fly_chunks, compute_wallpaper_crossfade, FlyWordChunk,
    LyricLineFx, WallpaperCrossfadePlan,
};
use needle_core::now_playing::{extract_palette_from_rgb, extrapolate_elapsed, TrackSnapshot};
use needle_core::settings::{default_settings, parse_settings_json, serialize_settings_json};
use needle_core::state::{IslandEvent, IslandStateSnapshot};
use needle_core::types::{ColorPalette, EmojiIntensity, NeedleSettings};
use needle_core::NeedleEngine;
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED,
};
use windows::Win32::Graphics::Gdi::AddFontMemResourceEx;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH,
};

#[derive(Clone)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub enum MediaCommand {
    PlayPause,
    Next,
    Previous,
    SeekSecs(f64),
}

pub struct AppState {
    pub settings: NeedleSettings,
    pub engine: NeedleEngine,
    pub island_state: IslandStateSnapshot,
    pub current_track: Option<TrackSnapshot>,
    pub live_elapsed_secs: f64,
    pub track_artwork: Option<RgbaImage>,
    pub custom_cover: Option<RgbaImage>,
    pub artwork: Option<RgbaImage>,
    pub artwork_version: u64,
    pub palette: ColorPalette,
    pub liked_tracks: HashSet<String>,

    pub lyrics_doc: Option<LyricsDocument>,
    pub line_fx_map: HashMap<usize, LyricLineFx>,
    pub fly_chunks: Vec<FlyWordChunk>,
    pub lyric_frame: LyricPlaybackFrame,
    pub lyrics_loading: bool,
    pub track_gen: u64,

    pub crossfade_plan: WallpaperCrossfadePlan,
    pub audio_levels: AudioLevels,
    pub analyzer: BeatAnalyzer,
    pub is_screen_locked: bool,
    pub previewing_lock_screen: bool,
    pub launch_at_login_status: String,
    pub shortcut_status: String,

    pub settings_window_open: bool,
    pub desktop_dirty: bool,
    pub control_dirty: bool,

    pub data_dir: PathBuf,
    settings_path: PathBuf,
    likes_path: PathBuf,
    pub last_track_key: String,
    pub transition_at: Instant,
    pub was_playing: bool,
    pub last_tick_at: Instant,
    pub star_travel: f32,
    pub rush_factor: f32,
    pub pending_media_cmds: Vec<MediaCommand>,
    keep_awake_active: bool,
}

pub type SharedState = Arc<Mutex<AppState>>;

impl AppState {
    pub fn new() -> SharedState {
        let app_data = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let data_dir = app_data.join("Lyricis");
        let _ = fs::create_dir_all(data_dir.join("LyricsCache"));
        let settings_path = data_dir.join("settings.json");
        let likes_path = data_dir.join("liked_tracks.json");

        let settings = fs::read_to_string(&settings_path)
            .ok()
            .and_then(|s| parse_settings_json(&s).ok())
            .unwrap_or_else(default_settings);

        let engine = NeedleEngine::new(settings.clone());
        let island_state = engine.island_snapshot();
        let palette = extract_palette_from_rgb(vec![]);
        let crossfade_plan = compute_wallpaper_crossfade(settings.clone(), false, false, 10.0);

        let liked_tracks: HashSet<String> = fs::read_to_string(&likes_path)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
            .map(|v| v.into_iter().collect())
            .unwrap_or_default();

        let startup_registered = is_run_key_registered();
        let mut st = Self {
            settings,
            engine,
            island_state,
            current_track: None,
            live_elapsed_secs: 0.0,
            track_artwork: None,
            custom_cover: None,
            artwork: None,
            artwork_version: 1,
            palette,
            liked_tracks,
            lyrics_doc: None,
            line_fx_map: HashMap::new(),
            fly_chunks: Vec::new(),
            lyric_frame: LyricPlaybackFrame {
                active_line_index: None,
                line_progress: 0.0,
                active_words: Vec::new(),
                is_instrumental_break: false,
            },
            lyrics_loading: false,
            track_gen: 1,
            crossfade_plan,
            audio_levels: AudioLevels {
                bass: 0.0,
                mid: 0.0,
                treble: 0.0,
                overall: 0.0,
                beat_strength: 0.0,
                beat_count: 0,
                is_silent: true,
            },
            analyzer: BeatAnalyzer::default(),
            is_screen_locked: false,
            previewing_lock_screen: false,
            launch_at_login_status: if startup_registered {
                "Enabled at Windows Startup".to_string()
            } else {
                "Off".to_string()
            },
            shortcut_status: String::new(),
            settings_window_open: false,
            desktop_dirty: true,
            control_dirty: true,
            data_dir,
            settings_path,
            likes_path,
            last_track_key: String::new(),
            transition_at: Instant::now() - std::time::Duration::from_secs(10),
            was_playing: false,
            last_tick_at: Instant::now(),
            star_travel: 0.0,
            rush_factor: 0.0,
            pending_media_cmds: Vec::new(),
            keep_awake_active: false,
        };
        st.settings.launch_at_login = startup_registered;
        st.reload_custom_cover_from_disk();
        st.update_keep_awake();
        Arc::new(Mutex::new(st))
    }

    pub fn save_settings(&mut self) {
        self.island_state = self.engine.update_settings(self.settings.clone());
        if let Ok(encoded) = serialize_settings_json(self.settings.clone()) {
            let _ = fs::write(&self.settings_path, encoded);
        }
        self.refresh_effective_artwork();
        self.rebuild_line_fx_cache();
        self.recompute_crossfade(false);
        self.update_keep_awake();
        self.desktop_dirty = true;
    }

    pub fn set_launch_at_login(&mut self, enabled: bool) {
        self.settings.launch_at_login = set_run_key_registered(enabled);
        self.launch_at_login_status = if self.settings.launch_at_login {
            "Enabled at Windows Startup".to_string()
        } else {
            "Off".to_string()
        };
        self.save_settings();
    }

    pub fn reload_custom_cover_from_disk(&mut self) {
        let p = self.settings.custom_cover_path.trim().to_string();
        if p.is_empty() || !Path::new(&p).exists() {
            self.custom_cover = None;
            self.refresh_effective_artwork();
            return;
        }
        self.custom_cover = fs::read(&p)
            .ok()
            .and_then(|bytes| decode_image_bytes(&bytes, 1024));
        self.refresh_effective_artwork();
    }

    pub fn refresh_effective_artwork(&mut self) {
        let wants_custom = self.settings.custom_cover_enabled && self.custom_cover.is_some();
        let use_custom = wants_custom
            && (!self.settings.custom_cover_only_when_missing || self.track_artwork.is_none());
        let chosen = if use_custom {
            self.custom_cover.clone()
        } else {
            self.track_artwork.clone()
        };
        self.artwork = chosen;
        self.artwork_version = self.artwork_version.wrapping_add(1);
        if let Some(ref img) = self.artwork {
            let samples = sample_16x16_rgb(img);
            self.palette = extract_palette_from_rgb(samples);
        } else {
            self.palette = extract_palette_from_rgb(vec![]);
        }
    }

    pub fn toggle_like_current(&mut self) {
        if let Some(ref t) = self.current_track {
            let key = t.track_key.clone();
            if key.is_empty() {
                return;
            }
            if !self.liked_tracks.remove(&key) {
                self.liked_tracks.insert(key);
            }
            let mut sorted: Vec<String> = self.liked_tracks.iter().cloned().collect();
            sorted.sort();
            if let Ok(json) = serde_json::to_string_pretty(&sorted) {
                let _ = fs::write(&self.likes_path, json);
            }
        }
    }

    pub fn reset_all_settings(&mut self) {
        let keep_vid = self.settings.live_wallpaper_path.clone();
        self.settings = default_settings();
        self.settings.live_wallpaper_path = keep_vid;
        self.custom_cover = None;
        self.refresh_effective_artwork();
        self.save_settings();
    }

    pub fn send_island_event(&mut self, ev: IslandEvent) {
        self.island_state = self.engine.apply_island_event(ev);
    }

    pub fn rebuild_line_fx_cache(&mut self) {
        let Some(ref doc) = self.lyrics_doc else {
            self.line_fx_map.clear();
            self.fly_chunks.clear();
            return;
        };
        if doc.lines.is_empty() {
            self.line_fx_map.clear();
            self.fly_chunks.clear();
            return;
        }
        let intensity = if self.settings.lyrics_emoji_mix {
            self.settings.lyrics_emoji_intensity
        } else {
            EmojiIntensity::Off
        };
        self.line_fx_map.clear();
        for (i, line) in doc.lines.iter().enumerate() {
            if !line.is_instrumental && !line.text.is_empty() {
                self.line_fx_map
                    .insert(i, analyze_lyric_line_fx(&line.text, intensity));
            }
        }
        self.fly_chunks = build_fly_chunks(doc, self.settings.lyrics_emoji_mix, intensity);
    }

    pub fn continuous_position_secs(&self) -> f64 {
        let Some(ref t) = self.current_track else {
            return 0.0;
        };
        let base = if t.is_playing {
            let now = unix_now_secs();
            extrapolate_elapsed(
                t.elapsed_secs,
                t.playback_rate,
                t.timestamp_unix_secs,
                now,
                t.duration_secs,
            )
        } else {
            self.live_elapsed_secs
        };
        (base + self.settings.lyrics_offset_secs).max(0.0)
    }

    pub fn recompute_crossfade(&mut self, reset_transition: bool) {
        if reset_transition {
            self.transition_at = Instant::now();
        }
        let is_playing = self
            .current_track
            .as_ref()
            .map(|t| t.is_playing)
            .unwrap_or(false);
        let has_lyrics = self
            .lyrics_doc
            .as_ref()
            .map(|d| !d.lines.is_empty())
            .unwrap_or(false);
        let elapsed = self.transition_at.elapsed().as_secs_f64();
        let next_plan =
            compute_wallpaper_crossfade(self.settings.clone(), is_playing, has_lyrics, elapsed);
        if next_plan != self.crossfade_plan {
            self.crossfade_plan = next_plan;
            self.desktop_dirty = true;
        }
    }

    pub fn on_tick(&mut self) {
        let now = Instant::now();
        let dt = now
            .duration_since(self.last_tick_at)
            .as_secs_f64()
            .clamp(0.004, 0.25);
        self.last_tick_at = now;

        let next_island = self
            .engine
            .apply_island_event(IslandEvent::Tick { dt_secs: dt });
        if next_island != self.island_state {
            self.island_state = next_island;
        }

        if self.transition_at.elapsed().as_secs_f64()
            <= self.settings.live_wallpaper_fade_secs + 0.2
        {
            self.recompute_crossfade(false);
        }

        if let Some(ref t) = self.current_track {
            if t.is_playing {
                let now_unix = unix_now_secs();
                self.live_elapsed_secs = extrapolate_elapsed(
                    t.elapsed_secs,
                    t.playback_rate,
                    t.timestamp_unix_secs,
                    now_unix,
                    t.duration_secs,
                );
                if let Some(ref doc) = self.lyrics_doc {
                    if doc.is_synced {
                        self.lyric_frame = compute_lyric_frame(
                            doc,
                            self.live_elapsed_secs + self.settings.lyrics_offset_secs,
                        );
                    }
                }
            }
        }

        if !self.audio_levels.is_silent {
            self.audio_levels = self.analyzer.decay((dt * 0.35) as f32);
        }

        let flow = self.settings.lyrics_star_flow_speed.max(0.0) as f32;
        if flow > 0.001 {
            self.star_travel += (dt as f32) * flow * (0.36 + self.rush_factor * 0.58);
        }
    }

    pub fn push_audio_samples(&mut self, samples: &[f32], sample_rate: f32) {
        self.audio_levels = self.analyzer.process_mono(samples, sample_rate);
    }

    pub fn update_keep_awake(&mut self) {
        let wants = self.settings.lyrics_keep_screen_on
            && (self.settings.desktop_lyrics_enabled || self.settings_window_open);
        if wants && !self.keep_awake_active {
            unsafe {
                let _ = SetThreadExecutionState(
                    ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED,
                );
            }
            self.keep_awake_active = true;
        } else if !wants && self.keep_awake_active {
            unsafe {
                let _ = SetThreadExecutionState(ES_CONTINUOUS);
            }
            self.keep_awake_active = false;
        }
    }
}

pub fn log_diag(msg: &str) {
    let app_data = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("LOCALAPPDATA"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = app_data.join("Lyricis");
    let _ = fs::create_dir_all(&dir);
    let log_path = dir.join("lyricis.log");
    if let Ok(meta) = fs::metadata(&log_path) {
        if meta.len() > 131_072 {
            let _ = fs::write(&log_path, b"");
        }
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&log_path) {
        let secs = unix_now_secs();
        let _ = writeln!(f, "[{secs:.3}] {msg}");
    }
}

pub fn unix_now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn register_embedded_fonts() {
    for font in EMBEDDED_FONTS {
        unsafe {
            let count: u32 = 0;
            let _ = AddFontMemResourceEx(
                font.bytes.as_ptr() as *const _,
                font.bytes.len() as u32,
                None,
                &count,
            );
        }
    }
    let _ = unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) };
}

pub fn decode_image_bytes(bytes: &[u8], max_dim: u32) -> Option<RgbaImage> {
    if bytes.is_empty() {
        return None;
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = factory.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = factory
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let mut src_w = 0u32;
        let mut src_h = 0u32;
        frame.GetSize(&mut src_w, &mut src_h).ok()?;
        if src_w == 0 || src_h == 0 {
            return None;
        }

        let (dst_w, dst_h) = if src_w > max_dim || src_h > max_dim {
            let ratio = (max_dim as f64 / src_w as f64).min(max_dim as f64 / src_h as f64);
            (
                ((src_w as f64 * ratio).round() as u32).max(1),
                ((src_h as f64 * ratio).round() as u32).max(1),
            )
        } else {
            (src_w, src_h)
        };

        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&frame, dst_w, dst_h, WICBitmapInterpolationModeFant)
            .ok()?;
        let conv = factory.CreateFormatConverter().ok()?;
        conv.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppRGBA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )
        .ok()?;

        let stride = dst_w * 4;
        let mut pixels = vec![0u8; (stride * dst_h) as usize];
        conv.CopyPixels(std::ptr::null(), stride, &mut pixels)
            .ok()?;
        Some(RgbaImage {
            width: dst_w,
            height: dst_h,
            pixels,
        })
    }
}

fn sample_16x16_rgb(img: &RgbaImage) -> Vec<u32> {
    let mut out = Vec::with_capacity(256);
    for gy in 0..16 {
        let sy = ((gy as u32 * img.height) / 16).min(img.height.saturating_sub(1));
        for gx in 0..16 {
            let sx = ((gx as u32 * img.width) / 16).min(img.width.saturating_sub(1));
            let idx = ((sy * img.width + sx) * 4) as usize;
            if idx + 3 < img.pixels.len() {
                let r = u32::from(img.pixels[idx]);
                let g = u32::from(img.pixels[idx + 1]);
                let b = u32::from(img.pixels[idx + 2]);
                out.push((r << 16) | (g << 8) | b);
            }
        }
    }
    out
}

pub fn pick_file_dialog(title: &str, filter_name: &str, filter_pattern: &str) -> Option<String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let t_h = HSTRING::from(title);
        let _ = dialog.SetTitle(&t_h);
        let _ = dialog.SetOptions(FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM);

        let f_name = HSTRING::from(filter_name);
        let f_pat = HSTRING::from(filter_pattern);
        let specs = [COMDLG_FILTERSPEC {
            pszName: PCWSTR(f_name.as_ptr()),
            pszSpec: PCWSTR(f_pat.as_ptr()),
        }];
        let _ = dialog.SetFileTypes(&specs);

        if dialog.Show(None).is_ok() {
            if let Ok(item) = dialog.GetResult() {
                if let Ok(p) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                    if let Ok(s) = p.to_string() {
                        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
                        return Some(s);
                    }
                    windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
                }
            }
        }
    }
    None
}

const RUN_KEY_PATH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE_NAME: &str = "Lyricis";

pub fn is_run_key_registered() -> bool {
    unsafe {
        let path = HSTRING::from(RUN_KEY_PATH);
        let val_name = HSTRING::from(RUN_VALUE_NAME);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &path, 0, KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let res = RegQueryValueExW(hkey, &val_name, None, None, None, None).is_ok();
        let _ = RegCloseKey(hkey);
        res
    }
}

pub fn set_run_key_registered(enable: bool) -> bool {
    unsafe {
        let path = HSTRING::from(RUN_KEY_PATH);
        let val_name = HSTRING::from(RUN_VALUE_NAME);
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &path,
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .is_err()
        {
            return is_run_key_registered();
        }
        if enable {
            if let Ok(exe) = std::env::current_exe() {
                let cmd = format!("\"{}\" --minimized", exe.display());
                let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                let _ = RegSetValueExW(hkey, &val_name, 0, REG_SZ, Some(bytes));
                let _ = wide.len();
            }
        } else {
            let _ = RegDeleteValueW(hkey, &val_name);
        }
        let _ = RegCloseKey(hkey);
    }
    is_run_key_registered()
}

pub fn ytm_rs_support_dir() -> PathBuf {
    let candidates = [
        std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("io.github.grapedjuice.ytm-rs")),
        std::env::var_os("LOCALAPPDATA")
            .map(|p| PathBuf::from(p).join("io.github.grapedjuice.ytm-rs")),
        std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("ytm-rs")),
        std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("ytm-rs")),
    ];
    for c in candidates.iter().flatten() {
        if c.exists() {
            return c.clone();
        }
    }
    candidates
        .into_iter()
        .flatten()
        .next()
        .unwrap_or_else(|| PathBuf::from("io.github.grapedjuice.ytm-rs"))
}

pub fn create_desktop_shortcut_for_exe() -> String {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Ok(exe) = std::env::current_exe() else {
        return "Could not determine executable path.".to_string();
    };
    let Some(user_profile) = std::env::var_os("USERPROFILE") else {
        return "Could not locate Desktop folder.".to_string();
    };
    let lnk_path = PathBuf::from(&user_profile)
        .join("Desktop")
        .join("Lyricis.lnk");
    let start_menu = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&user_profile))
        .join("Microsoft\\Windows\\Start Menu\\Programs\\Lyricis.lnk");
    let exe_esc = exe.display().to_string().replace('\'', "''");
    let wd_esc = exe
        .parent()
        .map(|p| p.display().to_string().replace('\'', "''"))
        .unwrap_or_default();
    let lnk_esc = lnk_path.display().to_string().replace('\'', "''");
    let sm_esc = start_menu.display().to_string().replace('\'', "''");
    let script = format!(
        "$ws=New-Object -ComObject WScript.Shell; foreach($p in @('{}','{}')){{ $s=$ws.CreateShortcut($p); $s.TargetPath='{}'; $s.WorkingDirectory='{}'; $s.IconLocation='{},0'; $s.Save() }}",
        lnk_esc, sm_esc, exe_esc, wd_esc, exe_esc
    );
    match std::process::Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
    {
        Ok(st) if st.success() => "Created Desktop & Start Menu shortcuts".to_string(),
        _ => "Right-click Lyricis on the Taskbar and select 'Pin to taskbar'.".to_string(),
    }
}
