use crate::gfx_d3d11::{
    live_scene_index, palette_floats, CoverGlassUniforms, D3dContext, EguiRendererDx11,
    FlyWordUniforms, LiveUniforms, LyricsUniforms,
};
use crate::glyph_atlas::FlyGlyphAtlas;
use crate::win_state::AppState;
use needle_core::lyrics::{compute_lyric_frame, LyricsDocument};
use needle_core::lyrics_fx::{
    compute_fly_camera_mode_nodes, compute_fly_camera_nodes, compute_interlude_kinematics,
    FlyCameraNode, FlyWordChunk,
};
use needle_core::types::{
    ColorPalette, DesktopStyle, InterludeVisualMode, LyricsBackdropMode, LyricsStyle,
    LyricsTextColorMode, NeedleSettings,
};
use std::f32::consts::TAU;
use std::time::Instant;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11RenderTargetView, ID3D11ShaderResourceView, D3D11_VIEWPORT,
};

pub struct LyricsStageRenderer {
    pub atlas: FlyGlyphAtlas,
    pub egui_ctx: egui::Context,
    pub egui_dx11: EguiRendererDx11,
    started_at: Instant,
    video_tex_id: Option<egui::TextureId>,
}

impl LyricsStageRenderer {
    pub fn new(d3d: &D3dContext) -> windows::core::Result<Self> {
        let atlas = FlyGlyphAtlas::new(d3d)?;
        let egui_ctx = egui::Context::default();
        configure_egui_fonts(&egui_ctx);
        Ok(Self {
            atlas,
            egui_ctx,
            egui_dx11: EguiRendererDx11::new(),
            started_at: Instant::now(),
            video_tex_id: None,
        })
    }

