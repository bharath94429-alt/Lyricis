use crate::apple_ui::{
    apple_caption, apple_card_heading, apple_divider, apple_glass_card, apple_pill_button,
    apple_segmented, apple_slider_row, apple_text_color_swatches, apple_tile_grid,
    apple_toggle_row, apply_apple_theme, draw_icon, font_regular, font_semibold, glass_rgba,
    glass_white, VectorIcon, APPLE_GREEN, APPLE_PINK,
};
use crate::gfx_d3d11::{
    glow_motion_index, glow_style_index, palette_floats, CompWindowSurface, D3dContext,
    EguiRendererDx11, LiveUniforms, OffscreenTarget,
};
use crate::lyrics_stage::{configure_egui_fonts, LyricsStageRenderer};
use crate::shared::compute_simulated_notch_metrics;
use crate::win_state::{
    create_desktop_shortcut_for_exe, pick_file_dialog, ytm_rs_support_dir, AppState, RgbaImage,
    SharedState,
};
use egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Rounding, Sense, Stroke, Ui};
use needle_core::lyrics::{parse_lrc, LyricsDocument};
use needle_core::lyrics_fx::{build_fly_chunks, FlyWordChunk};
use needle_core::types::{
    BeatGlowStyle, DesktopLayerMode, DesktopStyle, EmojiIntensity, FlyCameraArrivalMode,
    GlowMotion, InterludeVisualMode, IslandLook, IslandShapeChoice, LiveSceneKind, LockClockFont,
    LockGlass, LyricsBackdropMode, LyricsFontPreset, LyricsStyle, NeedleSettings,
};
use std::collections::HashSet;
use std::time::Instant;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    IsZoomed, PostMessageW, SendMessageW, ShowWindow, HTCAPTION, SW_MAXIMIZE, SW_MINIMIZE,
    SW_RESTORE, WM_CLOSE, WM_NCLBUTTONDOWN,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum TabSection {
    NowPlaying,
    LockScreen,
    Desktop,
    Lyrics,
    AmbientLight,
    LiveWallpaper,
    Island,
    Engine,
}

impl TabSection {
    fn groups() -> &'static [(&'static str, &'static [TabSection])] {
        &[
            ("", &[TabSection::NowPlaying]),
            (
                "Music",
                &[
                    TabSection::LockScreen,
                    TabSection::Desktop,
                    TabSection::Lyrics,
                ],
            ),
            (
                "Notch & Extras",
                &[
                    TabSection::Island,
                    TabSection::AmbientLight,
                    TabSection::LiveWallpaper,
                ],
            ),
            ("Lyricis", &[TabSection::Engine]),
        ]
    }

    fn label(self) -> &'static str {
        match self {
            TabSection::NowPlaying => "Now Playing",
            TabSection::LockScreen => "Lock Screen",
            TabSection::Desktop => "Desktop",
            TabSection::Lyrics => "Lyrics",
            TabSection::AmbientLight => "Ambient Light",
            TabSection::LiveWallpaper => "Live Wallpaper",
            TabSection::Island => "Island",
            TabSection::Engine => "ytm-rs & Engine",
        }
    }

    fn icon(self) -> VectorIcon {
        match self {
            TabSection::NowPlaying => VectorIcon::Waveform,
            TabSection::LockScreen => VectorIcon::LockDisplay,
            TabSection::Desktop => VectorIcon::DesktopWindow,
            TabSection::Lyrics => VectorIcon::QuoteBubble,
            TabSection::AmbientLight => VectorIcon::Sparkles,
            TabSection::LiveWallpaper => VectorIcon::PlayVideo,
            TabSection::Island => VectorIcon::CapsuleIsland,
            TabSection::Engine => VectorIcon::EngineCpu,
        }
    }
}

struct NeonPreset {
    name: &'static str,
    c1: u32,
    c2: u32,
    c3: u32,
    c4: u32,
}

const NEON_PRESETS: &[NeonPreset] = &[
    NeonPreset {
        name: "Aurora",
        c1: 0x00F5D4,
        c2: 0x00BBF9,
        c3: 0x9B5DE5,
        c4: 0xF15BB5,
    },
    NeonPreset {
        name: "Cyber Prism",
        c1: 0xFF2A85,
        c2: 0xFFB703,
        c3: 0x00E5FF,
        c4: 0x7209B7,
    },
    NeonPreset {
        name: "Sunset Ember",
        c1: 0xFF4D4D,
        c2: 0xFF9E00,
        c3: 0xFFD166,
        c4: 0xF72585,
    },
    NeonPreset {
        name: "Ultraviolet",
        c1: 0xB5179E,
        c2: 0x7209B7,
        c3: 0x4361EE,
        c4: 0x4CC9F0,
    },
    NeonPreset {
        name: "Biolume",
        c1: 0x06D6A0,
        c2: 0x118AB2,
        c3: 0x3A86FF,
        c4: 0x72EFDD,
    },
    NeonPreset {
        name: "Rose Gold",
        c1: 0xFF758F,
        c2: 0xFFB3C1,
        c3: 0xFFD166,
        c4: 0xC77DFF,
    },
    NeonPreset {
        name: "Candy Pop",
        c1: 0xFF5D8F,
        c2: 0xFFACC5,
        c3: 0x70D6FF,
        c4: 0xA0E8AF,
    },
    NeonPreset {
        name: "Fire & Ice",
        c1: 0xFF3366,
        c2: 0xFF9900,
        c3: 0x00D4FF,
        c4: 0x5E60CE,
    },
];

pub struct ControlPanelWindow {
    pub hwnd: HWND,
    pub surface: CompWindowSurface,
    pub egui_ctx: egui::Context,
    pub egui_dx11: EguiRendererDx11,
    events: Vec<egui::Event>,
    modifiers: egui::Modifiers,
    active_tab: TabSection,
    history: Vec<TabSection>,
    history_idx: usize,
    search: String,
    started_at: Instant,
    lyrics_preview_rt: Option<OffscreenTarget>,
    glow_preview_rt: Option<OffscreenTarget>,
    art_thumb_tex: Option<egui::TextureHandle>,
    art_thumb_ver: u64,
    sample_doc: LyricsDocument,
    sample_chunks: Vec<FlyWordChunk>,
    sample_chunks_key: (bool, u8),
}

impl ControlPanelWindow {
    pub fn new(d3d: &D3dContext, hwnd: HWND, w: u32, h: u32) -> windows::core::Result<Self> {
        let surface = CompWindowSurface::new(d3d, hwnd, w, h)?;
        let egui_ctx = egui::Context::default();
        configure_egui_fonts(&egui_ctx);
        apply_apple_theme(&egui_ctx);
        let sample_doc = parse_lrc(
            "[00:00.00]<00:00.00>Turn <00:00.38>the <00:00.74>lights <00:01.14>down <00:01.58>low\n\
             [00:02.15]<00:02.15>Let <00:02.52>the <00:02.86>needle <00:03.32>find <00:03.72>the <00:04.06>song\n\
             [00:04.65]<00:04.65>Every <00:05.12>word <00:05.58>arrives <00:06.10>on <00:06.50>time\n\
             [00:07.15]<00:07.15>Stay <00:07.60>until <00:08.08>the <00:08.50>morning",
            9.4,
        );
        let sample_chunks = build_fly_chunks(&sample_doc, true, EmojiIntensity::Balanced);
        Ok(Self {
            hwnd,
            surface,
            egui_ctx,
            egui_dx11: EguiRendererDx11::new(),
            events: Vec::new(),
            modifiers: egui::Modifiers::default(),
            active_tab: TabSection::Lyrics,
            history: vec![TabSection::Lyrics],
            history_idx: 0,
            search: String::new(),
            started_at: Instant::now(),
            lyrics_preview_rt: OffscreenTarget::new(d3d, 680, 144).ok(),
            glow_preview_rt: OffscreenTarget::new(d3d, 680, 144).ok(),
            art_thumb_tex: None,
            art_thumb_ver: 0,
            sample_doc,
            sample_chunks,
            sample_chunks_key: (true, 2),
        })
    }

    fn select_tab(&mut self, sec: TabSection) {
        if self.active_tab == sec {
            return;
        }
        if self.history_idx + 1 < self.history.len() {
            self.history.truncate(self.history_idx + 1);
        }
        self.history.push(sec);
        self.history_idx = self.history.len() - 1;
        self.active_tab = sec;
    }

    fn go_back(&mut self) {
        if self.history_idx > 0 {
            self.history_idx -= 1;
            self.active_tab = self.history[self.history_idx];
        }
    }

    fn go_forward(&mut self) {
        if self.history_idx + 1 < self.history.len() {
            self.history_idx += 1;
            self.active_tab = self.history[self.history_idx];
        }
    }

    pub fn push_event(&mut self, ev: egui::Event) {
        self.events.push(ev);
    }

    pub fn set_modifiers(&mut self, mods: egui::Modifiers) {
        self.modifiers = mods;
    }

    pub fn release_transient_resources(&mut self) {
        self.lyrics_preview_rt = None;
        self.glow_preview_rt = None;
    }

