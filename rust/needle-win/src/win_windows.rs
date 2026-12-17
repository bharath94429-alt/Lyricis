use crate::apple_ui::{
    apple_icon_circle_btn, apple_pill_button, apply_apple_theme, draw_icon, draw_mini_waveform,
    draw_notch_capsule_shape, font_regular, font_semibold, VectorIcon, APPLE_PINK,
};
use crate::gfx_d3d11::{
    glow_motion_index, glow_style_index, palette_floats, CompWindowSurface, D3dContext,
    EguiRendererDx11, LiveUniforms,
};
use crate::lyrics_stage::{configure_egui_fonts, LyricsStageRenderer};
use crate::shared::{compute_simulated_notch_metrics, MonitorMetrics};
use crate::win_state::{MediaCommand, SharedState};
use needle_core::geometry::{compute_island_layout, DisplayGeometryInput};
use needle_core::lyrics::compute_lyric_frame;
use needle_core::types::{
    DesktopLayerMode, IslandLook, IslandMode, IslandPage, LockClockFont, LockGlass,
};
use std::time::Instant;
use windows::core::HSTRING;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows::Win32::UI::Controls::MARGINS;

const MONITORINFOF_PRIMARY: u32 = 1;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, EnumWindows, FindWindowExW, FindWindowW, GetWindowLongPtrW,
    SendMessageTimeoutW, SetParent, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE,
    HWND_BOTTOM, HWND_TOPMOST, SMTO_NORMAL, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE,
    SW_SHOWNOACTIVATE, WINDOW_EX_STYLE, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

pub fn enumerate_monitors() -> Vec<MonitorMetrics> {
    let mut out: Vec<MonitorMetrics> = Vec::new();
    unsafe {
        let ptr = &mut out as *mut Vec<MonitorMetrics> as isize;
        let _ = EnumDisplayMonitors(HDC::default(), None, Some(monitor_cb), LPARAM(ptr));
    }
    if out.is_empty() {
        out.push(MonitorMetrics {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            dpi_scale: 1.0,
            is_primary: true,
        });
    }
    out
}

unsafe extern "system" fn monitor_cb(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let out = &mut *(data.0 as *mut Vec<MonitorMetrics>);
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(hmon, &mut mi).as_bool() {
        let r = mi.rcMonitor;
        out.push(MonitorMetrics {
            x: r.left,
            y: r.top,
            width: (r.right - r.left).max(64),
            height: (r.bottom - r.top).max(64),
            dpi_scale: 1.0,
            is_primary: (mi.dwFlags & MONITORINFOF_PRIMARY) != 0,
        });
    }
    BOOL(1)
}

pub fn window_dpi_scale(hwnd: HWND) -> f32 {
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        if dpi == 0 {
            1.0
        } else {
            dpi as f32 / 96.0
        }
    }
}

pub fn apply_dark_glass_backdrop(hwnd: HWND) {
    unsafe {
        let dark: BOOL = BOOL(1);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as *const _,
            std::mem::size_of::<BOOL>() as u32,
        );
        // Rounded window corners on Windows 11
        let corner: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
        // DWMSBT_TRANSIENTWINDOW (Acrylic = 3) behind DirectComposition glass
        let backdrop = DWM_SYSTEMBACKDROP_TYPE(3);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const _ as *const _,
            std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        );
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
}

/// Discovers Windows `WorkerW` behind desktop icons (`SHELLDLL_DefView`) across Windows 10/11.
pub fn find_desktop_worker_w() -> Option<HWND> {
    unsafe {
        let cls = HSTRING::from("Progman");
        let progman = FindWindowW(&cls, None).ok()?;
        let mut _res = 0usize;
        let _ = SendMessageTimeoutW(
            progman,
            0x052C,
            WPARAM(0),
            LPARAM(0),
            SMTO_NORMAL,
            600,
            Some(&mut _res),
        );

        let mut worker: HWND = HWND::default();
        let ptr = &mut worker as *mut HWND as isize;
        let _ = EnumWindows(Some(find_worker_cb), LPARAM(ptr));
        if !worker.is_invalid() && !worker.0.is_null() {
            return Some(worker);
        }
        // Windows 11 24H2 places WorkerW as child of Progman
        let wk = HSTRING::from("WorkerW");
        if let Ok(child) = FindWindowExW(progman, HWND::default(), &wk, None) {
            if !child.0.is_null() {
                return Some(child);
            }
        }
        Some(progman)
    }
}

unsafe extern "system" fn find_worker_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let shell_name = HSTRING::from("SHELLDLL_DefView");
    let def_view = FindWindowExW(hwnd, HWND::default(), &shell_name, None);
    if let Ok(dv) = def_view {
        if !dv.0.is_null() {
            let wk = HSTRING::from("WorkerW");
            if let Ok(next_w) = FindWindowExW(HWND::default(), hwnd, &wk, None) {
                if !next_w.0.is_null() {
                    *(lparam.0 as *mut HWND) = next_w;
                    return BOOL(0);
                }
            }
        }
    }
    BOOL(1)
}

pub struct DesktopOverlayWindow {
    pub hwnd: HWND,
    pub surface: CompWindowSurface,
    pub attached_to_worker: bool,
    pub current_layer: DesktopLayerMode,
    pub monitor: MonitorMetrics,
}