    pub fn trim_for_track(&mut self) {
        self.atlas.trim_for_track_change();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_desktop_canvas(
        &mut self,
        d3d: &D3dContext,
        rtv: &ID3D11RenderTargetView,
        w_px: u32,
        h_px: u32,
        dpi: f32,
        st: &AppState,
        video_srv: Option<&ID3D11ShaderResourceView>,
    ) {
        let alpha = st.crossfade_plan.desktop_lyrics_alpha as f32;
        let video_alpha = st.crossfade_plan.live_video_alpha as f32;
        let t_now = self.started_at.elapsed().as_secs_f32();
        let (c1, c2, c3, c4) = palette_floats(&st.palette);

        unsafe {
            d3d.ctx.ClearRenderTargetView(rtv, &[0.0, 0.0, 0.0, 0.0]);
        }

        // 1. Live Video Wallpaper layer (`IMFMediaEngine` GPU frame)
        let desk_op = st.settings.desktop_opacity as f32;
        let has_vid_frame = video_alpha > 0.01 && video_srv.is_some();
        if let Some(vsrv) = video_srv.filter(|_| video_alpha > 0.01) {
            let vid_bright = if alpha > 0.01 {
                desk_op
            } else {
                video_alpha * desk_op
            };
            let u = CoverGlassUniforms {
                resolution: [w_px as f32, h_px as f32],
                time: t_now,
                blur_amount: 0.0,
                brightness: vid_bright,
                vignette_amount: 0.0,
                refraction_strength: 0.0,
                _pad0: 0.0,
            };
            d3d.update_cb(&d3d.cb_160, &u);
            d3d.draw_fullscreen_quad(
                rtv,
                w_px,
                h_px,
                &d3d.vs_cover,
                &d3d.ps_video_wallpaper,
                &d3d.cb_160,
                Some(vsrv),
                true,
                false,
            );
        }

        if alpha <= 0.01 {
            return;
        }

        // 2. Desktop style backdrop (Lyrics/Aura/Live/Cover/Turntable/Sleeve)
        let backdrop = match st.settings.desktop_style {
            DesktopStyle::Live => LyricsBackdropMode::Live,
            DesktopStyle::Aura | DesktopStyle::Turntable | DesktopStyle::Sleeve => {
                LyricsBackdropMode::Aura
            }
            DesktopStyle::Lyrics => st.settings.lyrics_backdrop,
        };
        let elapsed = st.continuous_position_secs();
        let backdrop_fade = if has_vid_frame && alpha < 0.99 {
            Some(alpha)
        } else {
            None
        };
        self.render_backdrop(
            d3d,
            rtv,
            w_px,
            h_px,
            st,
            backdrop,
            t_now,
            c1,
            c2,
            c3,
            c4,
            backdrop_fade,
        );

        // 3. Desktop mode foreground (`Lyrics` vs `Turntable`/`Sleeve`)
        let is_playing = st
            .current_track
            .as_ref()
            .map(|t| t.is_playing)
            .unwrap_or(false);
        let chunks = &st.fly_chunks;
        let uses_fly_gpu = matches!(
            st.settings.lyrics_style,
            LyricsStyle::FlyCamera
                | LyricsStyle::FlyThrough
                | LyricsStyle::BigWords
                | LyricsStyle::Zoom
        ) && st.settings.desktop_style == DesktopStyle::Lyrics
            && st
                .lyrics_doc
                .as_ref()
                .map(|d| d.is_synced && !d.is_instrumental && !d.lines.is_empty())
                .unwrap_or(false);

        if uses_fly_gpu && !chunks.is_empty() {
            self.render_fly_gpu_words(
                d3d,
                rtv,
                w_px,
                h_px,
                dpi,
                &st.settings,
                &st.palette,
                chunks,
                elapsed,
                false,
                false,
                true,
                t_now,
            );
        }

        // 4. Vector / HUD / Non-GPU lyric styles / Turntable / Sleeve / Interludes / Translations via Egui Painter
        self.render_overlay_egui(
            d3d,
            rtv,
            w_px,
            h_px,
            dpi,
            st,
            t_now,
            elapsed,
            uses_fly_gpu,
            is_playing,
            false,
            true,
            alpha,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_lyrics_stage_into(
        &mut self,
        d3d: &D3dContext,
        rtv: &ID3D11RenderTargetView,
        w_px: u32,
        h_px: u32,
        dpi: f32,
        st: &AppState,
        is_compact: bool,
        is_lock: bool,
    ) {
        let t_now = self.started_at.elapsed().as_secs_f32();
        let (c1, c2, c3, c4) = palette_floats(&st.palette);
        let backdrop = if is_compact {
            LyricsBackdropMode::Aura
        } else {
            st.settings.lyrics_backdrop
        };
        let is_playing = st
            .current_track
            .as_ref()
            .map(|t| t.is_playing)
            .unwrap_or(false);

        self.render_backdrop(
            d3d, rtv, w_px, h_px, st, backdrop, t_now, c1, c2, c3, c4, None,
        );

        let elapsed = if is_compact && (!is_playing || st.lyrics_doc.is_none()) {
            (t_now as f64) % 9.4
        } else {
            st.continuous_position_secs()
        };
        let chunks = &st.fly_chunks;
        let has_preview_chunks = is_compact && !chunks.is_empty();
        let uses_fly_gpu = matches!(
            st.settings.lyrics_style,
            LyricsStyle::FlyCamera
                | LyricsStyle::FlyThrough
                | LyricsStyle::BigWords
                | LyricsStyle::Zoom
        ) && (has_preview_chunks
            || st
                .lyrics_doc
                .as_ref()
                .map(|d| d.is_synced && !d.is_instrumental && !d.lines.is_empty())
                .unwrap_or(false));

        if uses_fly_gpu && !chunks.is_empty() {
            self.render_fly_gpu_words(
                d3d,
                rtv,
                w_px,
                h_px,
                dpi,
                &st.settings,
                &st.palette,
                chunks,
                elapsed,
                is_compact,
                is_lock,
                false,
                t_now,
            );
        }

        self.render_overlay_egui(
            d3d,
            rtv,
            w_px,
            h_px,
            dpi,
            st,
            t_now,
            elapsed,
            uses_fly_gpu,
            is_playing,
            is_compact,
            false,
            1.0,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn render_backdrop(
        &self,
        d3d: &D3dContext,
        rtv: &ID3D11RenderTargetView,
        w_px: u32,
        h_px: u32,
        st: &AppState,
        backdrop: LyricsBackdropMode,
        t_now: f32,
        c1: [f32; 4],
        c2: [f32; 4],
        c3: [f32; 4],
        c4: [f32; 4],
        blend_factor_alpha: Option<f32>,
    ) {
        match backdrop {
            LyricsBackdropMode::Black => {
                if let Some(a) = blend_factor_alpha {
                    let u = CoverGlassUniforms {
                        resolution: [w_px as f32, h_px as f32],
                        time: t_now,
                        blur_amount: 0.0,
                        brightness: 0.0,
                        vignette_amount: 0.0,
                        refraction_strength: 0.0,
                        _pad0: 0.0,
                    };
                    d3d.update_cb(&d3d.cb_160, &u);
                    d3d.draw_fullscreen_quad_blended(
                        rtv,
                        w_px,
                        h_px,
                        &d3d.vs_cover,
                        &d3d.ps_video_wallpaper,
                        &d3d.cb_160,
                        Some(&d3d.blank_srv),
                        Some(a),
                        false,
                        false,
                    );
                } else {
                    unsafe {
                        d3d.ctx.ClearRenderTargetView(rtv, &[0.0, 0.0, 0.0, 1.0]);
                    }
                }
            }
            LyricsBackdropMode::White => {
                if let Some(a) = blend_factor_alpha {
                    let u = CoverGlassUniforms {
                        resolution: [w_px as f32, h_px as f32],
                        time: t_now,
                        blur_amount: 0.0,
                        brightness: 0.96,
                        vignette_amount: 0.0,
                        refraction_strength: 0.0,
                        _pad0: 0.0,
                    };
                    d3d.update_cb(&d3d.cb_160, &u);
                    d3d.draw_fullscreen_quad_blended(
                        rtv,
                        w_px,
                        h_px,
                        &d3d.vs_cover,
                        &d3d.ps_video_wallpaper,
                        &d3d.cb_160,
                        Some(&d3d.blank_srv),
                        Some(a),
                        false,
                        false,
                    );
                } else {
                    unsafe {
                        d3d.ctx.ClearRenderTargetView(rtv, &[0.96, 0.96, 0.96, 1.0]);
                    }
                }
            }
            LyricsBackdropMode::Cover => {
                if let Some(ref srv) = d3d.artwork_srv {
                    let u = CoverGlassUniforms {
                        resolution: [w_px as f32, h_px as f32],
                        time: t_now,
                        blur_amount: st.settings.cover_bg_blur as f32,
                        brightness: st.settings.cover_bg_brightness as f32,
                        vignette_amount: st.settings.cover_bg_vignette as f32,
                        refraction_strength: st.settings.cover_bg_refraction as f32,
                        _pad0: 0.0,
                    };
                    d3d.update_cb(&d3d.cb_160, &u);
                    d3d.draw_fullscreen_quad_blended(
                        rtv,
                        w_px,
                        h_px,
                        &d3d.vs_cover,
                        &d3d.ps_cover_glass,
                        &d3d.cb_160,
                        Some(srv),
                        blend_factor_alpha,
                        false,
                        false,
                    );
                } else {
                    unsafe {
                        d3d.ctx.ClearRenderTargetView(rtv, &[0.03, 0.03, 0.05, 1.0]);
                    }
                }
            }
            LyricsBackdropMode::Live => {
                let u = LiveUniforms {
                    resolution: [w_px as f32, h_px as f32],
                    time: t_now,
                    speed: st.settings.live_speed as f32,
                    reaction: st.settings.live_reaction as f32,
                    bass: st.audio_levels.bass,
                    mid: st.audio_levels.mid,
                    treble: st.audio_levels.treble,
                    beat_strength: st.audio_levels.beat_strength,
                    scene_kind: live_scene_index(st.settings.live_scene),
                    glow_style: 0,
                    glow_motion: 0,
                    sync_to_music: if st.settings.glow_sync_to_music { 1 } else { 0 },
                    glow_multi_color: 1,
                    glow_thickness: 12.0,
                    glow_brightness: 1.0,
                    glow_soft_reach: 0.5,
                    glow_inset: 0.0,
                    glow_corner_radius: 16.0,
                    glow_core_sharpness: 0.5,
                    glow_master_alpha: 1.0,
                    notch_width: 0.0,
                    notch_height: 0.0,
                    max_glow_dist: 0.0,
                    primary_color: c1,
                    secondary_color: c2,
                    accent_color: c3,
                    quaternary_color: c4,
                };
                d3d.update_cb(&d3d.cb_160, &u);
                d3d.draw_fullscreen_quad_blended(
                    rtv,
                    w_px,
                    h_px,
                    &d3d.vs_fullscreen,
                    &d3d.ps_live_scene,
                    &d3d.cb_160,
                    None,
                    blend_factor_alpha,
                    false,
                    false,
                );
            }
            LyricsBackdropMode::Aura => {
                let u = LyricsUniforms {
                    resolution: [w_px as f32, h_px as f32],
                    time: t_now,
                    progress: st.lyric_frame.line_progress as f32,
                    bass: st.audio_levels.bass,
                    beat_strength: st.audio_levels.beat_strength,
                    particle_density: if st.settings.lyrics_floating_elements {
                        st.settings.lyrics_star_density as f32
                    } else {
                        (st.settings.lyrics_star_density as f32).min(0.35)
                    },
                    scatter_amount: st.settings.lyrics_scatter as f32,
                    rush_factor: st.rush_factor,
                    star_streaks: st.settings.lyrics_star_streaks as f32,
                    warp_travel: st.star_travel,
                    star_flow_speed: st.settings.lyrics_star_flow_speed as f32,
                    primary_color: c1,
                    secondary_color: c2,
                    accent_color: c3,
                    quaternary_color: c4,
                };
                d3d.update_cb(&d3d.cb_160, &u);
                d3d.draw_fullscreen_quad_blended(
                    rtv,
                    w_px,
                    h_px,
                    &d3d.vs_lyrics,
                    &d3d.ps_lyrics_backdrop,
                    &d3d.cb_160,
                    None,
                    blend_factor_alpha,
                    false,
                    false,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_fly_gpu_words(
        &mut self,
        d3d: &D3dContext,
        rtv: &ID3D11RenderTargetView,
        w_px: u32,
        h_px: u32,
        dpi: f32,
        settings: &NeedleSettings,
        palette: &ColorPalette,
        chunks: &[FlyWordChunk],
        elapsed: f64,
        is_compact: bool,
        is_lock: bool,
        is_wallpaper: bool,
        t_now: f32,
    ) {
        let w = (w_px as f32 / dpi.max(0.5)).max(32.0);
        let h = (h_px as f32 / dpi.max(0.5)).max(32.0);
        let cx = w * (0.5 + settings.lyrics_pos_x as f32);
        let cy = h
            * (if is_lock {
                0.45
            } else if settings.lyrics_style == LyricsStyle::FlyCamera {
                0.52
            } else {
                0.50
            } + settings.lyrics_pos_y as f32);

        let hero_base_pt = if is_compact {
            28.0
        } else if is_wallpaper {
            (settings.lyrics_font_size as f32 * 1.85).max(62.0)
        } else {
            (settings.lyrics_font_size as f32 * 1.32).max(46.0)
        };

        let scatter = if settings.lyrics_style == LyricsStyle::BigWords {
            settings.lyrics_scatter * 0.35
        } else {
            settings.lyrics_scatter
        };
        let bounce = if settings.lyrics_bounce_enabled {
            settings.lyrics_bounce_amount
        } else {
            0.0
        };

        let nodes: Vec<FlyCameraNode> = if settings.lyrics_style == LyricsStyle::FlyCamera {
            compute_fly_camera_mode_nodes(
                chunks,
                elapsed,
                scatter,
                settings.lyrics_tilt,
                settings.lyrics_motion_blur,
                bounce,
                settings.fly_camera_arrival,
                settings.fly_camera_behind_lift,
                settings.fly_camera_behind_opacity,
                settings.fly_camera_behind_blur,
                settings.fly_camera_pass_zoom,
                settings.lyrics_spread_x,
                settings.lyrics_spread_y,
                settings.lyrics_shutter_angle,
                settings.lyrics_third_word_chance,
            )
        } else {
            compute_fly_camera_nodes(
                chunks,
                elapsed,
                scatter,
                settings.lyrics_tilt,
                settings.lyrics_motion_blur,
                bounce,
                settings.lyrics_spread_x,
                settings.lyrics_spread_y,
                settings.lyrics_shutter_angle,
                settings.lyrics_third_word_chance,
            )
        };

        let (hero_col, muted_col, bloom_col) = resolve_fly_colors(settings, palette);
        let halo_strength = if settings.lyrics_backdrop == LyricsBackdropMode::White {
            0.0
        } else {
            settings.lyrics_glow_halo as f32
        };

        let raster_pt = if is_compact { 50.0 } else { 66.0 };
        let scale_mult = hero_base_pt / raster_pt;

        // Pre-warm all needed glyphs BEFORE binding D3D11 render targets & fly shaders,
        // because Direct2D rasterization alters D3D11 immediate context pipeline state.
        for node in &nodes {
            if node.opacity <= 0.01 {
                continue;
            }
            let between = if settings.lyrics_emoji_mix {
                node.between_emoji.as_str()
            } else {
                ""
            };
            let trailing = if settings.lyrics_emoji_mix {
                node.trailing_emoji.as_str()
            } else {
                ""
            };
            self.atlas.prepare_glyph(
                d3d,
                &node.text,
                between,
                trailing,
                settings.lyrics_font,
                node.font_variant,
                raster_pt,
            );
        }

        unsafe {
            let vp = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: w_px as f32,
                Height: h_px as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            d3d.ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            d3d.ctx.RSSetViewports(Some(&[vp]));
            d3d.ctx.RSSetState(&d3d.raster_nocull);
            d3d.ctx
                .OMSetBlendState(&d3d.blend_premul, None, 0xFFFF_FFFF);
            d3d.ctx.IASetInputLayout(None);
            d3d.ctx
                .IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            d3d.ctx.VSSetShader(&d3d.vs_fly_word, None);
            d3d.ctx.PSSetShader(&d3d.ps_fly_word, None);
            d3d.ctx
                .PSSetSamplers(0, Some(&[Some(d3d.samp_border_zero.clone())]));
        }

        // Bokeh particles controlled by `lyrics_bokeh_count`
        if settings.lyrics_floating_elements && !is_compact {
            let count = settings.lyrics_bokeh_count.min(24);
            let rush_boost = nodes.first().map(|n| n.rush_factor as f32).unwrap_or(0.0);
            for idx in 0..count {
                let seed = idx as f32;
                let phase = (t_now * (0.28 + 0.07 * (seed * 1.9).sin()) + seed * 0.37) % 1.0;
                let dz = (1.6 - phase * 1.4).max(0.18);
                let sx = (seed * 4.13).sin() * 0.28 / dz;
                let sy = (seed * 2.71).cos() * 0.24 / dz;
                let orb_r = (10.0 + 14.0 * (0.5 + 0.5 * (seed * 3.1).cos())) / dz;
                let fade = (phase * std::f32::consts::PI).sin() * (0.12 + 0.14 * rush_boost);
                let u = FlyWordUniforms {
                    center: [cx + sx * w, cy + sy * h],
                    half_size: [orb_r, orb_r],
                    glyph_half_size: [orb_r, orb_r],
                    viewport: [w, h],
                    uv_bounds: [0.0, 0.0, 1.0, 1.0],
                    vel_screen: [0.0, 0.0],
                    _pad0: [0.0, 0.0],
                    hero_color: hero_col,
                    muted_color: muted_col,
                    bloom_color: bloom_col,
                    angle_rad: 0.0,
                    blur_radius: 0.0,
                    vel_scale: 0.0,
                    alpha: fade,
                    hero_mix: 0.0,
                    glow_halo: 0.0,
                    is_bokeh: 1.0,
                    tex_per_pt: 1.0,
                    sweep_progress: 0.0,
                    sweep_intensity: 0.0,
                    _pad_sweep0: 0.0,
                    _pad_sweep1: 0.0,
                };
                d3d.update_cb(&d3d.cb_160, &u);
                unsafe {
                    d3d.ctx
                        .VSSetConstantBuffers(0, Some(&[Some(d3d.cb_160.clone())]));
                    d3d.ctx
                        .PSSetConstantBuffers(0, Some(&[Some(d3d.cb_160.clone())]));
                    d3d.ctx
                        .PSSetShaderResources(0, Some(&[Some(d3d.blank_srv.clone())]));
                    d3d.ctx.Draw(4, 0);
                }
            }
        }

        for node in nodes {
            if node.opacity <= 0.01 {
                continue;
            }
            let between = if settings.lyrics_emoji_mix {
                node.between_emoji.as_str()
            } else {
                ""
            };
            let trailing = if settings.lyrics_emoji_mix {
                node.trailing_emoji.as_str()
            } else {
                ""
            };
            let Some(entry) = self.atlas.glyph(
                d3d,
                &node.text,
                between,
                trailing,
                settings.lyrics_font,
                node.font_variant,
                raster_pt,
            ) else {
                continue;
            };

            let node_scale = node.scale as f32 * scale_mult;
            let g_half = [
                entry.size_pt[0] * 0.5 * node_scale,
                entry.size_pt[1] * 0.5 * node_scale,
            ];
            let vx = node.vel_x_norm as f32 * w;
            let vy = node.vel_y_norm as f32 * h;
            let vel_len = vx.hypot(vy);
            let pad_margin =
                (vel_len * 1.35 + node.blur_radius as f32 * 2.8 + 32.0).clamp(22.0, 260.0);
            let q_half = [g_half[0] + pad_margin, g_half[1] + pad_margin];
            let rx = q_half[0] / g_half[0].max(1.0);
            let ry = q_half[1] / g_half[1].max(1.0);

            let u = FlyWordUniforms {
                center: [
                    cx + node.offset_x_norm as f32 * w,
                    cy + node.offset_y_norm as f32 * h,
                ],
                half_size: q_half,
                glyph_half_size: g_half,
                viewport: [w, h],
                uv_bounds: [
                    0.5 - 0.5 * rx,
                    0.5 - 0.5 * ry,
                    0.5 + 0.5 * rx,
                    0.5 + 0.5 * ry,
                ],
                vel_screen: [vx, vy],
                _pad0: [0.0, 0.0],
                hero_color: hero_col,
                muted_color: muted_col,
                bloom_color: bloom_col,
                angle_rad: (node.tilt_deg as f32) * std::f32::consts::PI / 180.0,
                blur_radius: node.blur_radius as f32,
                vel_scale: (node.vel_scale as f32) / (node.scale as f32).max(0.1),
                alpha: node.opacity as f32,
                hero_mix: node.hero_mix as f32,
                glow_halo: halo_strength,
                is_bokeh: 0.0,
                tex_per_pt: entry.tex_per_pt / (node.scale as f32 * scale_mult).max(0.2),
                sweep_progress: node.word_progress as f32,
                sweep_intensity: if settings.lyrics_sweep_enabled {
                    settings.lyrics_sweep_intensity as f32
                } else {
                    0.0
                },
                _pad_sweep0: 0.0,
                _pad_sweep1: 0.0,
            };
            d3d.update_cb(&d3d.cb_160, &u);
            unsafe {
                d3d.ctx
                    .VSSetConstantBuffers(0, Some(&[Some(d3d.cb_160.clone())]));
                d3d.ctx
                    .PSSetConstantBuffers(0, Some(&[Some(d3d.cb_160.clone())]));
                d3d.ctx
                    .PSSetShaderResources(0, Some(&[Some(entry.srv.clone())]));
                d3d.ctx.Draw(4, 0);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_overlay_egui(
        &mut self,
        d3d: &D3dContext,
        rtv: &ID3D11RenderTargetView,
        w_px: u32,
        h_px: u32,
        dpi: f32,
        st: &AppState,
        t_now: f32,
        elapsed: f64,
        fly_gpu_drew: bool,
        is_playing: bool,
        is_compact: bool,
        is_wallpaper: bool,
        master_alpha: f32,
    ) {
        let w = (w_px as f32 / dpi.max(0.5)).max(1.0);
        let h = (h_px as f32 / dpi.max(0.5)).max(1.0);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(w, h),
            )),
            time: Some(t_now as f64),
            ..Default::default()
        };

        let out = self.egui_ctx.run(raw, |ctx| {
            ctx.set_pixels_per_point(dpi.max(0.5));
            let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("lyrics_hud"));
            let painter = ctx.layer_painter(layer);
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
            let center = rect.center();

            let (hero_col, _, bloom_col) = resolve_fly_colors(&st.settings, &st.palette);
            let accent = to_color32(bloom_col, master_alpha);
            let fg = to_color32(hero_col, master_alpha);

            if is_wallpaper
                && matches!(
                    st.settings.desktop_style,
                    DesktopStyle::Turntable | DesktopStyle::Sleeve
                )
            {
                let disc_r = (h * 0.20).clamp(80.0, 165.0);
                let disc_c = egui::pos2(center.x, center.y - 30.0);
                if st.settings.desktop_style == DesktopStyle::Turntable {
                    painter.circle_filled(
                        disc_c,
                        disc_r,
                        egui::Color32::from_rgba_unmultiplied(
                            18,
                            18,
                            22,
                            (240.0 * master_alpha) as u8,
                        ),
                    );
                    let spin = if is_playing { t_now * 1.4 } else { 0.0 };
                    for r_frac in [0.85, 0.72, 0.58, 0.44] {
                        painter.circle_stroke(
                            disc_c,
                            disc_r * r_frac,
                            egui::Stroke::new(1.2_f32, egui::Color32::from_white_alpha(28)),
                        );
                    }
                    painter.circle_filled(disc_c, disc_r * 0.34, accent);
                    let arm_end = egui::pos2(
                        disc_c.x + disc_r * 0.72 * spin.cos(),
                        disc_c.y + disc_r * 0.72 * spin.sin(),
                    );
                    painter.line_segment(
                        [disc_c, arm_end],
                        egui::Stroke::new(2.0_f32, egui::Color32::from_white_alpha(70)),
                    );
                } else {
                    let s = disc_r * 1.85;
                    let card = egui::Rect::from_center_size(disc_c, egui::vec2(s, s));
                    painter.rect_filled(card, 20.0, accent.gamma_multiply(0.32));
                    painter.rect_stroke(
                        card,
                        20.0,
                        egui::Stroke::new(1.5_f32, fg.gamma_multiply(0.35)),
                    );
                }
                if let Some(ref trk) = st.current_track {
                    painter.text(
                        egui::pos2(center.x, disc_c.y + disc_r + 34.0),
                        egui::Align2::CENTER_CENTER,
                        &trk.title,
                        egui::FontId::proportional(24.0),
                        fg,
                    );
                    painter.text(
                        egui::pos2(center.x, disc_c.y + disc_r + 64.0),
                        egui::Align2::CENTER_CENTER,
                        &trk.artist,
                        egui::FontId::proportional(15.0),
                        fg.gamma_multiply(0.72),
                    );
                }
            }

            // Lyrics / Interlude overlays
            if let Some(ref doc) = st.lyrics_doc {
                if doc.is_instrumental || doc.lines.is_empty() {
                    draw_interlude(
                        &painter,
                        rect,
                        t_now,
                        st.audio_levels.bass,
                        st.settings.lyrics_interlude_visual,
                        fg,
                        accent,
                        is_compact,
                    );
                } else if fly_gpu_drew {
                    // Render translations / romanizations or break visuals over Fly GPU lyrics
                    let frame = compute_lyric_frame(doc, elapsed);
                    let active_idx = frame.active_line_index.unwrap_or(0) as usize;
                    let active_line = doc.lines.get(active_idx);
                    if frame.is_instrumental_break
                        || active_line.map(|l| l.is_instrumental).unwrap_or(false)
                    {
                        draw_interlude(
                            &painter,
                            rect,
                            t_now,
                            st.audio_levels.bass,
                            st.settings.lyrics_interlude_visual,
                            fg,
                            accent,
                            is_compact,
                        );
                    } else if let Some(line) = active_line {
                        let t_scale = st.settings.lyrics_translation_size.clamp(0.65, 1.60) as f32;
                        let font_sz = (if is_wallpaper { 18.0 } else { 13.0 }) * t_scale;
                        let mut y_bot = h - if is_wallpaper { 84.0 } else { 28.0 };
                        if st.settings.lyrics_show_translations {
                            if let Some(ref tr) = line.translation {
                                painter.text(
                                    egui::pos2(center.x, y_bot),
                                    egui::Align2::CENTER_CENTER,
                                    tr,
                                    egui::FontId::proportional(font_sz),
                                    accent.gamma_multiply(0.92),
                                );
                                y_bot -= font_sz + 6.0;
                            }
                        }
                        if st.settings.lyrics_show_romanization {
                            if let Some(ref rom) = line.romanization {
                                painter.text(
                                    egui::pos2(center.x, y_bot),
                                    egui::Align2::CENTER_CENTER,
                                    rom,
                                    egui::FontId::proportional(font_sz),
                                    fg.gamma_multiply(0.76),
                                );
                            }
                        }
                    }
                } else {
                    // Non-Fly GPU styles (`Lines`, `Lens`, `Stars`, `Terminal`, `Chrome`, `Tunnel`, `Spiral`, `Globe`, `Waveform`, `Collage`, `EmojiPop`, `NeonPulse`, `Spotlight`, `VinylPoetry`, `PrismFloat`, or plain lyrics)
                    draw_styled_lyrics_fallback(
                        &painter,
                        rect,
                        doc,
                        st,
                        elapsed,
                        t_now,
                        fg,
                        accent,
                        is_compact,
                        is_wallpaper,
                    );
                }
            } else if st.current_track.is_some() {
                draw_interlude(
                    &painter,
                    rect,
                    t_now,
                    st.audio_levels.bass,
                    st.settings.lyrics_interlude_visual,
                    fg,
                    accent,
                    is_compact,
                );
            } else if !is_compact && !is_wallpaper {
                painter.text(
                    center,
                    egui::Align2::CENTER_CENTER,
                    "Play a song in ytm-rs, YouTube, Spotify, or Apple Music",
                    egui::FontId::proportional(15.0),
                    fg.gamma_multiply(0.75),
                );
            }
        });

        let prims = self.egui_ctx.tessellate(out.shapes, dpi.max(0.5));
        self.egui_dx11.render(
            d3d,
            rtv,
            w_px,
            h_px,
            dpi.max(0.5),
            out.textures_delta,
            prims,
            None,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_interlude(
    painter: &egui::Painter,
    rect: egui::Rect,
    t_now: f32,
    bass: f32,
    mode: InterludeVisualMode,
    fg: egui::Color32,
    accent: egui::Color32,
    is_compact: bool,
) {
    let ik = compute_interlude_kinematics(t_now as f64, bass);
    let c = rect.center();
    let sc = if is_compact { 0.65 } else { 1.0 };

    match mode {
        InterludeVisualMode::CherryBlossom => {
            let pulse = 1.0 + 0.08 * (t_now * 2.2).sin() + (ik.flower_bloom as f32 - 0.8) * 0.25;
            painter.circle_filled(
                c,
                46.0 * sc * pulse,
                egui::Color32::from_rgba_unmultiplied(255, 165, 195, 58),
            );
            painter.text(
                c,
                egui::Align2::CENTER_CENTER,
                "🌸",
                egui::FontId::proportional(54.0 * sc * pulse),
                fg,
            );
        }
        InterludeVisualMode::Butterfly | InterludeVisualMode::ButterflyFlower => {
            let fl_c = egui::pos2(c.x - 24.0 * sc, c.y + 12.0 * sc);
            for k in 0..6 {
                let a = (k as f32) * TAU / 6.0 + (ik.flower_rotate_deg as f32).to_radians();
                let p = egui::pos2(fl_c.x + a.cos() * 14.0 * sc, fl_c.y + a.sin() * 14.0 * sc);
                painter.circle_filled(p, 9.0 * sc, accent.gamma_multiply(0.55));
            }
            let bx = c.x + (ik.butterfly_x_norm as f32) * rect.width() * 0.35;
            let by = c.y + (ik.butterfly_y_norm as f32) * rect.height() * 0.30;
            painter.text(
                egui::pos2(bx, by),
                egui::Align2::CENTER_CENTER,
                "🦋",
                egui::FontId::proportional(38.0 * sc),
                fg,
            );
        }
        InterludeVisualMode::BloomingFlower => {
            let rot = (ik.flower_rotate_deg as f32).to_radians();
            for k in 0..8 {
                let a = rot + (k as f32) * TAU / 8.0;
                let r = 24.0 * sc * (ik.flower_bloom as f32);
                painter.circle_filled(
                    egui::pos2(c.x + a.cos() * r, c.y + a.sin() * r),
                    12.0 * sc,
                    accent.gamma_multiply(0.5),
                );
            }
            painter.circle_filled(c, 10.0 * sc, fg);
        }
        InterludeVisualMode::ClassicNotes => {
            painter.text(
                c,
                egui::Align2::CENTER_CENTER,
                "🎵  🎶",
                egui::FontId::proportional(40.0 * sc),
                accent,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_styled_lyrics_fallback(
    painter: &egui::Painter,
    rect: egui::Rect,
    doc: &LyricsDocument,
    st: &AppState,
    elapsed: f64,
    t_now: f32,
    fg: egui::Color32,
    accent: egui::Color32,
    is_compact: bool,
    is_wallpaper: bool,
) {
    let c = rect.center();
    let s = &st.settings;
    let base_pt = if is_compact {
        18.0
    } else if is_wallpaper {
        (s.lyrics_font_size as f32 * 1.15).max(38.0)
    } else {
        s.lyrics_font_size as f32
    };

    if !doc.is_synced {
        let mid_y = c.y;
        let line_h = base_pt * 1.35;
        let total = doc.lines.len().min(12);
        let start_y = mid_y - (total as f32 * line_h) * 0.45;
        for (i, line) in doc.lines.iter().take(12).enumerate() {
            painter.text(
                egui::pos2(c.x, start_y + i as f32 * line_h),
                egui::Align2::CENTER_CENTER,
                &line.text,
                egui::FontId::proportional(base_pt * 0.70),
                fg.gamma_multiply(0.86),
            );
        }
        return;
    }

    let frame = compute_lyric_frame(doc, elapsed);
    let idx = frame.active_line_index.unwrap_or(0) as usize;
    let active_text = doc.lines.get(idx).map(|l| l.text.as_str()).unwrap_or("");
    let prev_text = if idx > 0 {
        doc.lines
            .get(idx - 1)
            .map(|l| l.text.as_str())
            .unwrap_or("")
    } else {
        ""
    };
    let next_text = doc
        .lines
        .get(idx + 1)
        .map(|l| l.text.as_str())
        .unwrap_or("");
    let fx_emoji = if s.lyrics_emoji_mix {
        st.line_fx_map
            .get(&idx)
            .map(|fx| fx.primary_emoji.as_str())
            .unwrap_or("")
    } else {
        ""
    };

    if s.lyrics_style == LyricsStyle::Lines {
        let start = idx.saturating_sub(2);
        let end = (idx + 3).min(doc.lines.len());
        for (li, line) in doc.lines.iter().enumerate().take(end).skip(start) {
            let dist = (li as isize - idx as isize) as f32;
            let y = c.y + dist * (base_pt * 1.55);
            let is_act = li == idx;
            let op = if is_act {
                1.0
            } else {
                (0.70 - dist.abs() * 0.18).max(0.24)
            };
            let txt = line.text.as_str();
            let align_x = if s.lyrics_centered {
                c.x
            } else {
                rect.left() + 64.0
            };
            let anchor = if s.lyrics_centered {
                egui::Align2::CENTER_CENTER
            } else {
                egui::Align2::LEFT_CENTER
            };
            painter.text(
                egui::pos2(align_x, y),
                anchor,
                txt,
                egui::FontId::proportional(if is_act {
                    base_pt * 1.06
                } else {
                    base_pt * 0.85
                }),
                if is_act { fg } else { fg.gamma_multiply(op) },
            );
        }
        return;
    }

    if s.lyrics_style == LyricsStyle::Tunnel {
        for r in 0..3 {
            let pulse = 0.75 + r as f32 * 0.22 + 0.06 * (t_now * 1.6 + r as f32).sin();
            let sz = egui::vec2(rect.width() * 0.55 * pulse, rect.height() * 0.25 * pulse);
            painter.rect_stroke(
                egui::Rect::from_center_size(c, sz),
                36.0,
                egui::Stroke::new(1.5_f32, accent.gamma_multiply(0.25 - r as f32 * 0.06)),
            );
        }
    }

    if s.lyrics_style == LyricsStyle::Lens {
        let lens = egui::Rect::from_center_size(
            c,
            egui::vec2((rect.width() * 0.65).max(280.0), base_pt * 2.2),
        );
        painter.rect_filled(lens, 38.0, egui::Color32::from_white_alpha(26));
        painter.rect_stroke(
            lens,
            38.0,
            egui::Stroke::new(1.2_f32, fg.gamma_multiply(0.30)),
        );
    }

    if !prev_text.is_empty() {
        painter.text(
            egui::pos2(c.x, c.y - base_pt * 1.65),
            egui::Align2::CENTER_CENTER,
            prev_text,
            egui::FontId::proportional(base_pt * 0.52),
            fg.gamma_multiply(0.35),
        );
    }

    let shown = if s.lyrics_style == LyricsStyle::Terminal {
        format!("> {active_text} {fx_emoji}_")
    } else if !fx_emoji.is_empty() {
        format!("{active_text} {fx_emoji}")
    } else {
        active_text.to_string()
    };

    if s.lyrics_style == LyricsStyle::PrismFloat {
        painter.text(
            egui::pos2(c.x - 2.5, c.y + 1.5),
            egui::Align2::CENTER_CENTER,
            &shown,
            egui::FontId::proportional(base_pt),
            egui::Color32::from_rgba_unmultiplied(60, 230, 255, 140),
        );
        painter.text(
            egui::pos2(c.x + 2.5, c.y - 1.5),
            egui::Align2::CENTER_CENTER,
            &shown,
            egui::FontId::proportional(base_pt),
            egui::Color32::from_rgba_unmultiplied(255, 70, 165, 140),
        );
    }

    let main_font = if s.lyrics_style == LyricsStyle::Terminal {
        egui::FontId::monospace(base_pt * 0.80)
    } else {
        egui::FontId::proportional(base_pt)
    };
    let main_col = if s.lyrics_style == LyricsStyle::Terminal {
        egui::Color32::from_rgb(70, 240, 110)
    } else {
        fg
    };
    painter.text(c, egui::Align2::CENTER_CENTER, &shown, main_font, main_col);

    if s.lyrics_style == LyricsStyle::Waveform {
        for i in 0..18 {
            let bx = c.x - 9.0 * 9.0 + i as f32 * 9.0;
            let bh = 8.0 + 18.0 * (t_now * 3.5 + i as f32 * 0.55).sin().abs();
            painter.rect_filled(
                egui::Rect::from_center_size(
                    egui::pos2(bx, c.y + base_pt * 1.05),
                    egui::vec2(4.0, bh),
                ),
                2.0,
                accent.gamma_multiply(0.75),
            );
        }
    }

    if !next_text.is_empty() {
        painter.text(
            egui::pos2(c.x, c.y + base_pt * 1.65),
            egui::Align2::CENTER_CENTER,
            next_text,
            egui::FontId::proportional(base_pt * 0.52),
            fg.gamma_multiply(0.42),
        );
    }

    if let Some(line) = doc.lines.get(idx) {
        let t_scale = s.lyrics_translation_size.clamp(0.65, 1.60) as f32;
        let t_pt = (if is_wallpaper { 18.0 } else { 13.0 }) * t_scale;
        let mut ty = c.y + base_pt * 2.55;
        if s.lyrics_show_romanization {
            if let Some(ref rom) = line.romanization {
                painter.text(
                    egui::pos2(c.x, ty),
                    egui::Align2::CENTER_CENTER,
                    rom,
                    egui::FontId::proportional(t_pt),
                    fg.gamma_multiply(0.75),
                );
                ty += t_pt + 5.0;
            }
        }
        if s.lyrics_show_translations {
            if let Some(ref tr) = line.translation {
                painter.text(
                    egui::pos2(c.x, ty),
                    egui::Align2::CENTER_CENTER,
                    tr,
                    egui::FontId::proportional(t_pt),
                    accent.gamma_multiply(0.92),
                );
            }
        }
    }
}

pub fn resolve_fly_colors(
    settings: &NeedleSettings,
    palette: &ColorPalette,
) -> ([f32; 4], [f32; 4], [f32; 4]) {
    let is_light = settings.lyrics_backdrop == LyricsBackdropMode::White;
    let accent = [palette.primary.r, palette.primary.g, palette.primary.b, 1.0];
    let hero = match settings.lyrics_text_color {
        LyricsTextColorMode::FromAlbum => {
            if is_light {
                [
                    palette.primary.r * 0.45,
                    palette.primary.g * 0.45,
                    palette.primary.b * 0.45,
                    1.0,
                ]
            } else {
                [
                    palette.primary.r * 0.45 + 0.55,
                    palette.primary.g * 0.36 + 0.46,
                    palette.primary.b * 0.30 + 0.34,
                    1.0,
                ]
            }
        }
        LyricsTextColorMode::White => [1.0, 1.0, 1.0, 1.0],
        LyricsTextColorMode::Black => [0.04, 0.04, 0.05, 1.0],
        LyricsTextColorMode::Sand => [0.96, 0.89, 0.75, 1.0],
        LyricsTextColorMode::Amber => [1.0, 0.74, 0.25, 1.0],
        LyricsTextColorMode::Coral => [1.0, 0.46, 0.40, 1.0],
        LyricsTextColorMode::Pink => [1.0, 0.32, 0.64, 1.0],
        LyricsTextColorMode::Lavender => [0.78, 0.62, 1.0, 1.0],
        LyricsTextColorMode::Sky => [0.40, 0.78, 1.0, 1.0],
        LyricsTextColorMode::Teal => [0.24, 0.86, 0.78, 1.0],
        LyricsTextColorMode::Mint => [0.56, 0.95, 0.68, 1.0],
    };
    let muted = if is_light {
        [0.05, 0.05, 0.06, 1.0]
    } else {
        [1.0, 1.0, 1.0, 1.0]
    };
    (hero, muted, accent)
}

fn to_color32(rgba: [f32; 4], alpha_mult: f32) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(
        (rgba[0].clamp(0.0, 1.0) * 255.0) as u8,
        (rgba[1].clamp(0.0, 1.0) * 255.0) as u8,
        (rgba[2].clamp(0.0, 1.0) * 255.0) as u8,
        (rgba[3].clamp(0.0, 1.0) * alpha_mult.clamp(0.0, 1.0) * 255.0) as u8,
    )
}

pub fn configure_egui_fonts(ctx: &egui::Context) {
    static SHARED_FONTS: std::sync::OnceLock<egui::FontDefinitions> = std::sync::OnceLock::new();
    let fonts = SHARED_FONTS.get_or_init(|| {
        let mut fonts = egui::FontDefinitions::default();
        let win_dir = std::env::var_os("WINDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("C:\\Windows"));
        let fonts_dir = win_dir.join("Fonts");

        // Prepend real Windows system fonts ahead of Ubuntu-Light so UI matches SF Pro proportions & weights.
        // Shared via OnceLock<FontDefinitions> (`Arc<[u8]>` inside FontData) so contexts don't duplicate font files in RAM.
        let mut load_once = |key: &str, candidates: &[&str]| -> bool {
            if fonts.font_data.contains_key(key) {
                return true;
            }
            for file in candidates {
                if let Ok(bytes) = std::fs::read(fonts_dir.join(file)) {
                    fonts
                        .font_data
                        .insert(key.to_string(), egui::FontData::from_owned(bytes));
                    return true;
                }
            }
            false
        };

        let mut primary_chain: Vec<String> = Vec::new();
        for (key, files) in [
            ("win_segoe_var", &["SegUIVar.ttf", "segoeui.ttf"][..]),
            ("win_tamil_latha", &["latha.ttf"][..]),
            ("win_emoji", &["seguiemj.ttf"][..]),
            ("win_symbol", &["seguisym.ttf"][..]),
        ] {
            if load_once(key, files) {
                primary_chain.push(key.to_string());
            }
        }
        if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            for name in primary_chain.into_iter().rev() {
                fam.insert(0, name);
            }
        }

        let mut bold_chain: Vec<String> = Vec::new();
        if load_once(
            "win_segoe_sb",
            &["seguisb.ttf", "segoeuib.ttf", "SegUIVar.ttf"],
        ) {
            bold_chain.push("win_segoe_sb".to_string());
        }
        if load_once("win_tamil_bold", &["lathab.ttf", "latha.ttf"]) {
            bold_chain.push("win_tamil_bold".to_string());
        }
        if fonts.font_data.contains_key("win_emoji") {
            bold_chain.push("win_emoji".to_string());
        }
        if bold_chain.is_empty() {
            if let Some(prop) = fonts.families.get(&egui::FontFamily::Proportional).cloned() {
                fonts
                    .families
                    .insert(egui::FontFamily::Name("semibold".into()), prop);
            }
        } else {
            if let Some(prop) = fonts.families.get(&egui::FontFamily::Proportional) {
                for f in prop {
                    if !bold_chain.contains(f) {
                        bold_chain.push(f.clone());
                    }
                }
            }
            fonts
                .families
                .insert(egui::FontFamily::Name("semibold".into()), bold_chain);
        }
        fonts
    });

    ctx.set_fonts(fonts.clone());
}