    pub fn render(
        &mut self,
        d3d: &D3dContext,
        stage: &mut LyricsStageRenderer,
        shared: &SharedState,
        dpi: f32,
    ) {
        let Some(rtv) = self.surface.rtv_ref().cloned() else {
            return;
        };
        let w_px = self.surface.width;
        let h_px = self.surface.height;
        let dpi = dpi.max(0.5);
        let w = (w_px as f32 / dpi).max(100.0);
        let h = (h_px as f32 / dpi).max(100.0);
        let t_now = self.started_at.elapsed().as_secs_f32();

        let (
            mut draft_settings,
            snap_track,
            snap_doc_label,
            snap_art,
            snap_ver,
            snap_palette,
            snap_levels,
            login_str,
            sc_str,
        ) = {
            let Ok(st) = shared.lock() else { return };
            let label = st
                .lyrics_doc
                .as_ref()
                .map(|d| d.source_label.clone())
                .unwrap_or_else(|| "Checking".to_string());
            (
                st.settings.clone(),
                st.current_track.clone(),
                label,
                st.artwork.clone(),
                st.artwork_version,
                st.palette,
                st.audio_levels,
                st.launch_at_login_status.clone(),
                st.shortcut_status.clone(),
            )
        };

        if self.art_thumb_ver != snap_ver {
            self.art_thumb_ver = snap_ver;
            self.art_thumb_tex = snap_art
                .as_ref()
                .map(|im| load_egui_tex(&self.egui_ctx, "art", im));
        }

        let emoji_code = match draft_settings.lyrics_emoji_intensity {
            EmojiIntensity::Off => 0,
            EmojiIntensity::Subtle => 1,
            EmojiIntensity::Balanced => 2,
            EmojiIntensity::Lively => 3,
        };
        let key_now = (draft_settings.lyrics_emoji_mix, emoji_code);
        if self.sample_chunks_key != key_now {
            self.sample_chunks_key = key_now;
            let sample_doc = parse_lrc(
                "[00:00.00]<00:00.00>Turn <00:00.38>the <00:00.74>lights <00:01.14>down <00:01.58>low\n\
                 [00:02.15]<00:02.15>Let <00:02.52>the <00:02.86>needle <00:03.32>find <00:03.72>the <00:04.06>song\n\
                 [00:04.65]<00:04.65>Every <00:05.12>word <00:05.58>arrives <00:06.10>on <00:06.50>time\n\
                 [00:07.15]<00:07.15>Stay <00:07.60>until <00:08.08>the <00:08.50>morning",
                9.4,
            );
            self.sample_chunks = build_fly_chunks(
                &sample_doc,
                draft_settings.lyrics_emoji_mix,
                draft_settings.lyrics_emoji_intensity,
            );
        }

        // Warm Apple HUD frosted vibrancy tint matching macOS SettingsWindowView
        let (pc1, pc2, pc3, pc4) = if snap_track.is_some() {
            palette_floats(&snap_palette)
        } else {
            (
                [0.82, 0.34, 0.56, 1.0],
                [0.42, 0.24, 0.14, 1.0],
                [0.35, 0.45, 0.85, 1.0],
                [0.24, 0.16, 0.32, 1.0],
            )
        };
        let glass_u = LiveUniforms {
            resolution: [w_px as f32, h_px as f32],
            time: t_now,
            speed: 1.0,
            reaction: 0.0,
            bass: 0.0,
            mid: 0.0,
            treble: 0.0,
            beat_strength: 0.0,
            scene_kind: 0,
            glow_style: 0,
            glow_motion: 0,
            sync_to_music: 0,
            glow_multi_color: 1,
            glow_thickness: 228.0 * dpi,
            glow_brightness: 1.0,
            glow_soft_reach: 1.0,
            glow_inset: 0.0,
            glow_corner_radius: 14.0 * dpi,
            glow_core_sharpness: 0.5,
            glow_master_alpha: 1.0,
            notch_width: 0.0,
            notch_height: 0.0,
            max_glow_dist: 0.0,
            primary_color: pc1,
            secondary_color: pc2,
            accent_color: pc3,
            quaternary_color: pc4,
        };
        d3d.update_cb(&d3d.cb_160, &glass_u);
        d3d.draw_fullscreen_quad(
            &rtv,
            w_px,
            h_px,
            &d3d.vs_fullscreen,
            &d3d.ps_panel_glass,
            &d3d.cb_160,
            None,
            true,
            true,
        );

        let mut lyrics_prev_tid = None;
        if self.active_tab == TabSection::Lyrics {
            if self.lyrics_preview_rt.is_none() {
                self.lyrics_preview_rt = OffscreenTarget::new(d3d, 680, 144).ok();
            }
            if let Some(ref rt) = self.lyrics_preview_rt {
                if let Ok(mut st) = shared.lock() {
                    let use_sample = st.lyrics_doc.is_none()
                        || !st
                            .current_track
                            .as_ref()
                            .map(|t| t.is_playing)
                            .unwrap_or(false);
                    let prev_doc = if use_sample {
                        st.lyrics_doc.replace(self.sample_doc.clone())
                    } else {
                        None
                    };
                    let prev_chunks = if use_sample {
                        Some(std::mem::replace(
                            &mut st.fly_chunks,
                            self.sample_chunks.clone(),
                        ))
                    } else {
                        None
                    };
                    stage.render_lyrics_stage_into(
                        d3d, &rt.rtv, rt.width, rt.height, 1.0, &st, true, false,
                    );
                    if let Some(prev) = prev_chunks {
                        st.fly_chunks = prev;
                    }
                    if use_sample {
                        st.lyrics_doc = prev_doc;
                    }
                }
                lyrics_prev_tid = Some(self.egui_dx11.set_user_srv(101, rt.srv.clone()));
            }
        }
        let mut glow_prev_tid = None;
        if self.active_tab == TabSection::AmbientLight {
            if self.glow_preview_rt.is_none() {
                self.glow_preview_rt = OffscreenTarget::new(d3d, 680, 144).ok();
            }
            if let Some(ref rt) = self.glow_preview_rt {
                draw_glow_preview(
                    d3d,
                    &rt.rtv,
                    rt.width,
                    rt.height,
                    t_now,
                    &draft_settings,
                    &snap_palette,
                    &snap_levels,
                );
                glow_prev_tid = Some(self.egui_dx11.set_user_srv(102, rt.srv.clone()));
            }
        }

        let events = std::mem::take(&mut self.events);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(w, h))),
            time: Some(t_now as f64),
            events,
            modifiers: self.modifiers,
            ..Default::default()
        };

        let mut action_choose_video = false;
        let mut action_clear_video = false;
        let mut action_choose_pic = false;
        let mut action_clear_pic = false;
        let mut action_toggle_login: Option<bool> = None;
        let mut action_create_shortcut = false;
        let mut action_preview_lock = false;
        let mut action_reset_all = false;
        let mut action_win_drag = false;
        let mut action_win_close = false;
        let mut action_win_min = false;
        let mut action_win_max = false;
        let mut next_tab_click: Option<TabSection> = None;
        let mut nav_delta: i8 = 0;
        let before_settings = draft_settings.clone();

        let out = self.egui_ctx.run(raw, |ctx| {
            ctx.set_pixels_per_point(dpi);

            egui::SidePanel::left("lyricis_sidebar")
                .exact_width(228.0)
                .show_separator_line(false)
                .frame(egui::Frame::none().inner_margin(egui::Margin::symmetric(12.0, 12.0)))
                .show(ctx, |ui| {
                    // Apple traffic-light window controls + non-overlapping draggable chrome bar
                    let (bar_r, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
                    let drag_r = Rect::from_min_max(
                        pos2((bar_r.left() + 62.0).min(bar_r.right()), bar_r.top()),
                        bar_r.max,
                    );
                    let bar_resp = ui.interact(
                        drag_r,
                        ui.id().with("sidebar_drag_bar"),
                        Sense::click_and_drag(),
                    );
                    let dot_specs = [
                        (0usize, Color32::from_rgb(255, 95, 87), VectorIcon::CloseX),
                        (1usize, Color32::from_rgb(254, 188, 46), VectorIcon::MinimizeDash),
                        (2usize, Color32::from_rgb(40, 200, 64), VectorIcon::MaximizePlus),
                    ];
                    let mut group_hover = false;
                    let mut dot_resps = Vec::with_capacity(3);
                    for (idx, col, icon) in dot_specs {
                        let dr = Rect::from_center_size(
                            pos2(bar_r.left() + 10.0 + idx as f32 * 20.0, bar_r.center().y),
                            vec2(14.0, 14.0),
                        );
                        let resp = ui.interact(dr, ui.id().with(("traffic_dot", idx)), Sense::click());
                        if resp.hovered() {
                            group_hover = true;
                        }
                        dot_resps.push((idx, dr.center(), col, icon, resp));
                    }
                    for (idx, center, col, icon, resp) in dot_resps {
                        ui.painter().circle_filled(center, 6.0, col);
                        ui.painter().circle_stroke(center, 6.0, Stroke::new(0.6_f32, Color32::from_black_alpha(60)));
                        if group_hover {
                            draw_icon(ui.painter(), center, 6.8, icon, Color32::from_black_alpha(190));
                        }
                        if resp.clicked() {
                            match idx {
                                0 => action_win_close = true,
                                1 => action_win_min = true,
                                _ => action_win_max = true,
                            }
                        }
                    }
                    if bar_resp.drag_started() {
                        action_win_drag = true;
                    } else if bar_resp.double_clicked() {
                        action_win_max = true;
                    }

                    ui.add_space(6.0);

                    // Apple Search Pill
                    egui::Frame::none()
                        .fill(glass_white(22))
                        .stroke(Stroke::new(1.0_f32, glass_white(22)))
                        .rounding(9.0)
                        .inner_margin(egui::Margin::symmetric(9.0, 6.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (icon_r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                                draw_icon(
                                    ui.painter(),
                                    icon_r.center(),
                                    12.0,
                                    VectorIcon::MagnifyingGlass,
                                    Color32::from_white_alpha(150),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.search)
                                        .frame(false)
                                        .hint_text("Search")
                                        .text_color(Color32::WHITE)
                                        .desired_width(ui.available_width() - 18.0),
                                );
                                if !self.search.is_empty() {
                                    let (cr, cresp) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::click());
                                    draw_icon(
                                        ui.painter(),
                                        cr.center(),
                                        9.0,
                                        VectorIcon::CloseX,
                                        Color32::from_white_alpha(165),
                                    );
                                    if cresp.clicked() {
                                        self.search.clear();
                                    }
                                }
                            });
                        });

                    ui.add_space(8.0);

                    let q = self.search.trim().to_ascii_lowercase();
                    let nav_max_h = (ui.available_height() - 68.0).max(80.0);
                    egui::ScrollArea::vertical()
                        .id_salt("sidebar_scroll")
                        .max_height(nav_max_h)
                        .show(ui, |ui| {
                        for &(group_name, items) in TabSection::groups() {
                            let visible_items: Vec<TabSection> = items
                                .iter()
                                .copied()
                                .filter(|sec| {
                                    q.is_empty() || sec.label().to_ascii_lowercase().contains(&q)
                                })
                                .collect();
                            if visible_items.is_empty() {
                                continue;
                            }
                            if !group_name.is_empty() {
                                ui.add_space(7.0);
                                ui.label(
                                    egui::RichText::new(group_name)
                                        .font(font_semibold(11.0))
                                        .color(Color32::from_white_alpha(115)),
                                );
                                ui.add_space(2.0);
                            }
                            for sec in visible_items {
                                let selected = self.active_tab == sec;
                                let (r, resp) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 30.0),
                                    Sense::click(),
                                );
                                if resp.clicked() {
                                    next_tab_click = Some(sec);
                                }
                                if selected {
                                    ui.painter().rect_filled(r, 9.0, glass_white(38));
                                } else if resp.hovered() {
                                    ui.painter().rect_filled(r, 9.0, glass_white(20));
                                }
                                let icon_c = pos2(r.left() + 16.0, r.center().y);
                                draw_icon(
                                    ui.painter(),
                                    icon_c,
                                    13.0,
                                    sec.icon(),
                                    if selected {
                                        Color32::WHITE
                                    } else {
                                        Color32::from_white_alpha(192)
                                    },
                                );
                                ui.painter().text(
                                    pos2(r.left() + 33.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    sec.label(),
                                    if selected {
                                        font_semibold(13.0)
                                    } else {
                                        font_regular(13.0)
                                    },
                                    if selected {
                                        Color32::WHITE
                                    } else {
                                        Color32::from_white_alpha(198)
                                    },
                                );
                            }
                        }
                    });

                    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                        let (btn_r, btn_resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                        ui.painter().rect_filled(
                            btn_r,
                            8.0,
                            glass_white(if btn_resp.hovered() { 34 } else { 20 }),
                        );
                        ui.painter().rect_stroke(btn_r, 8.0, Stroke::new(1.0_f32, glass_white(26)));
                        draw_icon(
                            ui.painter(),
                            pos2(btn_r.left() + 16.0, btn_r.center().y),
                            12.0,
                            VectorIcon::LockDisplay,
                            Color32::WHITE,
                        );
                        ui.painter().text(
                            pos2(btn_r.left() + 32.0, btn_r.center().y),
                            Align2::LEFT_CENTER,
                            "Preview Lock Screen",
                            FontId::proportional(12.0),
                            Color32::WHITE,
                        );
                        if btn_resp.clicked() {
                            action_preview_lock = true;
                        }

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let (dot_r, _) = ui.allocate_exact_size(vec2(9.0, 9.0), Sense::hover());
                            ui.painter().circle_filled(
                                dot_r.center(),
                                3.8,
                                if draft_settings.launch_at_login {
                                    APPLE_GREEN
                                } else {
                                    Color32::from_white_alpha(95)
                                },
                            );
                            ui.label(
                                egui::RichText::new(format!("Startup: {login_str}"))
                                    .size(11.2)
                                    .color(Color32::from_white_alpha(185)),
                            );
                        });
                    });
                });

            egui::CentralPanel::default()
                .frame(egui::Frame::none().inner_margin(egui::Margin::symmetric(26.0, 14.0)))
                .show(ctx, |ui| {
                    // Unified Apple header with < > history chevrons (SettingsView.swift) + section title (SettingsWindowView.swift)
                    let can_back = self.history_idx > 0;
                    let can_fwd = self.history_idx + 1 < self.history.len();
                    let (hdr_r, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
                    let hdr_drag_r = Rect::from_min_max(
                        pos2((hdr_r.left() + 54.0).min(hdr_r.right()), hdr_r.top()),
                        hdr_r.max,
                    );
                    let hdr_resp =
                        ui.interact(hdr_drag_r, ui.id().with("header_drag_bar"), Sense::click_and_drag());

                    let back_r = Rect::from_center_size(pos2(hdr_r.left() + 11.0, hdr_r.center().y), vec2(24.0, 24.0));
                    let fwd_r = Rect::from_center_size(pos2(hdr_r.left() + 37.0, hdr_r.center().y), vec2(24.0, 24.0));
                    let back_resp = ui.interact(back_r, ui.id().with("nav_back"), Sense::click());
                    let fwd_resp = ui.interact(fwd_r, ui.id().with("nav_fwd"), Sense::click());
                    if can_back && back_resp.hovered() {
                        ui.painter().circle_filled(back_r.center(), 11.0, Color32::from_white_alpha(22));
                    }
                    if can_fwd && fwd_resp.hovered() {
                        ui.painter().circle_filled(fwd_r.center(), 11.0, Color32::from_white_alpha(22));
                    }
                    draw_icon(
                        ui.painter(),
                        back_r.center(),
                        10.5,
                        VectorIcon::ChevronLeft,
                        Color32::from_white_alpha(if can_back { 220 } else { 70 }),
                    );
                    draw_icon(
                        ui.painter(),
                        fwd_r.center(),
                        10.5,
                        VectorIcon::ChevronRight,
                        Color32::from_white_alpha(if can_fwd { 220 } else { 70 }),
                    );
                    if can_back && back_resp.clicked() {
                        nav_delta = -1;
                    } else if can_fwd && fwd_resp.clicked() {
                        nav_delta = 1;
                    }

                    draw_icon(
                        ui.painter(),
                        pos2(hdr_r.left() + 66.0, hdr_r.center().y),
                        16.5,
                        self.active_tab.icon(),
                        Color32::WHITE,
                    );
                    ui.painter().text(
                        pos2(hdr_r.left() + 86.0, hdr_r.center().y),
                        Align2::LEFT_CENTER,
                        self.active_tab.label(),
                        font_semibold(20.0),
                        Color32::WHITE,
                    );

                    if hdr_resp.drag_started() {
                        action_win_drag = true;
                    } else if hdr_resp.double_clicked() {
                        action_win_max = true;
                    }

                    ui.add_space(6.0);

                    egui::ScrollArea::vertical()
                        .id_salt("detail_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| match self.active_tab {
                            TabSection::NowPlaying => {
                                apple_glass_card(ui, |ui| {
                                    if let Some(ref trk) = snap_track {
                                        ui.horizontal(|ui| {
                                            if let Some(ref tex) = self.art_thumb_tex {
                                                ui.add(
                                                    egui::Image::new((tex.id(), vec2(66.0, 66.0)))
                                                        .rounding(12.0),
                                                );
                                                ui.add_space(6.0);
                                            }
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    egui::RichText::new(&trk.title)
                                                        .size(16.0)
                                                        .strong()
                                                        .color(Color32::WHITE),
                                                );
                                                ui.label(
                                                    egui::RichText::new(if trk.artist.is_empty() {
                                                        trk.source_name.clone()
                                                    } else {
                                                        format!("{} · {}", trk.artist, trk.source_name)
                                                    })
                                                    .size(13.0)
                                                    .color(Color32::from_white_alpha(185)),
                                                );
                                                ui.label(
                                                    egui::RichText::new(format!(
                                                        "Lyrics source: {snap_doc_label}"
                                                    ))
                                                    .size(11.5)
                                                    .color(APPLE_PINK),
                                                );
                                            });
                                        });
                                    } else {
                                        apple_caption(
                                            ui,
                                            "Play any song in ytm-rs, YouTube, Spotify, or Apple Music to preview live metadata.",
                                        );
                                    }
                                });
                                apple_glass_card(ui, |ui| {
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lyrics_on_desktop,
                                        "Full-Desktop Wallpaper Lyrics when Music Plays",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.glow_only_when_playing,
                                        "Ambient Neon Ring Only While Music Plays",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.live_wallpaper_pause_on_music,
                                        "Auto-Pause Live Video Wallpaper During Playback",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lock_screen,
                                        "Lock Screen Music Mode & Session Sounds",
                                        None,
                                    );
                                });
                                apple_glass_card(ui, |ui| {
                                    apple_card_heading(ui, "Windows Taskbar, System Tray & Startup");
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.show_in_dock,
                                        "Keep Lyricis Visible on Windows Taskbar",
                                        Some("Uncheck to run quietly in the system tray only"),
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.show_menu_bar_icon,
                                        "Show System Tray Icon",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.open_settings_on_launch,
                                        "Open Control Panel When Launching Lyricis",
                                        None,
                                    );
                                    let mut startup_b = draft_settings.launch_at_login;
                                    if apple_toggle_row(
                                        ui,
                                        &mut startup_b,
                                        "Start Automatically at Windows Login",
                                        None,
                                    ) {
                                        action_toggle_login = Some(startup_b);
                                    }
                                    apple_divider(ui);
                                    ui.horizontal(|ui| {
                                        if apple_pill_button(
                                            ui,
                                            "Add Desktop & Start Menu Shortcuts",
                                            false,
                                        ) {
                                            action_create_shortcut = true;
                                        }
                                        if !sc_str.is_empty() {
                                            ui.label(
                                                egui::RichText::new(&sc_str)
                                                    .size(11.5)
                                                    .color(APPLE_PINK),
                                            );
                                        }
                                    });
                                });
                            }
                            TabSection::LockScreen => {
                                apple_glass_card(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.set_max_width(ui.available_width() - 180.0);
                                            apple_card_heading(ui, "Lock Screen Player & Preview");
                                            apple_caption(
                                                ui,
                                                "Windows isolates Secure Desktop sign-in; use Preview Lock Screen anytime for the full animated Standby lock stage.",
                                            );
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if apple_pill_button(ui, "Preview Lock Screen", true)
                                                {
                                                    action_preview_lock = true;
                                                }
                                            },
                                        );
                                    });
                                });
                                apple_glass_card(ui, |ui| {
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lock_screen,
                                        "Enable Lock Screen Music Mode & Session Sounds",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lock_lyrics_open,
                                        "Open Full-Screen Lyrics on Lock Screen",
                                        None,
                                    );
                                    apple_divider(ui);
                                    apple_card_heading(ui, "Glass Style");
                                    apple_segmented(
                                        ui,
                                        &mut draft_settings.lock_glass,
                                        &[
                                            (LockGlass::Liquid, "Liquid"),
                                            (LockGlass::Frosted, "Frosted"),
                                            (LockGlass::Dark, "Dark"),
                                        ],
                                    );
                                    apple_divider(ui);
                                    clock_font_combo(ui, &mut draft_settings.lock_clock_font);
                                    live_scene_combo(
                                        ui,
                                        "Live Shader Scene",
                                        &mut draft_settings.live_scene,
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Live Shader Speed",
                                        &mut draft_settings.live_speed,
                                        0.2..=2.5,
                                        100.0,
                                        "x",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Audio Reaction Strength",
                                        &mut draft_settings.live_reaction,
                                        0.0..=2.0,
                                        100.0,
                                        "%",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Card Height Lift",
                                        &mut draft_settings.lock_player_lift,
                                        0.0..=1.0,
                                        100.0,
                                        "%",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Card Size",
                                        &mut draft_settings.lock_player_size,
                                        0.75..=1.35,
                                        100.0,
                                        "x",
                                    );
                                    apple_divider(ui);
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lock_motion_covers,
                                        "Animated Covers",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lock_record_disc,
                                        "Spinning Vinyl Disc",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lock_sounds,
                                        "Lock Session Sound",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.unlock_sound,
                                        "Unlock Session Sound",
                                        None,
                                    );
                                });
                            }
                            TabSection::Desktop => {
                                apple_glass_card(ui, |ui| {
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.desktop_album_on_desktop,
                                        "Album on the Desktop",
                                        Some("Drag or show artwork & synced lyrics directly on the Windows wallpaper"),
                                    );
                                    apple_divider(ui);
                                    apple_card_heading(ui, "Style");
                                    apple_tile_grid(
                                        ui,
                                        &mut draft_settings.desktop_style,
                                        5,
                                        &[
                                            (
                                                DesktopStyle::Turntable,
                                                "Turntable",
                                                VectorIcon::VinylDisc,
                                            ),
                                            (DesktopStyle::Sleeve, "Sleeve", VectorIcon::Sleeve),
                                            (DesktopStyle::Aura, "Aura", VectorIcon::Sparkles),
                                            (DesktopStyle::Lyrics, "Lyrics", VectorIcon::BigWords),
                                            (DesktopStyle::Live, "Live", VectorIcon::PlayVideo),
                                        ],
                                        true,
                                    );
                                    apple_divider(ui);
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.desktop_lyrics_enabled,
                                        "Enable Full-Desktop Wallpaper Canvas",
                                        None,
                                    );
                                    apple_card_heading(ui, "Wallpaper Layering");
                                    apple_segmented(
                                        ui,
                                        &mut draft_settings.desktop_layer_mode,
                                        &[
                                            (
                                                DesktopLayerMode::BelowDesktopIcons,
                                                "Below Desktop Icons",
                                            ),
                                            (
                                                DesktopLayerMode::AboveDesktopIcons,
                                                "Cover Desktop Icons",
                                            ),
                                        ],
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Canvas Opacity",
                                        &mut draft_settings.desktop_opacity,
                                        0.35..=1.0,
                                        100.0,
                                        "%",
                                    );
                                });
                            }
                            TabSection::Lyrics => {
                                // Live GPU kinetic banner matching Screenshot #4
                                if let Some(tid) = lyrics_prev_tid {
                                    let avail_w = ui.available_width();
                                    let prev_resp = ui.add(
                                        egui::Image::new((tid, vec2(avail_w, 128.0))).rounding(14.0),
                                    );
                                    draw_rounded_clip_frame(ui.painter(), prev_resp.rect, 14.0);
                                    ui.add_space(10.0);
                                }
                                apple_glass_card(ui, |ui| {
                                    apple_card_heading(ui, "Style (19 Smooth Presets)");
                                    lyrics_style_grid(ui, &mut draft_settings.lyrics_style);
                                });
                                apple_glass_card(ui, |ui| {
                                    apple_card_heading(ui, "Background");
                                    apple_segmented(
                                        ui,
                                        &mut draft_settings.lyrics_backdrop,
                                        &[
                                            (LyricsBackdropMode::Black, "Black"),
                                            (LyricsBackdropMode::White, "White"),
                                            (LyricsBackdropMode::Cover, "Cover"),
                                            (LyricsBackdropMode::Aura, "Aura"),
                                            (LyricsBackdropMode::Live, "Live"),
                                        ],
                                    );
                                    apple_caption(
                                        ui,
                                        match draft_settings.lyrics_backdrop {
                                            LyricsBackdropMode::Aura => {
                                                "Only its colours, as a soft moving light"
                                            }
                                            LyricsBackdropMode::Cover => {
                                                "Smooth blurred album cover with glass refraction ripple"
                                            }
                                            LyricsBackdropMode::Live => {
                                                "Procedural GPU shader backdrop"
                                            }
                                            _ => "High-contrast backdrop behind desktop lyrics",
                                        },
                                    );

                                    if draft_settings.lyrics_backdrop == LyricsBackdropMode::Cover {
                                        apple_divider(ui);
                                        ui.label(
                                            egui::RichText::new("Cover Background Shader Tuning")
                                                .size(12.0)
                                                .strong()
                                                .color(APPLE_PINK),
                                        );
                                        apple_slider_row(
                                            ui,
                                            "Cover Soft Blur",
                                            &mut draft_settings.cover_bg_blur,
                                            0.0..=1.0,
                                            100.0,
                                            "%",
                                        );
                                        apple_slider_row(
                                            ui,
                                            "Cover Brightness",
                                            &mut draft_settings.cover_bg_brightness,
                                            0.25..=1.20,
                                            100.0,
                                            "%",
                                        );
                                        apple_slider_row(
                                            ui,
                                            "Edge Vignette",
                                            &mut draft_settings.cover_bg_vignette,
                                            0.0..=0.85,
                                            100.0,
                                            "%",
                                        );
                                        apple_slider_row(
                                            ui,
                                            "Glass Refraction Ripple",
                                            &mut draft_settings.cover_bg_refraction,
                                            0.0..=1.0,
                                            100.0,
                                            "%",
                                        );
                                    } else if draft_settings.lyrics_backdrop
                                        == LyricsBackdropMode::Live
                                    {
                                        apple_divider(ui);
                                        live_scene_combo(
                                            ui,
                                            "Live Shader Scene",
                                            &mut draft_settings.live_scene,
                                        );
                                        apple_slider_row(
                                            ui,
                                            "Live Scene Speed",
                                            &mut draft_settings.live_speed,
                                            0.2..=2.5,
                                            100.0,
                                            "x",
                                        );
                                        apple_slider_row(
                                            ui,
                                            "Audio Reaction Strength",
                                            &mut draft_settings.live_reaction,
                                            0.0..=2.0,
                                            100.0,
                                            "%",
                                        );
                                    }

                                    apple_divider(ui);
                                    apple_card_heading(ui, "Custom Picture Instead of Album Cover");
                                    ui.horizontal(|ui| {
                                        if let Some(ref tex) = self.art_thumb_tex {
                                            ui.add(
                                                egui::Image::new((tex.id(), vec2(50.0, 50.0)))
                                                    .rounding(10.0),
                                            );
                                            ui.add_space(4.0);
                                        }
                                        ui.vertical(|ui| {
                                            ui.set_max_width(
                                                (ui.available_width() - 170.0).max(140.0),
                                            );
                                            let lbl = if draft_settings.custom_cover_path.is_empty()
                                            {
                                                "Using Track Album Artwork".to_string()
                                            } else {
                                                std::path::Path::new(
                                                    &draft_settings.custom_cover_path,
                                                )
                                                .file_name()
                                                .and_then(|s| s.to_str())
                                                .unwrap_or(&draft_settings.custom_cover_path)
                                                .to_string()
                                            };
                                            ui.label(
                                                egui::RichText::new(lbl)
                                                    .size(13.0)
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            );
                                            apple_caption(
                                                ui,
                                                "Replaces artwork across Cover BG, Aura, Lock Screen, Island & Palette.",
                                            );
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if (!draft_settings.custom_cover_path.is_empty()
                                                    || draft_settings.custom_cover_enabled)
                                                    && apple_pill_button(ui, "Clear", false)
                                                {
                                                    action_clear_pic = true;
                                                }
                                                if apple_pill_button(ui, "Choose Pic...", true) {
                                                    action_choose_pic = true;
                                                }
                                            },
                                        );
                                    });
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.custom_cover_enabled,
                                        "Use Custom Picture Instead of Album Cover",
                                        None,
                                    );
                                    if draft_settings.custom_cover_enabled {
                                        apple_toggle_row(
                                            ui,
                                            &mut draft_settings.custom_cover_only_when_missing,
                                            "Use Custom Picture Only When Song Has No Cover",
                                            None,
                                        );
                                    }

                                    apple_divider(ui);
                                    apple_card_heading(ui, "Text Color");
                                    apple_text_color_swatches(
                                        ui,
                                        &mut draft_settings.lyrics_text_color,
                                    );
                                });
                                apple_glass_card(ui, |ui| {
                                    apple_card_heading(ui, "Expressive Typography");
                                    font_preset_combo(ui, &mut draft_settings.lyrics_font);
                                    apple_caption(
                                        ui,
                                        "Random Mix gives each word its own handcrafted script/display face (with crisp Tamil Latha fallback).",
                                    );
                                    apple_divider(ui);
                                    apple_card_heading(ui, "Mood, Emojis & Interlude");
                                    interlude_combo(ui, &mut draft_settings.lyrics_interlude_visual);
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lyrics_emoji_mix,
                                        "Mix Contextual Emojis in Lyrics",
                                        None,
                                    );
                                    if draft_settings.lyrics_emoji_mix {
                                        apple_segmented(
                                            ui,
                                            &mut draft_settings.lyrics_emoji_intensity,
                                            &[
                                                (EmojiIntensity::Subtle, "Subtle"),
                                                (EmojiIntensity::Balanced, "Balanced"),
                                                (EmojiIntensity::Lively, "Lively"),
                                            ],
                                        );
                                    }
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lyrics_floating_elements,
                                        "Floating Ambient Sparkles & Mood Elements",
                                        None,
                                    );
                                });
                                apple_glass_card(ui, |ui| {
                                    if draft_settings.lyrics_style == LyricsStyle::FlyCamera {
                                        apple_card_heading(ui, "Fly Camera Controls");
                                        arrival_combo(ui, &mut draft_settings.fly_camera_arrival);
                                        apple_slider_row(
                                            ui,
                                            "Behind-Word Spacing",
                                            &mut draft_settings.fly_camera_behind_lift,
                                            0.0..=0.60,
                                            100.0,
                                            "%",
                                        );
                                        apple_slider_row(
                                            ui,
                                            "Behind-Word Opacity",
                                            &mut draft_settings.fly_camera_behind_opacity,
                                            0.15..=0.85,
                                            100.0,
                                            "%",
                                        );
                                        apple_slider_row(
                                            ui,
                                            "Behind-Word Blur",
                                            &mut draft_settings.fly_camera_behind_blur,
                                            0.0..=1.50,
                                            100.0,
                                            "%",
                                        );
                                        apple_slider_row(
                                            ui,
                                            "Through-Lens Pass Zoom",
                                            &mut draft_settings.fly_camera_pass_zoom,
                                            0.40..=1.80,
                                            100.0,
                                            "%",
                                        );
                                        apple_divider(ui);
                                    }
                                    apple_card_heading(ui, "Movement, Motion Blur & Stars");
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lyrics_bounce_enabled,
                                        "Bouncy Landing Pop",
                                        None,
                                    );
                                    if draft_settings.lyrics_bounce_enabled {
                                        apple_slider_row(
                                            ui,
                                            "Bounce Amount",
                                            &mut draft_settings.lyrics_bounce_amount,
                                            0.0..=1.5,
                                            100.0,
                                            "%",
                                        );
                                    }
                                    apple_slider_row(
                                        ui,
                                        "Text Size",
                                        &mut draft_settings.lyrics_font_size,
                                        24.0..=72.0,
                                        1.0,
                                        "pt",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Bloom / Glow Halo",
                                        &mut draft_settings.lyrics_glow_halo,
                                        0.0..=1.5,
                                        100.0,
                                        "%",
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lyrics_sweep_enabled,
                                        "Sweeplight Glow Wipe on Active Word",
                                        None,
                                    );
                                    if draft_settings.lyrics_sweep_enabled {
                                        apple_slider_row(
                                            ui,
                                            "Sweeplight Intensity",
                                            &mut draft_settings.lyrics_sweep_intensity,
                                            0.0..=1.50,
                                            100.0,
                                            "%",
                                        );
                                    }
                                    apple_slider_row(
                                        ui,
                                        "Motion Blur Strength",
                                        &mut draft_settings.lyrics_motion_blur,
                                        0.0..=2.0,
                                        100.0,
                                        "%",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Shutter Exposure Trail",
                                        &mut draft_settings.lyrics_shutter_angle,
                                        0.15..=1.50,
                                        100.0,
                                        "x",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Star Flow Speed",
                                        &mut draft_settings.lyrics_star_flow_speed,
                                        0.0..=3.0,
                                        100.0,
                                        "x",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Star Particle Density",
                                        &mut draft_settings.lyrics_star_density,
                                        0.0..=1.50,
                                        100.0,
                                        "%",
                                    );
                                    let mut bokeh_f = draft_settings.lyrics_bokeh_count as f64;
                                    if apple_slider_row(
                                        ui,
                                        "Floating Bokeh Orbs",
                                        &mut bokeh_f,
                                        0.0..=24.0,
                                        1.0,
                                        "",
                                    ) {
                                        draft_settings.lyrics_bokeh_count = bokeh_f.round() as u32;
                                    }
                                    let mut third_f = draft_settings.lyrics_third_word_chance as f64;
                                    if apple_slider_row(
                                        ui,
                                        "3rd Depth Word Chance",
                                        &mut third_f,
                                        0.0..=100.0,
                                        1.0,
                                        "%",
                                    ) {
                                        draft_settings.lyrics_third_word_chance =
                                            third_f.round() as u32;
                                    }
                                    if matches!(
                                        draft_settings.lyrics_style,
                                        LyricsStyle::FlyCamera | LyricsStyle::FlyThrough
                                    ) {
                                        apple_divider(ui);
                                        apple_card_heading(ui, "Word Placement (X / Y Axis)");
                                        apple_slider_row(
                                            ui,
                                            "Center Position X",
                                            &mut draft_settings.lyrics_pos_x,
                                            -0.40..=0.40,
                                            100.0,
                                            "+",
                                        );
                                        apple_slider_row(
                                            ui,
                                            "Center Position Y",
                                            &mut draft_settings.lyrics_pos_y,
                                            -0.40..=0.40,
                                            100.0,
                                            "+",
                                        );
                                        apple_slider_row(
                                            ui,
                                            "X-Axis Word Spread",
                                            &mut draft_settings.lyrics_spread_x,
                                            0.0..=1.50,
                                            100.0,
                                            "%",
                                        );
                                        apple_slider_row(
                                            ui,
                                            "Y-Axis Word Spread",
                                            &mut draft_settings.lyrics_spread_y,
                                            0.0..=1.50,
                                            100.0,
                                            "%",
                                        );
                                    }
                                    apple_slider_row(
                                        ui,
                                        "Star Warp Trails",
                                        &mut draft_settings.lyrics_star_streaks,
                                        0.0..=1.5,
                                        100.0,
                                        "%",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Scatter",
                                        &mut draft_settings.lyrics_scatter,
                                        0.0..=1.0,
                                        100.0,
                                        "%",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Tilt",
                                        &mut draft_settings.lyrics_tilt,
                                        0.0..=1.0,
                                        100.0,
                                        "%",
                                    );
                                    if apple_pill_button(ui, "Reset Motion & Glow", false) {
                                        reset_lyrics_motion(&mut draft_settings);
                                    }
                                    apple_divider(ui);
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lyrics_pictures,
                                        "Pictures (Soft Album Photo Layer)",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lyrics_centered,
                                        "Center Lyrics Alignment",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lyrics_blur_unsung,
                                        "Blur Inactive Lines",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lyrics_word_rise,
                                        "Word-by-Word Rising Animation",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lyrics_show_translations,
                                        "Show Translations (from ytm-rs)",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lyrics_show_romanization,
                                        "Show Romanization (from ytm-rs)",
                                        None,
                                    );
                                    if draft_settings.lyrics_show_translations
                                        || draft_settings.lyrics_show_romanization
                                    {
                                        apple_slider_row(
                                            ui,
                                            "Translation / Roman Text Size",
                                            &mut draft_settings.lyrics_translation_size,
                                            0.65..=1.60,
                                            100.0,
                                            "%",
                                        );
                                    }
                                    apple_slider_row(
                                        ui,
                                        "Timing Offset",
                                        &mut draft_settings.lyrics_offset_secs,
                                        -5.0..=5.0,
                                        1.0,
                                        "s",
                                    );
                                    apple_divider(ui);
                                    apple_card_heading(ui, "Where");
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lyrics_open_when_locked,
                                        "Open When Locked",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lyrics_on_desktop,
                                        "On the Desktop (Full Wallpaper)",
                                        None,
                                    );
                                });
                            }
                            TabSection::AmbientLight => {
                                if let Some(tid) = glow_prev_tid {
                                    let avail_w = ui.available_width();
                                    let prev_resp = ui.add(
                                        egui::Image::new((tid, vec2(avail_w, 124.0))).rounding(14.0),
                                    );
                                    let badge_txt = if draft_settings.beat_glow {
                                        if draft_settings.glow_only_when_playing {
                                            "Ambient Ring · ON while music plays"
                                        } else {
                                            "Ambient Ring Active"
                                        }
                                    } else {
                                        "Ambient Ring OFF"
                                    };
                                    ui.painter().text(
                                        prev_resp.rect.center(),
                                        Align2::CENTER_CENTER,
                                        badge_txt,
                                        FontId::proportional(12.5),
                                        Color32::from_white_alpha(205),
                                    );
                                    draw_rounded_clip_frame(ui.painter(), prev_resp.rect, 14.0);
                                    ui.add_space(10.0);
                                }
                                apple_glass_card(ui, |ui| {
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.beat_glow,
                                        "Enable Screen-Edge Ambient Light (Neon Ring)",
                                        None,
                                    );
                                    if apple_toggle_row(
                                        ui,
                                        &mut draft_settings.glow_only_when_playing,
                                        "Turn On ONLY While Music Plays",
                                        None,
                                    ) && !draft_settings.glow_only_when_playing
                                    {
                                        draft_settings.glow_calm_when_idle = true;
                                    }
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.glow_sync_to_music,
                                        "Sync to Music Beat (WASAPI Audio Loopback)",
                                        None,
                                    );
                                    apple_divider(ui);
                                    glow_style_combo(ui, &mut draft_settings.beat_glow_style);
                                    glow_motion_combo(ui, &mut draft_settings.glow_motion);
                                });
                                apple_glass_card(ui, |ui| {
                                    apple_card_heading(ui, "Colors & Multi-Color Perimeter");
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.glow_multi_color,
                                        "4-Color Spectrum Gradient (vs 2-Tone)",
                                        None,
                                    );
                                    apple_segmented(
                                        ui,
                                        &mut draft_settings.glow_own_colors,
                                        &[
                                            (false, "From Album (4 Vibrant Tones)"),
                                            (true, "Custom Multi-Color Palette"),
                                        ],
                                    );
                                    if !draft_settings.glow_own_colors {
                                        ui.horizontal(|ui| {
                                            apple_caption(ui, "Live Album Spectrum:");
                                            for rgb in [
                                                snap_palette.primary,
                                                snap_palette.secondary,
                                                snap_palette.accent,
                                            ] {
                                                let (sr, _) = ui.allocate_exact_size(
                                                    vec2(18.0, 18.0),
                                                    Sense::hover(),
                                                );
                                                let c = Color32::from_rgb(
                                                    (rgb.r * 255.0) as u8,
                                                    (rgb.g * 255.0) as u8,
                                                    (rgb.b * 255.0) as u8,
                                                );
                                                ui.painter().circle_filled(sr.center(), 8.0, c);
                                                ui.painter().circle_stroke(
                                                    sr.center(),
                                                    8.0,
                                                    Stroke::new(1.0_f32, Color32::from_white_alpha(60)),
                                                );
                                            }
                                            if draft_settings.glow_multi_color {
                                                let q = snap_palette.quaternary;
                                                let (sr, _) = ui.allocate_exact_size(
                                                    vec2(18.0, 18.0),
                                                    Sense::hover(),
                                                );
                                                let c = Color32::from_rgb(
                                                    (q.r * 255.0) as u8,
                                                    (q.g * 255.0) as u8,
                                                    (q.b * 255.0) as u8,
                                                );
                                                ui.painter().circle_filled(sr.center(), 8.0, c);
                                                ui.painter().circle_stroke(
                                                    sr.center(),
                                                    8.0,
                                                    Stroke::new(1.0_f32, Color32::from_white_alpha(60)),
                                                );
                                            }
                                        });
                                    } else {
                                        ui.horizontal_wrapped(|ui| {
                                            rgb_picker(
                                                ui,
                                                "Color 1",
                                                &mut draft_settings.glow_first_rgb,
                                            );
                                            rgb_picker(
                                                ui,
                                                "Color 2",
                                                &mut draft_settings.glow_second_rgb,
                                            );
                                            if draft_settings.glow_multi_color {
                                                rgb_picker(
                                                    ui,
                                                    "Color 3",
                                                    &mut draft_settings.glow_third_rgb,
                                                );
                                                rgb_picker(
                                                    ui,
                                                    "Color 4",
                                                    &mut draft_settings.glow_fourth_rgb,
                                                );
                                            }
                                        });
                                    }
                                    apple_divider(ui);
                                    apple_card_heading(ui, "4-Color Neon Presets");
                                    draw_neon_presets_grid(ui, &mut draft_settings);
                                });
                                apple_glass_card(ui, |ui| {
                                    apple_card_heading(ui, "Shape & Placement");
                                    apple_slider_row(
                                        ui,
                                        "Thickness",
                                        &mut draft_settings.glow_thickness,
                                        4.0..=64.0,
                                        1.0,
                                        "px",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Soft Reach",
                                        &mut draft_settings.glow_soft_reach,
                                        0.15..=1.0,
                                        100.0,
                                        "%",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Brightness",
                                        &mut draft_settings.glow_brightness,
                                        0.1..=2.0,
                                        100.0,
                                        "%",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Corner Radius",
                                        &mut draft_settings.glow_corner_radius,
                                        0.0..=48.0,
                                        1.0,
                                        "px",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Screen Inset",
                                        &mut draft_settings.glow_ring_inset,
                                        0.0..=24.0,
                                        1.0,
                                        "px",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Core Sharpness",
                                        &mut draft_settings.glow_core_sharpness,
                                        0.1..=1.0,
                                        100.0,
                                        "%",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Motion Speed",
                                        &mut draft_settings.live_speed,
                                        0.2..=2.5,
                                        100.0,
                                        "x",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Beat Reaction Strength",
                                        &mut draft_settings.live_reaction,
                                        0.0..=2.0,
                                        100.0,
                                        "%",
                                    );
                                    apple_divider(ui);
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.glow_hug_notch,
                                        "Hug Top Notch / Island Contour",
                                        None,
                                    );
                                    if draft_settings.glow_hug_notch {
                                        apple_slider_row(
                                            ui,
                                            "Notch Cutout Width Fine-Tune",
                                            &mut draft_settings.glow_notch_width_offset,
                                            -40.0..=40.0,
                                            1.0,
                                            "px",
                                        );
                                        apple_slider_row(
                                            ui,
                                            "Notch Cutout Height Fine-Tune",
                                            &mut draft_settings.glow_notch_height_offset,
                                            -20.0..=20.0,
                                            1.0,
                                            "px",
                                        );
                                    }
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.glow_calm_when_idle,
                                        "Keep Calm Glow When Idle",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.glow_all_displays,
                                        "Render on All Monitors",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.glow_on_lock,
                                        "Active on Lock Preview",
                                        None,
                                    );
                                });
                            }
                            TabSection::LiveWallpaper => {
                                apple_glass_card(ui, |ui| {
                                    // Hero Video Wallpaper preview card matching SettingsWindowView.swift
                                    let (hero_r, _) = ui.allocate_exact_size(
                                        vec2(ui.available_width(), 144.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().rect_filled(
                                        hero_r,
                                        12.0,
                                        glass_rgba(12, 11, 18, 175),
                                    );
                                    ui.painter().rect_stroke(
                                        hero_r,
                                        12.0,
                                        Stroke::new(1.0_f32, glass_white(28)),
                                    );
                                    draw_icon(
                                        ui.painter(),
                                        pos2(hero_r.center().x, hero_r.center().y - 14.0),
                                        28.0,
                                        VectorIcon::PlayVideo,
                                        Color32::from_white_alpha(180),
                                    );
                                    let vid_desc = if draft_settings.live_wallpaper_path.is_empty()
                                    {
                                        "Choose an MP4, MOV, or MKV video to run silently behind desktop icons"
                                            .to_string()
                                    } else {
                                        let name = std::path::Path::new(
                                            &draft_settings.live_wallpaper_path,
                                        )
                                        .file_name()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or(&draft_settings.live_wallpaper_path);
                                        format!("{name} · Hardware Media Foundation")
                                    };
                                    ui.painter().text(
                                        pos2(hero_r.center().x, hero_r.center().y + 18.0),
                                        Align2::CENTER_CENTER,
                                        vid_desc,
                                        font_regular(12.2),
                                        Color32::from_white_alpha(205),
                                    );
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        if apple_pill_button(ui, "Choose Video...", true) {
                                            action_choose_video = true;
                                        }
                                        if !draft_settings.live_wallpaper_path.is_empty()
                                            && apple_pill_button(ui, "Clear Video", false)
                                        {
                                            action_clear_video = true;
                                        }
                                    });
                                });
                                apple_glass_card(ui, |ui| {
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.live_wallpaper_enabled,
                                        "Run Custom Video on Desktop Wallpaper",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.live_wallpaper_pause_on_music,
                                        "Fade Out & Auto-Pause Video When Music Plays",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.live_wallpaper_only_fade_with_lyrics,
                                        "Fade Video Only If Synced / Plain Lyrics Exist",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.live_wallpaper_on_lock,
                                        "Also Show Live Video on Lock Preview",
                                        None,
                                    );
                                    apple_divider(ui);
                                    apple_slider_row(
                                        ui,
                                        "Crossfade Duration",
                                        &mut draft_settings.live_wallpaper_fade_secs,
                                        0.2..=2.5,
                                        1.0,
                                        "s",
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Video Loop Speed",
                                        &mut draft_settings.live_wallpaper_loop_speed,
                                        0.25..=2.0,
                                        100.0,
                                        "%",
                                    );
                                });
                            }
                            TabSection::Island => {
                                apple_glass_card(ui, |ui| {
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.island_enabled,
                                        "Enable Top Dynamic Island",
                                        None,
                                    );
                                    apple_card_heading(ui, "Surface");
                                    apple_segmented(
                                        ui,
                                        &mut draft_settings.island_look,
                                        &[(IslandLook::Black, "Black"), (IslandLook::Glass, "Glass")],
                                    );
                                    if draft_settings.island_look == IslandLook::Glass {
                                        apple_slider_row(
                                            ui,
                                            "Glass Dark Tint",
                                            &mut draft_settings.glass_tint,
                                            0.0..=1.0,
                                            100.0,
                                            "%",
                                        );
                                    }
                                    apple_card_heading(ui, "Shape");
                                    apple_segmented(
                                        ui,
                                        &mut draft_settings.island_shape,
                                        &[
                                            (IslandShapeChoice::Classic, "Classic"),
                                            (IslandShapeChoice::Floating, "Floating"),
                                        ],
                                    );
                                    if draft_settings.island_shape == IslandShapeChoice::Floating {
                                        apple_slider_row(
                                            ui,
                                            "Floating Top Gap",
                                            &mut draft_settings.float_gap,
                                            4.0..=28.0,
                                            1.0,
                                            "px",
                                        );
                                    }
                                    apple_slider_row(
                                        ui,
                                        "Island Scale",
                                        &mut draft_settings.island_scale,
                                        0.75..=1.40,
                                        100.0,
                                        "x",
                                    );
                                    apple_divider(ui);
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.island_on_top,
                                        "Float Above Fullscreen Apps",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.simulate_notch,
                                        "Include Notch Contour on Top Edge",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.expand_on_hover,
                                        "Expand on Hover",
                                        None,
                                    );
                                    apple_slider_row(
                                        ui,
                                        "Hover Speed",
                                        &mut draft_settings.hover_speed,
                                        0.08..=1.2,
                                        1.0,
                                        "s",
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.like_button,
                                        "Show Like Button in Island",
                                        None,
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.browser_videos,
                                        "Detect Browser & YouTube Media",
                                        None,
                                    );
                                });
                            }
                            TabSection::Engine => {
                                apple_glass_card(ui, |ui| {
                                    let support_exists = ytm_rs_support_dir().exists();
                                    ui.horizontal(|ui| {
                                        let (dr, _) = ui.allocate_exact_size(
                                            vec2(12.0, 12.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().circle_filled(
                                            dr.center(),
                                            4.8,
                                            if support_exists {
                                                APPLE_GREEN
                                            } else {
                                                Color32::from_rgb(255, 168, 45)
                                            },
                                        );
                                        ui.vertical(|ui| {
                                            apple_card_heading(
                                                ui,
                                                if support_exists {
                                                    "ytm-rs Connected (app.ron + lyrics_cache/*.json.gz)"
                                                } else {
                                                    "ytm-rs Ready (Windows SMTC + LRCLIB active)"
                                                },
                                            );
                                            apple_caption(
                                                ui,
                                                "Matches active sessions from ytm-rs, Chrome/Edge YouTube, Spotify & Apple Music.",
                                            );
                                        });
                                    });
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.ytm_rs_integration,
                                        "Catch Rich Word-Synced Lyrics from ytm-rs Cache",
                                        None,
                                    );
                                });
                                apple_glass_card(ui, |ui| {
                                    apple_card_heading(ui, "Rust + Direct3D 11 GPU Efficiency");
                                    apple_caption(
                                        ui,
                                        "Live video wallpaper runs via hardware Media Foundation and auto-pauses when faded into lyrics. Ambient Ring sleeps at 0 FPS when paused and skips WASAPI loopback overhead unless Beat Sync is explicitly enabled.",
                                    );
                                    apple_card_heading(ui, "Target Frame Rate");
                                    apple_segmented(
                                        ui,
                                        &mut draft_settings.eco_fps,
                                        &[
                                            (30, "Eco 30fps"),
                                            (60, "Smooth 60fps"),
                                            (120, "High 120fps"),
                                        ],
                                    );
                                    apple_toggle_row(
                                        ui,
                                        &mut draft_settings.lyrics_keep_screen_on,
                                        "Keep Display Awake While Lyrics Open",
                                        None,
                                    );
                                    apple_divider(ui);
                                    ui.horizontal(|ui| {
                                        apple_caption(
                                            ui,
                                            "Restore all controls, tray, and shader tunings to defaults.",
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if apple_pill_button(ui, "Reset All Defaults", false)
                                                {
                                                    action_reset_all = true;
                                                }
                                            },
                                        );
                                    });
                                });
                            }
                        });
                });
        });

        let prims = self.egui_ctx.tessellate(out.shapes, dpi);
        self.egui_dx11
            .render(d3d, &rtv, w_px, h_px, dpi, out.textures_delta, prims, None);
        self.surface.present();

        if let Some(sec) = next_tab_click {
            self.select_tab(sec);
        } else if nav_delta < 0 {
            self.go_back();
        } else if nav_delta > 0 {
            self.go_forward();
        }

        // Native window chrome commands (drag / close / minimize / maximize)
        unsafe {
            if action_win_drag {
                let _ = ReleaseCapture();
                let _ = SendMessageW(
                    self.hwnd,
                    WM_NCLBUTTONDOWN,
                    WPARAM(HTCAPTION as usize),
                    LPARAM(0),
                );
            } else if action_win_close {
                let _ = PostMessageW(self.hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            } else if action_win_min {
                let _ = ShowWindow(self.hwnd, SW_MINIMIZE);
            } else if action_win_max {
                let cmd = if IsZoomed(self.hwnd).as_bool() {
                    SW_RESTORE
                } else {
                    SW_MAXIMIZE
                };
                let _ = ShowWindow(self.hwnd, cmd);
            }
        }

        if action_reset_all {
            if let Ok(mut st) = shared.lock() {
                st.reset_all_settings();
            }
        } else if draft_settings != before_settings {
            if let Ok(mut st) = shared.lock() {
                st.settings = draft_settings;
                st.save_settings();
            }
        }
        if let Some(en) = action_toggle_login {
            if let Ok(mut st) = shared.lock() {
                st.set_launch_at_login(en);
            }
        }
        if action_choose_video {
            if let Some(p) = pick_file_dialog(
                "Choose Live Wallpaper Video",
                "Video Files (*.mp4;*.mov;*.mkv;*.m4v)",
                "*.mp4;*.mov;*.mkv;*.m4v",
            ) {
                if let Ok(mut st) = shared.lock() {
                    st.settings.live_wallpaper_path = p;
                    st.settings.live_wallpaper_enabled = true;
                    st.save_settings();
                }
            }
        }
        if action_clear_video {
            if let Ok(mut st) = shared.lock() {
                st.settings.live_wallpaper_path.clear();
                st.save_settings();
            }
        }
        if action_choose_pic {
            if let Some(p) = pick_file_dialog(
                "Choose Picture Instead of Album Cover",
                "Image Files (*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.heic)",
                "*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.heic",
            ) {
                if let Ok(mut st) = shared.lock() {
                    st.settings.custom_cover_path = p;
                    st.settings.custom_cover_enabled = true;
                    st.reload_custom_cover_from_disk();
                    st.save_settings();
                }
            }
        }
        if action_clear_pic {
            if let Ok(mut st) = shared.lock() {
                st.settings.custom_cover_enabled = false;
                st.settings.custom_cover_path.clear();
                st.reload_custom_cover_from_disk();
                st.save_settings();
            }
        }
        if action_create_shortcut {
            let msg = create_desktop_shortcut_for_exe();
            if let Ok(mut st) = shared.lock() {
                st.shortcut_status = msg;
            }
        }
        if action_preview_lock {
            if let Ok(mut st) = shared.lock() {
                st.previewing_lock_screen = true;
            }
        }
    }
}