impl DesktopOverlayWindow {
    pub fn new(
        d3d: &D3dContext,
        class_name: &str,
        mon: MonitorMetrics,
        layer: DesktopLayerMode,
    ) -> windows::core::Result<Self> {
        unsafe {
            let cls = HSTRING::from(class_name);
            let title = HSTRING::from("Lyricis Desktop Canvas");
            let ex = WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE
                | WS_EX_TRANSPARENT
                | WS_EX_NOREDIRECTIONBITMAP
                | WS_EX_LAYERED;
            let hwnd = CreateWindowExW(
                ex, &cls, &title, WS_POPUP, mon.x, mon.y, mon.width, mon.height, None, None, None,
                None,
            )?;
            let surface = CompWindowSurface::new(d3d, hwnd, mon.width as u32, mon.height as u32)?;
            let mut win = Self {
                hwnd,
                surface,
                attached_to_worker: false,
                current_layer: layer,
                monitor: mon,
            };
            win.apply_layer(layer);
            Ok(win)
        }
    }

    pub fn apply_layer(&mut self, layer: DesktopLayerMode) {
        self.current_layer = layer;
        unsafe {
            match layer {
                DesktopLayerMode::BelowDesktopIcons => {
                    if let Some(worker) = find_desktop_worker_w() {
                        let _ = SetParent(self.hwnd, worker);
                        self.attached_to_worker = true;
                        let _ = SetWindowPos(
                            self.hwnd,
                            HWND::default(),
                            0,
                            0,
                            self.monitor.width,
                            self.monitor.height,
                            SWP_NOACTIVATE | SWP_SHOWWINDOW,
                        );
                        return;
                    }
                    let _ = SetParent(self.hwnd, HWND::default());
                    self.attached_to_worker = false;
                    let _ = SetWindowPos(
                        self.hwnd,
                        HWND_BOTTOM,
                        self.monitor.x,
                        self.monitor.y,
                        self.monitor.width,
                        self.monitor.height,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
                DesktopLayerMode::AboveDesktopIcons => {
                    if self.attached_to_worker {
                        let _ = SetParent(self.hwnd, HWND::default());
                        self.attached_to_worker = false;
                    }
                    let _ = SetWindowPos(
                        self.hwnd,
                        HWND_BOTTOM,
                        self.monitor.x,
                        self.monitor.y,
                        self.monitor.width,
                        self.monitor.height,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
            }
        }
    }

    pub fn set_visible(&self, visible: bool) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }

    pub fn destroy(&self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

pub struct AmbientGlowWindow {
    pub hwnd: HWND,
    pub surface: CompWindowSurface,
    pub monitor: MonitorMetrics,
    pub visible: bool,
    started_at: Instant,
}

impl AmbientGlowWindow {
    pub fn new(
        d3d: &D3dContext,
        class_name: &str,
        mon: MonitorMetrics,
    ) -> windows::core::Result<Self> {
        unsafe {
            let cls = HSTRING::from(class_name);
            let title = HSTRING::from("Lyricis Ambient Glow");
            let ex = WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE
                | WS_EX_TRANSPARENT
                | WS_EX_TOPMOST
                | WS_EX_NOREDIRECTIONBITMAP
                | WS_EX_LAYERED;
            let hwnd = CreateWindowExW(
                ex, &cls, &title, WS_POPUP, mon.x, mon.y, mon.width, mon.height, None, None, None,
                None,
            )?;
            let surface = CompWindowSurface::new(d3d, hwnd, mon.width as u32, mon.height as u32)?;
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                mon.x,
                mon.y,
                mon.width,
                mon.height,
                SWP_NOACTIVATE,
            );
            Ok(Self {
                hwnd,
                surface,
                monitor: mon,
                visible: false,
                started_at: Instant::now(),
            })
        }
    }

    pub fn render(&mut self, d3d: &D3dContext, st: &crate::win_state::AppState) {
        let alpha = st.crossfade_plan.ambient_glow_alpha as f32;
        if alpha <= 0.004 || !st.settings.beat_glow {
            if self.visible {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
                self.visible = false;
            }
            return;
        }
        if !self.visible {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.visible = true;
        }
        let Some(rtv) = self.surface.rtv_ref() else {
            return;
        };
        let w = self.surface.width as f32;
        let h = self.surface.height as f32;
        let (c1, c2, c3, c4) = if st.settings.glow_own_colors {
            (
                crate::control_panel::hex_to_f4(st.settings.glow_first_rgb),
                crate::control_panel::hex_to_f4(st.settings.glow_second_rgb),
                crate::control_panel::hex_to_f4(st.settings.glow_third_rgb),
                crate::control_panel::hex_to_f4(st.settings.glow_fourth_rgb),
            )
        } else {
            palette_floats(&st.palette)
        };
        let dpi = window_dpi_scale(self.hwnd);
        let (nw, nh) = compute_simulated_notch_metrics(&st.settings, w / dpi);
        let s = &st.settings;
        let u = LiveUniforms {
            resolution: [w, h],
            time: self.started_at.elapsed().as_secs_f32(),
            speed: s.live_speed as f32,
            reaction: s.live_reaction as f32,
            bass: if s.glow_sync_to_music {
                st.audio_levels.bass
            } else {
                0.0
            },
            mid: if s.glow_sync_to_music {
                st.audio_levels.mid
            } else {
                0.0
            },
            treble: if s.glow_sync_to_music {
                st.audio_levels.treble
            } else {
                0.0
            },
            beat_strength: if s.glow_sync_to_music {
                st.audio_levels.beat_strength
            } else {
                0.0
            },
            scene_kind: 0,
            glow_style: glow_style_index(s.beat_glow_style),
            glow_motion: glow_motion_index(s.glow_motion),
            sync_to_music: if s.glow_sync_to_music { 1 } else { 0 },
            glow_multi_color: if s.glow_multi_color { 1 } else { 0 },
            glow_thickness: s.glow_thickness as f32 * dpi,
            glow_brightness: s.glow_brightness as f32,
            glow_soft_reach: s.glow_soft_reach as f32,
            glow_inset: s.glow_ring_inset as f32 * dpi,
            glow_corner_radius: s.glow_corner_radius as f32 * dpi,
            glow_core_sharpness: s.glow_core_sharpness as f32,
            glow_master_alpha: alpha,
            notch_width: nw * dpi,
            notch_height: nh * dpi,
            _pad_live: 0.0,
            primary_color: c1,
            secondary_color: c2,
            accent_color: c3,
            quaternary_color: c4,
        };
        d3d.update_cb(&d3d.cb_160, &u);
        d3d.draw_fullscreen_quad(
            rtv,
            self.surface.width,
            self.surface.height,
            &d3d.vs_fullscreen,
            &d3d.ps_glow_rim,
            &d3d.cb_160,
            None,
            false,
            true,
        );
        self.surface.present();
    }

    pub fn destroy(&self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

pub struct TopIslandWindow {
    pub hwnd: HWND,
    pub surface: CompWindowSurface,
    pub egui_ctx: egui::Context,
    pub egui_dx11: EguiRendererDx11,
    events: Vec<egui::Event>,
    art_tex: Option<egui::TextureHandle>,
    art_ver: u64,
    started_at: Instant,
    visible: bool,
    last_panel: (i32, i32, u32, u32),
}

impl TopIslandWindow {
    pub fn new(
        d3d: &D3dContext,
        class_name: &str,
        mon: MonitorMetrics,
    ) -> windows::core::Result<Self> {
        unsafe {
            let cls = HSTRING::from(class_name);
            let title = HSTRING::from("Lyricis Dynamic Island");
            let ex =
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP;
            let hwnd = CreateWindowExW(
                ex,
                &cls,
                &title,
                WS_POPUP,
                mon.x + (mon.width - 260) / 2,
                mon.y,
                260,
                54,
                None,
                None,
                None,
                None,
            )?;
            let surface = CompWindowSurface::new(d3d, hwnd, 260, 54)?;
            let egui_ctx = egui::Context::default();
            configure_egui_fonts(&egui_ctx);
            apply_apple_theme(&egui_ctx);
            Ok(Self {
                hwnd,
                surface,
                egui_ctx,
                egui_dx11: EguiRendererDx11::new(),
                events: Vec::new(),
                art_tex: None,
                art_ver: 0,
                started_at: Instant::now(),
                visible: true,
                last_panel: (mon.x + (mon.width - 260) / 2, mon.y, 260, 54),
            })
        }
    }

    pub fn push_event(&mut self, ev: egui::Event) {
        self.events.push(ev);
    }

    pub fn render(&mut self, d3d: &D3dContext, mon: MonitorMetrics, shared: &SharedState) {
        let (
            enabled,
            on_top,
            shape,
            look,
            tint,
            float_gap,
            scale,
            sim_notch,
            like_button,
            desktop_lyrics_on,
            palette,
            island_snap,
            track,
            elapsed,
            lyrics_doc,
            liked,
            art,
            art_ver,
            beat_glow,
        ) = {
            let Ok(st) = shared.lock() else { return };
            let key = st
                .current_track
                .as_ref()
                .map(|t| t.track_key.clone())
                .unwrap_or_default();
            (
                st.settings.island_enabled,
                st.settings.island_on_top,
                st.settings.island_shape,
                st.settings.island_look,
                st.settings.glass_tint,
                st.settings.float_gap,
                st.settings.island_scale,
                st.settings.simulate_notch,
                st.settings.like_button,
                st.settings.desktop_lyrics_enabled,
                st.palette,
                st.island_state.clone(),
                st.current_track.clone(),
                st.continuous_position_secs(),
                st.lyrics_doc.clone(),
                st.liked_tracks.contains(&key),
                st.artwork.clone(),
                st.artwork_version,
                st.settings.beat_glow,
            )
        };

        if !enabled {
            if self.visible {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
                self.visible = false;
            }
            return;
        }
        if !self.visible {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.visible = true;
        }

        let dpi = window_dpi_scale(self.hwnd);
        let sw_pt = mon.width as f64 / dpi as f64;
        let sh_pt = mon.height as f64 / dpi as f64;
        let layout = compute_island_layout(DisplayGeometryInput {
            screen_x: 0.0,
            screen_y: 0.0,
            screen_width: sw_pt,
            screen_height: sh_pt,
            menu_bar_height: 34.0,
            has_hardware_notch: false,
            hardware_notch_width: 0.0,
            hardware_notch_height: 0.0,
            simulate_notch: sim_notch,
            shape,
            float_gap,
            scale,
            mode: island_snap.mode,
            active_page: island_snap.active_page,
            has_playing_media: track.is_some(),
        });

        let pw_px = ((layout.panel_width * dpi as f64).round() as u32).max(160);
        let ph_px = ((layout.panel_height * dpi as f64).round() as u32).max(36);
        let px = mon.x + ((mon.width - pw_px as i32) / 2);
        let py = mon.y;
        if (px, py, pw_px, ph_px) != self.last_panel {
            self.last_panel = (px, py, pw_px, ph_px);
            unsafe {
                let z = if on_top {
                    HWND_TOPMOST
                } else {
                    HWND::default()
                };
                let _ = SetWindowPos(
                    self.hwnd,
                    z,
                    px,
                    py,
                    pw_px as i32,
                    ph_px as i32,
                    SWP_NOACTIVATE,
                );
            }
            self.surface.resize(d3d, pw_px, ph_px);
        }

        if self.art_ver != art_ver {
            self.art_ver = art_ver;
            self.art_tex = art.as_ref().map(|im| {
                let ci = egui::ColorImage::from_rgba_unmultiplied(
                    [im.width as usize, im.height as usize],
                    &im.pixels,
                );
                self.egui_ctx
                    .load_texture("isl_art", ci, egui::TextureOptions::LINEAR)
            });
        }

        let Some(rtv) = self.surface.rtv_ref().cloned() else {
            return;
        };
        let cw = layout.content_width as f32;
        let ch = layout.content_height as f32;
        let top_off = layout.top_offset as f32;
        let corner_r = layout.corner_radius as f32;
        let ear_r = layout.ear_radius as f32;
        let w_pt = pw_px as f32 / dpi.max(0.5);
        let h_pt = ph_px as f32 / dpi.max(0.5);
        let t_now = self.started_at.elapsed().as_secs_f32();
        let wave_col = egui::Color32::from_rgb(
            (palette.primary.r * 255.0).clamp(60.0, 255.0) as u8,
            (palette.primary.g * 255.0).clamp(60.0, 255.0) as u8,
            (palette.primary.b * 255.0).clamp(80.0, 255.0) as u8,
        );
        let events = std::mem::take(&mut self.events);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(w_pt, h_pt),
            )),
            time: Some(t_now as f64),
            events,
            ..Default::default()
        };

        let mut click_toggle_expand = false;
        let mut click_collapse = false;
        let mut select_page: Option<IslandPage> = None;
        let mut media_cmd: Option<MediaCommand> = None;
        let mut toggle_like = false;
        let mut toggle_glow = false;
        let mut toggle_desktop = false;
        let mut open_settings = false;

        let out = self.egui_ctx.run(raw, |ctx| {
            ctx.set_pixels_per_point(dpi.max(0.5));
            let pill_rect = egui::Rect::from_min_size(
                egui::pos2((w_pt - cw) * 0.5, top_off),
                egui::vec2(cw, ch),
            );
            let (bg, border_col) = if look == IslandLook::Glass {
                (
                    egui::Color32::from_rgba_unmultiplied(
                        18,
                        18,
                        22,
                        ((0.55 + tint * 0.35) * 255.0) as u8,
                    ),
                    egui::Color32::from_white_alpha(52),
                )
            } else {
                (egui::Color32::BLACK, egui::Color32::from_white_alpha(30))
            };

            // Paint App-Design-Skills NotchShape backdrop behind Island UI
            let bg_layer = egui::LayerId::new(egui::Order::Background, egui::Id::new("notch_bg"));
            draw_notch_capsule_shape(
                &ctx.layer_painter(bg_layer),
                pill_rect,
                corner_r,
                ear_r,
                bg,
                border_col,
            );

            let ear_pad = if ear_r > 0.25 {
                ear_r.min(cw * 0.12)
            } else {
                0.0
            };
            let pad_x = if island_snap.mode == IslandMode::Expanded {
                16.0 + ear_pad * 0.6
            } else {
                11.0 + ear_pad * 0.7
            };
            let pad_y = if island_snap.mode == IslandMode::Expanded {
                10.0
            } else {
                5.0
            };
            let inner_rect = pill_rect.shrink2(egui::vec2(pad_x, pad_y));

            egui::Area::new(egui::Id::new("top_island_pill"))
                .fixed_pos(inner_rect.min)
                .show(ctx, |ui| {
                    ui.set_min_size(inner_rect.size());
                    ui.set_max_size(inner_rect.size());
                    match island_snap.mode {
                        IslandMode::Closed | IslandMode::Peek => {
                            let resp = ui.horizontal_centered(|ui| {
                                if let Some(ref tex) = self.art_tex {
                                    ui.add(
                                        egui::Image::new((tex.id(), egui::vec2(21.0, 21.0)))
                                            .rounding(6.0),
                                    );
                                } else {
                                    let (r, _) = ui.allocate_exact_size(
                                        egui::vec2(18.0, 18.0),
                                        egui::Sense::hover(),
                                    );
                                    draw_icon(
                                        ui.painter(),
                                        r.center(),
                                        13.0,
                                        VectorIcon::Waveform,
                                        APPLE_PINK,
                                    );
                                }
                                if island_snap.mode == IslandMode::Peek {
                                    if let Some(ref trk) = track {
                                        let label_str = if let Some(ref doc) = lyrics_doc {
                                            let fr = compute_lyric_frame(doc, elapsed);
                                            fr.active_line_index
                                                .and_then(|i| doc.lines.get(i as usize))
                                                .map(|l| l.text.clone())
                                                .unwrap_or_else(|| trk.title.clone())
                                        } else {
                                            trk.title.clone()
                                        };
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(label_str)
                                                    .font(font_semibold(11.5))
                                                    .color(egui::Color32::WHITE),
                                            )
                                            .truncate(),
                                        );
                                    }
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let (wr, _) = ui.allocate_exact_size(
                                            egui::vec2(20.0, 16.0),
                                            egui::Sense::hover(),
                                        );
                                        let active =
                                            track.as_ref().map(|t| t.is_playing).unwrap_or(false);
                                        draw_mini_waveform(
                                            ui.painter(),
                                            egui::pos2(wr.left() + 2.0, wr.center().y),
                                            active,
                                            t_now,
                                            wave_col,
                                        );
                                    },
                                );
                            });
                            if resp.response.interact(egui::Sense::click()).clicked() {
                                click_toggle_expand = true;
                            }
                        }
                        IslandMode::Expanded => {
                            ui.horizontal(|ui| {
                                for (pg, lbl, ic) in [
                                    (IslandPage::Player, "Music", VectorIcon::Waveform),
                                    (IslandPage::Lyrics, "Lyrics", VectorIcon::QuoteBubble),
                                    (IslandPage::Glow, "Neon Ring", VectorIcon::Sparkles),
                                ] {
                                    let active = island_snap.active_page == pg;
                                    let (pr, presp) = ui.allocate_exact_size(
                                        egui::vec2(
                                            if lbl == "Neon Ring" { 82.0 } else { 66.0 },
                                            22.0,
                                        ),
                                        egui::Sense::click(),
                                    );
                                    if active {
                                        ui.painter().rect_filled(
                                            pr,
                                            11.0,
                                            egui::Color32::from_white_alpha(48),
                                        );
                                    } else if presp.hovered() {
                                        ui.painter().rect_filled(
                                            pr,
                                            11.0,
                                            egui::Color32::from_white_alpha(22),
                                        );
                                    }
                                    draw_icon(
                                        ui.painter(),
                                        egui::pos2(pr.left() + 13.0, pr.center().y),
                                        10.5,
                                        ic,
                                        if active {
                                            egui::Color32::WHITE
                                        } else {
                                            egui::Color32::from_white_alpha(150)
                                        },
                                    );
                                    ui.painter().text(
                                        egui::pos2(pr.left() + 24.0, pr.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        lbl,
                                        font_semibold(10.5),
                                        if active {
                                            egui::Color32::WHITE
                                        } else {
                                            egui::Color32::from_white_alpha(150)
                                        },
                                    );
                                    if presp.clicked() {
                                        select_page = Some(pg);
                                    }
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if apple_icon_circle_btn(
                                            ui,
                                            20.0,
                                            VectorIcon::CloseX,
                                            26,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            click_collapse = true;
                                        }
                                        if apple_icon_circle_btn(
                                            ui,
                                            20.0,
                                            VectorIcon::SettingsGear,
                                            22,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            open_settings = true;
                                        }
                                        if apple_icon_circle_btn(
                                            ui,
                                            20.0,
                                            VectorIcon::DesktopWindow,
                                            22,
                                            desktop_lyrics_on,
                                        )
                                        .clicked()
                                        {
                                            toggle_desktop = true;
                                        }
                                    },
                                );
                            });

                            let (div_r, _) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 1.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                div_r,
                                0.0,
                                egui::Color32::from_white_alpha(28),
                            );
                            ui.add_space(4.0);

                            match island_snap.active_page {
                                IslandPage::Player => {
                                    if let Some(ref trk) = track {
                                        ui.horizontal(|ui| {
                                            if let Some(ref tex) = self.art_tex {
                                                ui.add(
                                                    egui::Image::new((
                                                        tex.id(),
                                                        egui::vec2(68.0, 68.0),
                                                    ))
                                                    .rounding(11.0),
                                                );
                                            }
                                            ui.add_space(6.0);
                                            ui.vertical(|ui| {
                                                ui.horizontal(|ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(&trk.title)
                                                                .font(font_semibold(13.2))
                                                                .color(egui::Color32::WHITE),
                                                        )
                                                        .truncate(),
                                                    );
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            if like_button
                                                                && apple_icon_circle_btn(
                                                                    ui,
                                                                    22.0,
                                                                    if liked {
                                                                        VectorIcon::HeartFilled
                                                                    } else {
                                                                        VectorIcon::HeartOutline
                                                                    },
                                                                    18,
                                                                    false,
                                                                )
                                                                .clicked()
                                                            {
                                                                toggle_like = true;
                                                            }
                                                        },
                                                    );
                                                });
                                                ui.label(
                                                    egui::RichText::new(if trk.artist.is_empty() {
                                                        trk.source_name.clone()
                                                    } else {
                                                        format!(
                                                            "{} · {}",
                                                            trk.artist, trk.source_name
                                                        )
                                                    })
                                                    .font(font_regular(11.2))
                                                    .color(egui::Color32::from_white_alpha(175)),
                                                );

                                                // Interactive Progress Bar + Timestamps matching PlayerPageView.swift
                                                let total = trk.duration_secs.max(1.0);
                                                let cur = elapsed.min(total);
                                                let (prog_r, prog_resp) = ui.allocate_exact_size(
                                                    egui::vec2(ui.available_width(), 12.0),
                                                    egui::Sense::click_and_drag(),
                                                );
                                                let trk_y = prog_r.center().y;
                                                let full_line = egui::Rect::from_min_max(
                                                    egui::pos2(prog_r.left(), trk_y - 1.5),
                                                    egui::pos2(prog_r.right(), trk_y + 1.5),
                                                );
                                                ui.painter().rect_filled(
                                                    full_line,
                                                    1.5,
                                                    egui::Color32::from_white_alpha(52),
                                                );
                                                let frac = (cur / total).clamp(0.0, 1.0) as f32;
                                                let kx = prog_r.left() + frac * prog_r.width();
                                                ui.painter().rect_filled(
                                                    egui::Rect::from_min_max(
                                                        egui::pos2(prog_r.left(), trk_y - 1.5),
                                                        egui::pos2(kx, trk_y + 1.5),
                                                    ),
                                                    1.5,
                                                    egui::Color32::WHITE,
                                                );
                                                if prog_resp.hovered() || prog_resp.dragged() {
                                                    ui.painter().circle_filled(
                                                        egui::pos2(kx, trk_y),
                                                        4.5,
                                                        egui::Color32::WHITE,
                                                    );
                                                }
                                                if prog_resp.clicked() || prog_resp.drag_stopped() {
                                                    if let Some(p) =
                                                        prog_resp.interact_pointer_pos()
                                                    {
                                                        let nt = ((p.x - prog_r.left())
                                                            / prog_r.width().max(1.0))
                                                        .clamp(0.0, 1.0)
                                                            as f64;
                                                        media_cmd = Some(MediaCommand::SeekSecs(
                                                            nt * total,
                                                        ));
                                                    }
                                                }
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        egui::RichText::new(format_mm_ss(cur))
                                                            .font(egui::FontId::monospace(9.5))
                                                            .color(
                                                                egui::Color32::from_white_alpha(
                                                                    145,
                                                                ),
                                                            ),
                                                    );
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            ui.label(
                                                                egui::RichText::new(format_mm_ss(
                                                                    trk.duration_secs,
                                                                ))
                                                                .font(egui::FontId::monospace(9.5))
                                                                .color(
                                                                    egui::Color32::from_white_alpha(
                                                                        145,
                                                                    ),
                                                                ),
                                                            );
                                                        },
                                                    );
                                                });

                                                // Transport Controls
                                                ui.horizontal(|ui| {
                                                    if apple_icon_circle_btn(
                                                        ui,
                                                        24.0,
                                                        VectorIcon::PrevTrack,
                                                        22,
                                                        false,
                                                    )
                                                    .clicked()
                                                    {
                                                        media_cmd = Some(MediaCommand::Previous);
                                                    }
                                                    if apple_icon_circle_btn(
                                                        ui,
                                                        28.0,
                                                        if trk.is_playing {
                                                            VectorIcon::Pause
                                                        } else {
                                                            VectorIcon::Play
                                                        },
                                                        36,
                                                        true,
                                                    )
                                                    .clicked()
                                                    {
                                                        media_cmd = Some(MediaCommand::PlayPause);
                                                    }
                                                    if apple_icon_circle_btn(
                                                        ui,
                                                        24.0,
                                                        VectorIcon::NextTrack,
                                                        22,
                                                        false,
                                                    )
                                                    .clicked()
                                                    {
                                                        media_cmd = Some(MediaCommand::Next);
                                                    }
                                                    if trk.is_youtube || trk.is_browser {
                                                        if apple_icon_circle_btn(
                                                            ui,
                                                            22.0,
                                                            VectorIcon::Replay5,
                                                            16,
                                                            false,
                                                        )
                                                        .clicked()
                                                        {
                                                            media_cmd =
                                                                Some(MediaCommand::SeekSecs(
                                                                    (elapsed - 5.0).max(0.0),
                                                                ));
                                                        }
                                                        if apple_icon_circle_btn(
                                                            ui,
                                                            22.0,
                                                            VectorIcon::Forward5,
                                                            16,
                                                            false,
                                                        )
                                                        .clicked()
                                                        {
                                                            media_cmd =
                                                                Some(MediaCommand::SeekSecs(
                                                                    elapsed + 5.0,
                                                                ));
                                                        }
                                                    }
                                                });
                                            });
                                        });
                                    } else {
                                        ui.centered_and_justified(|ui| {
                                            ui.label(
                                                egui::RichText::new("Nothing Playing")
                                                    .font(font_semibold(13.0))
                                                    .color(egui::Color32::from_white_alpha(200)),
                                            );
                                        });
                                    }
                                }
                                IslandPage::Lyrics => {
                                    if let Some(ref doc) = lyrics_doc {
                                        let fr = compute_lyric_frame(doc, elapsed);
                                        let active_i = fr.active_line_index.unwrap_or(0) as usize;
                                        let line = doc
                                            .lines
                                            .get(active_i)
                                            .map(|l| l.text.as_str())
                                            .unwrap_or("...");
                                        let next = doc
                                            .lines
                                            .get(active_i + 1)
                                            .map(|l| l.text.as_str())
                                            .unwrap_or("");
                                        ui.label(
                                            egui::RichText::new(line)
                                                .font(font_semibold(15.5))
                                                .color(egui::Color32::WHITE),
                                        );
                                        if !next.is_empty() {
                                            ui.label(
                                                egui::RichText::new(next)
                                                    .font(font_regular(12.2))
                                                    .color(egui::Color32::from_white_alpha(150)),
                                            );
                                        }
                                    } else {
                                        ui.label(
                                            egui::RichText::new("Waiting for synced lyrics...")
                                                .font(font_regular(12.5))
                                                .color(egui::Color32::from_white_alpha(170)),
                                        );
                                    }
                                }
                                IslandPage::Glow => {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new("Ambient Edge Light:")
                                                .font(font_regular(12.5))
                                                .color(egui::Color32::WHITE),
                                        );
                                        if apple_pill_button(
                                            ui,
                                            if beat_glow {
                                                "Active · Turn Off"
                                            } else {
                                                "Off · Turn On"
                                            },
                                            beat_glow,
                                        ) {
                                            toggle_glow = true;
                                        }
                                    });
                                }
                            }
                        }
                    }
                });
        });

        let prims = self.egui_ctx.tessellate(out.shapes, dpi.max(0.5));
        self.egui_dx11.render(
            d3d,
            &rtv,
            pw_px,
            ph_px,
            dpi.max(0.5),
            out.textures_delta,
            prims,
            Some([0.0, 0.0, 0.0, 0.0]),
        );
        self.surface.present();

        if click_toggle_expand
            || click_collapse
            || select_page.is_some()
            || media_cmd.is_some()
            || toggle_like
            || toggle_glow
            || toggle_desktop
            || open_settings
        {
            if let Ok(mut st) = shared.lock() {
                if click_toggle_expand {
                    st.send_island_event(needle_core::state::IslandEvent::Clicked);
                }
                if click_collapse {
                    st.send_island_event(needle_core::state::IslandEvent::Collapse);
                }
                if let Some(pg) = select_page {
                    st.send_island_event(needle_core::state::IslandEvent::SelectPage { page: pg });
                }
                if let Some(cmd) = media_cmd {
                    st.pending_media_cmds.push(cmd);
                }
                if toggle_like {
                    st.toggle_like_current();
                }
                if toggle_glow {
                    st.settings.beat_glow = !st.settings.beat_glow;
                    st.save_settings();
                }
                if toggle_desktop {
                    st.settings.desktop_lyrics_enabled = !st.settings.desktop_lyrics_enabled;
                    st.save_settings();
                }
                if open_settings {
                    st.settings_window_open = true;
                }
            }
        }
    }

    pub fn destroy(&self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

pub struct LockPreviewWindow {
    pub hwnd: HWND,
    pub surface: CompWindowSurface,
    pub egui_ctx: egui::Context,
    pub egui_dx11: EguiRendererDx11,
    events: Vec<egui::Event>,
    started_at: Instant,
    art_tex: Option<egui::TextureHandle>,
    art_ver: u64,
}

impl LockPreviewWindow {
    pub fn new(
        d3d: &D3dContext,
        class_name: &str,
        mon: MonitorMetrics,
    ) -> windows::core::Result<Self> {
        unsafe {
            let cls = HSTRING::from(class_name);
            let title = HSTRING::from("Lock Screen Preview - Lyricis");
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST,
                &cls,
                &title,
                WS_POPUP,
                mon.x,
                mon.y,
                mon.width,
                mon.height,
                None,
                None,
                None,
                None,
            )?;
            let surface =
                CompWindowSurface::new_hwnd(d3d, hwnd, mon.width as u32, mon.height as u32)?;
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let egui_ctx = egui::Context::default();
            configure_egui_fonts(&egui_ctx);
            apply_apple_theme(&egui_ctx);
            Ok(Self {
                hwnd,
                surface,
                egui_ctx,
                egui_dx11: EguiRendererDx11::new(),
                events: Vec::new(),
                started_at: Instant::now(),
                art_tex: None,
                art_ver: 0,
            })
        }
    }

    pub fn push_event(&mut self, ev: egui::Event) {
        self.events.push(ev);
    }

    pub fn render(
        &mut self,
        d3d: &D3dContext,
        stage: &mut LyricsStageRenderer,
        shared: &SharedState,
    ) {
        let Some(rtv) = self.surface.rtv_ref().cloned() else {
            return;
        };
        let dpi = window_dpi_scale(self.hwnd);
        let w_px = self.surface.width;
        let h_px = self.surface.height;
        let w = (w_px as f32 / dpi.max(0.5)).max(100.0);
        let h = (h_px as f32 / dpi.max(0.5)).max(100.0);
        let t_now = self.started_at.elapsed().as_secs_f32();

        let (lock_lyrics_open, glass, clock_font, lift, size, track, elapsed, art, art_ver) = {
            let Ok(st) = shared.lock() else { return };
            stage.render_lyrics_stage_into(d3d, &rtv, w_px, h_px, dpi, &st, false, true);
            (
                st.settings.lock_lyrics_open,
                st.settings.lock_glass,
                st.settings.lock_clock_font,
                st.settings.lock_player_lift as f32,
                st.settings.lock_player_size as f32,
                st.current_track.clone(),
                st.continuous_position_secs(),
                st.artwork.clone(),
                st.artwork_version,
            )
        };

        if self.art_ver != art_ver {
            self.art_ver = art_ver;
            self.art_tex = art.as_ref().map(|im| {
                let ci = egui::ColorImage::from_rgba_unmultiplied(
                    [im.width as usize, im.height as usize],
                    &im.pixels,
                );
                self.egui_ctx
                    .load_texture("lock_art", ci, egui::TextureOptions::LINEAR)
            });
        }

        let lt = unsafe { GetLocalTime() };
        let clock_str = format!("{:02}:{:02}", lt.wHour, lt.wMinute);
        let date_str = format_win_date(lt.wDayOfWeek, lt.wDay, lt.wMonth);
        let events = std::mem::take(&mut self.events);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(w, h),
            )),
            time: Some(t_now as f64),
            events,
            ..Default::default()
        };

        let mut close_preview = false;
        let mut cmd: Option<MediaCommand> = None;

        let out = self.egui_ctx.run(raw, |ctx| {
            ctx.set_pixels_per_point(dpi.max(0.5));
            let clock_sz = match clock_font {
                LockClockFont::Crown | LockClockFont::Breeze => 92.0,
                LockClockFont::Flow | LockClockFont::Gust => 84.0,
                _ => 88.0,
            };
            egui::Area::new(egui::Id::new("lock_clock"))
                .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 48.0))
                .show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new(&date_str)
                                .font(font_semibold(17.5))
                                .color(egui::Color32::from_white_alpha(205)),
                        );
                        ui.label(
                            egui::RichText::new(&clock_str)
                                .font(font_semibold(clock_sz))
                                .color(egui::Color32::from_white_alpha(238)),
                        );
                    });
                });

            egui::Area::new(egui::Id::new("lock_close"))
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-26.0, 26.0))
                .show(ctx, |ui| {
                    if apple_pill_button(ui, "Close Preview (Esc)", false) {
                        close_preview = true;
                    }
                });

            let card_bg = match glass {
                LockGlass::Liquid => egui::Color32::from_rgba_unmultiplied(28, 26, 36, 178),
                LockGlass::Frosted => egui::Color32::from_rgba_unmultiplied(45, 45, 55, 202),
                LockGlass::Dark => egui::Color32::from_rgba_unmultiplied(12, 12, 16, 228),
            };
            let card_w = 358.0 * size;
            let bottom_y = -(50.0 + lift * 180.0);
            egui::Area::new(egui::Id::new("lock_player_card"))
                .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, bottom_y))
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(card_bg)
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            egui::Color32::from_white_alpha(45),
                        ))
                        .rounding(20.0)
                        .inner_margin(egui::Margin::same(16.0))
                        .show(ui, |ui| {
                            ui.set_width(card_w);
                            ui.horizontal(|ui| {
                                if let Some(ref tex) = self.art_tex {
                                    ui.add(
                                        egui::Image::new((tex.id(), egui::vec2(60.0, 60.0)))
                                            .rounding(12.0),
                                    );
                                }
                                ui.add_space(4.0);
                                ui.vertical(|ui| {
                                    if let Some(ref trk) = track {
                                        ui.label(
                                            egui::RichText::new(&trk.title)
                                                .font(font_semibold(15.0))
                                                .color(egui::Color32::WHITE),
                                        );
                                        ui.label(
                                            egui::RichText::new(&trk.artist)
                                                .font(font_regular(12.5))
                                                .color(egui::Color32::from_white_alpha(185)),
                                        );
                                        let total = trk.duration_secs.max(1.0);
                                        let cur = elapsed.min(total);
                                        ui.add_space(4.0);
                                        let (pr, presp) = ui.allocate_exact_size(
                                            egui::vec2(ui.available_width(), 10.0),
                                            egui::Sense::click(),
                                        );
                                        let py = pr.center().y;
                                        ui.painter().rect_filled(
                                            egui::Rect::from_min_max(
                                                egui::pos2(pr.left(), py - 1.5),
                                                egui::pos2(pr.right(), py + 1.5),
                                            ),
                                            1.5,
                                            egui::Color32::from_white_alpha(48),
                                        );
                                        let frac = (cur / total).clamp(0.0, 1.0) as f32;
                                        ui.painter().rect_filled(
                                            egui::Rect::from_min_max(
                                                egui::pos2(pr.left(), py - 1.5),
                                                egui::pos2(pr.left() + frac * pr.width(), py + 1.5),
                                            ),
                                            1.5,
                                            egui::Color32::WHITE,
                                        );
                                        if presp.clicked() {
                                            if let Some(p) = presp.interact_pointer_pos() {
                                                let nt = ((p.x - pr.left()) / pr.width().max(1.0))
                                                    .clamp(0.0, 1.0)
                                                    as f64;
                                                cmd = Some(MediaCommand::SeekSecs(nt * total));
                                            }
                                        }
                                    } else {
                                        ui.label(
                                            egui::RichText::new(if lock_lyrics_open {
                                                "Lock Screen Lyrics Ready"
                                            } else {
                                                "No Track Playing"
                                            })
                                            .font(font_semibold(14.0))
                                            .color(egui::Color32::WHITE),
                                        );
                                    }
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        if apple_icon_circle_btn(
                                            ui,
                                            30.0,
                                            VectorIcon::PrevTrack,
                                            26,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            cmd = Some(MediaCommand::Previous);
                                        }
                                        let playing =
                                            track.as_ref().map(|t| t.is_playing).unwrap_or(false);
                                        if apple_icon_circle_btn(
                                            ui,
                                            34.0,
                                            if playing {
                                                VectorIcon::Pause
                                            } else {
                                                VectorIcon::Play
                                            },
                                            36,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            cmd = Some(MediaCommand::PlayPause);
                                        }
                                        if apple_icon_circle_btn(
                                            ui,
                                            30.0,
                                            VectorIcon::NextTrack,
                                            26,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            cmd = Some(MediaCommand::Next);
                                        }
                                    });
                                });
                            });
                        });
                });
        });

        let prims = self.egui_ctx.tessellate(out.shapes, dpi.max(0.5));
        self.egui_dx11.render(
            d3d,
            &rtv,
            w_px,
            h_px,
            dpi.max(0.5),
            out.textures_delta,
            prims,
            None,
        );
        self.surface.present();

        if let Ok(mut st) = shared.lock() {
            if let Some(c) = cmd {
                st.pending_media_cmds.push(c);
            }
            if close_preview {
                st.previewing_lock_screen = false;
            }
        }
    }

    pub fn destroy(&self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn format_win_date(dow: u16, day: u16, month: u16) -> String {
    let w = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
        .get(dow as usize)
        .copied()
        .unwrap_or("Day");
    let m = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .get(month.saturating_sub(1) as usize)
    .copied()
    .unwrap_or("Mon");
    format!("{w} {day} {m}")
}

fn format_mm_ss(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{m:02}:{s:02}")
}

pub fn set_taskbar_visibility(hwnd: HWND, show_in_taskbar: bool) {
    unsafe {
        let cur = WINDOW_EX_STYLE(GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32);
        let next = if show_in_taskbar {
            (cur & !WS_EX_TOOLWINDOW) | windows::Win32::UI::WindowsAndMessaging::WS_EX_APPWINDOW
        } else {
            (cur & !windows::Win32::UI::WindowsAndMessaging::WS_EX_APPWINDOW) | WS_EX_TOOLWINDOW
        };
        if next != cur {
            let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next.0 as isize);
        }
    }
}