fn draw_rounded_clip_frame(painter: &egui::Painter, rect: Rect, r: f32) {
    // Crisp Apple glass hairline border around offscreen GPU preview banners
    painter.rect_stroke(
        rect,
        Rounding::same(r),
        Stroke::new(1.0_f32, Color32::from_white_alpha(38)),
    );
}

fn draw_neon_presets_grid(ui: &mut Ui, s: &mut NeedleSettings) {
    let gap = 8.0;
    let cols = 4usize;
    let card_w = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32)
        .floor()
        .max(84.0);
    for row in NEON_PRESETS.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for p in row {
                let selected = s.glow_own_colors
                    && s.glow_first_rgb == p.c1
                    && s.glow_second_rgb == p.c2
                    && s.glow_third_rgb == p.c3
                    && s.glow_fourth_rgb == p.c4;
                let (rect, resp) = ui.allocate_exact_size(vec2(card_w, 30.0), Sense::click());
                if resp.clicked() {
                    s.glow_own_colors = true;
                    s.glow_multi_color = true;
                    s.glow_first_rgb = p.c1;
                    s.glow_second_rgb = p.c2;
                    s.glow_third_rgb = p.c3;
                    s.glow_fourth_rgb = p.c4;
                }
                let bg = if selected {
                    glass_rgba(255, 55, 95, 86)
                } else if resp.hovered() {
                    glass_white(34)
                } else {
                    glass_white(20)
                };
                ui.painter().rect_filled(rect, 9.0, bg);
                ui.painter().rect_stroke(
                    rect,
                    9.0,
                    Stroke::new(
                        1.0_f32,
                        if selected {
                            APPLE_PINK
                        } else {
                            glass_white(22)
                        },
                    ),
                );
                // Multi-stop color capsule pill
                let cap_w = 24.0;
                let seg_w = cap_w / 4.0;
                let cap_l = rect.left() + 8.0;
                let cap_y = rect.center().y - 5.5;
                for (i, hex) in [p.c1, p.c2, p.c3, p.c4].iter().enumerate() {
                    let sr = Rect::from_min_size(
                        pos2(cap_l + i as f32 * seg_w, cap_y),
                        vec2(seg_w + 0.5, 11.0),
                    );
                    let col = hex_to_c32(*hex);
                    ui.painter()
                        .rect_filled(sr, if i == 0 || i == 3 { 4.0 } else { 0.0 }, col);
                }
                ui.painter().text(
                    pos2(rect.left() + 38.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    p.name,
                    FontId::proportional(11.0),
                    Color32::WHITE,
                );
            }
        });
    }
}

fn lyrics_style_grid(ui: &mut Ui, sel: &mut LyricsStyle) {
    let styles = [
        (LyricsStyle::Lines, "Lines", VectorIcon::Lines),
        (LyricsStyle::BigWords, "Big Words", VectorIcon::BigWords),
        (LyricsStyle::Lens, "Lens", VectorIcon::Lens),
        (LyricsStyle::Stars, "Stars", VectorIcon::Sparkles),
        (LyricsStyle::Terminal, "Terminal", VectorIcon::Terminal),
        (LyricsStyle::Chrome, "Chrome", VectorIcon::ChromeDrop),
        (
            LyricsStyle::FlyThrough,
            "Fly-Through",
            VectorIcon::FlyThrough,
        ),
        (LyricsStyle::FlyCamera, "Fly Camera", VectorIcon::FlyCamera),
        (LyricsStyle::Tunnel, "Tunnel", VectorIcon::Tunnel),
        (LyricsStyle::Spiral, "Spiral", VectorIcon::Spiral),
        (LyricsStyle::Globe, "Globe", VectorIcon::Globe),
        (LyricsStyle::Zoom, "Zoom", VectorIcon::ZoomPlus),
        (LyricsStyle::Waveform, "Waveform", VectorIcon::Waveform),
        (LyricsStyle::Collage, "Collage", VectorIcon::Collage),
        (LyricsStyle::EmojiPop, "Emoji Pop", VectorIcon::EmojiPop),
        (LyricsStyle::NeonPulse, "Neon Pulse", VectorIcon::NeonPulse),
        (
            LyricsStyle::StageSpotlight,
            "Spotlight",
            VectorIcon::Spotlight,
        ),
        (
            LyricsStyle::VinylPoetry,
            "Vinyl Poetry",
            VectorIcon::VinylDisc,
        ),
        (
            LyricsStyle::PrismFloat,
            "Prism Float",
            VectorIcon::PrismTriangle,
        ),
    ];
    apple_tile_grid(ui, sel, 5, &styles, false);
}

fn reset_lyrics_motion(s: &mut NeedleSettings) {
    s.lyrics_font_size = 42.0;
    s.lyrics_glow_halo = 0.85;
    s.lyrics_sweep_enabled = true;
    s.lyrics_sweep_intensity = 0.95;
    s.lyrics_motion_blur = 1.05;
    s.lyrics_shutter_angle = 0.72;
    s.lyrics_star_streaks = 0.78;
    s.lyrics_star_flow_speed = 1.0;
    s.lyrics_star_density = 0.72;
    s.lyrics_bokeh_count = 8;
    s.lyrics_third_word_chance = 40;
    s.lyrics_translation_size = 1.0;
    s.lyrics_scatter = 0.58;
    s.lyrics_tilt = 0.40;
    s.lyrics_bounce_enabled = true;
    s.lyrics_bounce_amount = 0.65;
    s.fly_camera_arrival = FlyCameraArrivalMode::RandomSidesToCenter;
    s.fly_camera_behind_lift = 0.24;
    s.fly_camera_behind_opacity = 0.50;
    s.fly_camera_behind_blur = 0.75;
    s.lyrics_pos_x = 0.0;
    s.lyrics_pos_y = 0.0;
    s.lyrics_spread_x = 0.72;
    s.lyrics_spread_y = 0.62;
    s.fly_camera_pass_zoom = 1.25;
    s.cover_bg_blur = 0.32;
    s.cover_bg_brightness = 0.84;
    s.cover_bg_vignette = 0.30;
    s.cover_bg_refraction = 0.35;
}

fn rgb_picker(ui: &mut Ui, label: &str, hex: &mut u32) {
    let mut rgb = [
        ((*hex >> 16) & 0xFF) as u8,
        ((*hex >> 8) & 0xFF) as u8,
        (*hex & 0xFF) as u8,
    ];
    ui.horizontal(|ui| {
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            *hex = (u32::from(rgb[0]) << 16) | (u32::from(rgb[1]) << 8) | u32::from(rgb[2]);
        }
        ui.label(
            egui::RichText::new(label)
                .size(12.2)
                .color(Color32::from_white_alpha(220)),
        );
    });
}

fn arrival_combo(ui: &mut Ui, v: &mut FlyCameraArrivalMode) {
    let items = [
        (
            FlyCameraArrivalMode::RandomSidesToCenter,
            "Random Sides -> Center",
        ),
        (FlyCameraArrivalMode::ZDepthTunnel, "Z-Depth Tunnel"),
        (FlyCameraArrivalMode::WideRandomWings, "Wide Random Wings"),
    ];
    combo_row(ui, "Arrival Direction", v, &items);
}

fn font_preset_combo(ui: &mut Ui, f: &mut LyricsFontPreset) {
    let items = [
        (LyricsFontPreset::RandomMix, "Random Expressive Mix"),
        (LyricsFontPreset::Amsterdam, "Amsterdam (Calligraphy)"),
        (LyricsFontPreset::BeautifulPeople, "Beautiful People"),
        (LyricsFontPreset::BeautyMountains, "Beauty Mountains"),
        (LyricsFontPreset::BiteChocolate, "Bite Chocolate"),
        (LyricsFontPreset::BlackberryJam, "Blackberry Jam"),
        (LyricsFontPreset::BorderWall, "Border Wall"),
        (LyricsFontPreset::DontClickMe, "Don't Click Me"),
        (LyricsFontPreset::SignPainter, "SignPainter"),
        (LyricsFontPreset::SnellRoundhand, "Snell Roundhand"),
        (LyricsFontPreset::Zapfino, "Zapfino"),
        (LyricsFontPreset::DidotBold, "Didot Bold"),
        (LyricsFontPreset::MarkerFelt, "Marker Felt"),
        (LyricsFontPreset::Phosphate, "Phosphate"),
        (LyricsFontPreset::SystemRounded, "Clean Rounded"),
    ];
    combo_row(ui, "Expressive Font", f, &items);
}

fn interlude_combo(ui: &mut Ui, v: &mut InterludeVisualMode) {
    let items = [
        (InterludeVisualMode::CherryBlossom, "Cherry Blossom 🌸"),
        (InterludeVisualMode::ButterflyFlower, "Butterfly & Flower"),
        (InterludeVisualMode::Butterfly, "Butterfly"),
        (InterludeVisualMode::BloomingFlower, "Blooming Flower"),
        (InterludeVisualMode::ClassicNotes, "Music Notes"),
    ];
    combo_row(ui, "No-Lyrics Visual", v, &items);
}

fn live_scene_combo(ui: &mut Ui, label: &str, v: &mut LiveSceneKind) {
    let items = [
        (LiveSceneKind::Aurora, "Aurora"),
        (LiveSceneKind::Silk, "Silk"),
        (LiveSceneKind::Tide, "Tide"),
        (LiveSceneKind::InkBloom, "Ink Bloom"),
        (LiveSceneKind::Kaleidoscope, "Kaleidoscope"),
        (LiveSceneKind::Marble, "Marble"),
        (LiveSceneKind::Meadow, "Meadow"),
        (LiveSceneKind::MoonSea, "Moon Sea"),
        (LiveSceneKind::Rain, "Rain"),
        (LiveSceneKind::Snow, "Snow"),
    ];
    combo_row(ui, label, v, &items);
}

fn clock_font_combo(ui: &mut Ui, v: &mut LockClockFont) {
    let items = [
        (LockClockFont::Breeze, "Breeze"),
        (LockClockFont::Crown, "Crown"),
        (LockClockFont::Fall, "Fall"),
        (LockClockFont::Flow, "Flow"),
        (LockClockFont::Fog, "Fog"),
        (LockClockFont::Gust, "Gust"),
        (LockClockFont::Petal, "Petal"),
    ];
    combo_row(ui, "Clock Typography", v, &items);
}

fn glow_style_combo(ui: &mut Ui, v: &mut BeatGlowStyle) {
    let items = [
        (BeatGlowStyle::NeonRing, "Neon Ring"),
        (BeatGlowStyle::SoftRim, "Soft Rim"),
        (BeatGlowStyle::EdgeAura, "Edge Aura"),
        (BeatGlowStyle::PulseBars, "Pulse Bars"),
        (BeatGlowStyle::CornerBloom, "Corner Bloom"),
        (BeatGlowStyle::PrismRim, "Prism Rim"),
        (BeatGlowStyle::CalmAmbient, "Calm Ambient"),
    ];
    combo_row(ui, "Glow Style", v, &items);
}

fn glow_motion_combo(ui: &mut Ui, v: &mut GlowMotion) {
    let items = [
        (GlowMotion::CalmFlow, "Calm Flow (Recommended)"),
        (GlowMotion::Steady, "Steady"),
        (GlowMotion::Orbit, "Orbit"),
        (GlowMotion::Wave, "Wave"),
        (GlowMotion::Breathe, "Breathe"),
        (GlowMotion::Heartbeat, "Heartbeat"),
        (GlowMotion::Reactive, "Reactive (Audio)"),
    ];
    combo_row(ui, "Smooth Motion", v, &items);
}

fn combo_row<T: PartialEq + Copy>(ui: &mut Ui, label: &str, v: &mut T, items: &[(T, &str)]) {
    let cur = items
        .iter()
        .find(|(p, _)| p == v)
        .map(|x| x.1)
        .unwrap_or("Select");
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(label)
                .size(13.0)
                .color(Color32::from_white_alpha(230)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            egui::ComboBox::from_id_salt(label)
                .selected_text(cur)
                .width(210.0)
                .show_ui(ui, |ui| {
                    for &(p, lbl) in items {
                        ui.selectable_value(v, p, lbl);
                    }
                });
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_glow_preview(
    d3d: &D3dContext,
    rtv: &windows::Win32::Graphics::Direct3D11::ID3D11RenderTargetView,
    w: u32,
    h: u32,
    t_now: f32,
    s: &NeedleSettings,
    palette: &needle_core::types::ColorPalette,
    levels: &needle_core::audio_dsp::AudioLevels,
) {
    let (c1, c2, c3, c4) = if s.glow_own_colors {
        (
            hex_to_f4(s.glow_first_rgb),
            hex_to_f4(s.glow_second_rgb),
            hex_to_f4(s.glow_third_rgb),
            hex_to_f4(s.glow_fourth_rgb),
        )
    } else {
        palette_floats(palette)
    };
    let (nw, nh) = compute_simulated_notch_metrics(s, w as f32);
    let u = LiveUniforms {
        resolution: [w as f32, h as f32],
        time: t_now,
        speed: s.live_speed as f32,
        reaction: s.live_reaction as f32,
        bass: if s.glow_sync_to_music {
            levels.bass
        } else {
            0.0
        },
        mid: if s.glow_sync_to_music {
            levels.mid
        } else {
            0.0
        },
        treble: if s.glow_sync_to_music {
            levels.treble
        } else {
            0.0
        },
        beat_strength: if s.glow_sync_to_music {
            levels.beat_strength
        } else {
            0.0
        },
        scene_kind: 0,
        glow_style: glow_style_index(s.beat_glow_style),
        glow_motion: glow_motion_index(s.glow_motion),
        sync_to_music: if s.glow_sync_to_music { 1 } else { 0 },
        glow_multi_color: if s.glow_multi_color { 1 } else { 0 },
        glow_thickness: (s.glow_thickness as f32 * 0.6).max(4.0),
        glow_brightness: s.glow_brightness as f32,
        glow_soft_reach: s.glow_soft_reach as f32,
        glow_inset: s.glow_ring_inset as f32,
        glow_corner_radius: s.glow_corner_radius as f32,
        glow_core_sharpness: s.glow_core_sharpness as f32,
        glow_master_alpha: if s.beat_glow { 1.0 } else { 0.15 },
        notch_width: nw * 0.6,
        notch_height: nh * 0.7,
        max_glow_dist: 0.0,
        primary_color: c1,
        secondary_color: c2,
        accent_color: c3,
        quaternary_color: c4,
    };
    unsafe {
        d3d.ctx
            .ClearRenderTargetView(rtv, &[0.03, 0.025, 0.04, 1.0]);
    }
    d3d.update_cb(&d3d.cb_160, &u);
    d3d.draw_fullscreen_quad(
        rtv,
        w,
        h,
        &d3d.vs_fullscreen,
        &d3d.ps_glow_rim,
        &d3d.cb_160,
        None,
        true,
        false,
    );
}

fn hex_to_c32(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

pub fn hex_to_f4(hex: u32) -> [f32; 4] {
    [
        ((hex >> 16) & 0xFF) as f32 / 255.0,
        ((hex >> 8) & 0xFF) as f32 / 255.0,
        (hex & 0xFF) as f32 / 255.0,
        1.0,
    ]
}

fn load_egui_tex(ctx: &egui::Context, name: &str, img: &RgbaImage) -> egui::TextureHandle {
    let color = egui::ColorImage::from_rgba_unmultiplied(
        [img.width as usize, img.height as usize],
        &img.pixels,
    );
    ctx.load_texture(name, color, egui::TextureOptions::LINEAR)
}

fn truncate_chars(s: &str, max_len: usize) -> String {
    let mut out: String = s.chars().take(max_len).collect();
    if s.chars().count() > max_len {
        out.push_str("...");
    }
    out
}

#[allow(dead_code)]
fn _unused(_: HashSet<String>, _: AppState, _: Pos2, _: FontId) {
    let _ = truncate_chars("", 0);
}
