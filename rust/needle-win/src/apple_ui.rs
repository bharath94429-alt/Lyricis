use egui::{
    pos2, vec2, Align, Align2, Color32, FontFamily, FontId, Frame, Layout, Margin, Painter, Pos2,
    Rect, Rounding, Sense, Stroke, Ui,
};
use needle_core::types::LyricsTextColorMode;
use std::f32::consts::TAU;

/// Vibrant macOS Color.pink accent matching Music Lyrics Settings tiles & active badges.
pub const APPLE_PINK: Color32 = Color32::from_rgb(255, 45, 85);
/// Native macOS / iOS toggle switch blue accent.
pub const APPLE_BLUE: Color32 = Color32::from_rgb(10, 132, 255);
pub const APPLE_GREEN: Color32 = Color32::from_rgb(48, 209, 88);

pub fn font_regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VectorIcon {
    // Navigation & system
    Waveform,
    LockDisplay,
    PlayVideo,
    DesktopWindow,
    QuoteBubble,
    Sparkles,
    CapsuleIsland,
    EngineCpu,
    MagnifyingGlass,
    ChevronLeft,
    ChevronRight,
    // Lyrics styles
    Lines,
    BigWords,
    Lens,
    Terminal,
    ChromeDrop,
    FlyThrough,
    FlyCamera,
    Tunnel,
    Spiral,
    Globe,
    ZoomPlus,
    Collage,
    EmojiPop,
    NeonPulse,
    Spotlight,
    VinylDisc,
    PrismTriangle,
    // Desktop styles
    Sleeve,
    // Chrome & transport
    PrevTrack,
    Play,
    Pause,
    NextTrack,
    HeartFilled,
    HeartOutline,
    CloseX,
    MinimizeDash,
    MaximizePlus,
    SettingsGear,
    Replay5,
    Forward5,
}

pub fn apply_apple_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.window_fill = Color32::from_rgba_unmultiplied(24, 21, 29, 242);
    style.visuals.panel_fill = Color32::TRANSPARENT;
    style.visuals.extreme_bg_color = Color32::from_rgba_unmultiplied(255, 255, 255, 20);
    style.visuals.faint_bg_color = Color32::from_rgba_unmultiplied(255, 255, 255, 10);
    style.visuals.window_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(26));
    style.visuals.window_rounding = Rounding::same(11.0);
    style.visuals.menu_rounding = Rounding::same(10.0);
    style.visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(255, 45, 85, 210);
    style.visuals.selection.stroke = Stroke::NONE;
    style.visuals.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
    style.visuals.widgets.noninteractive.fg_stroke =
        Stroke::new(1.0_f32, Color32::from_white_alpha(225));
    style.visuals.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 22);
    style.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(232));
    style.visuals.widgets.inactive.rounding = Rounding::same(7.0);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 34);
    style.visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    style.visuals.widgets.hovered.rounding = Rounding::same(7.0);
    style.visuals.widgets.active.bg_fill = APPLE_PINK;
    style.visuals.widgets.active.bg_stroke = Stroke::NONE;
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    style.visuals.widgets.active.rounding = Rounding::same(7.0);
    style.spacing.item_spacing = vec2(8.0, 9.0);
    style.spacing.button_padding = vec2(10.0, 5.0);
    style.spacing.combo_height = 240.0;
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.floating = true;
    ctx.set_style(style);
}

/// Exact macOS `GlassCard` (cornerRadius: 14, white@7% fill, white@10% 1px stroke).
pub fn apple_glass_card(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    Frame::none()
        .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 16))
        .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(24)))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::symmetric(16.0, 14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 10.0;
            add_contents(ui);
        });
    ui.add_space(12.0);
}

pub fn apple_divider(ui: &mut Ui) {
    ui.add_space(1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, Color32::from_white_alpha(20));
    ui.add_space(1.0);
}

pub fn apple_card_heading(ui: &mut Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(font_semibold(13.5))
            .color(Color32::from_white_alpha(232)),
    );
}

pub fn apple_caption(ui: &mut Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(font_regular(11.5))
            .color(Color32::from_white_alpha(152)),
    );
}

/// Compact macOS toggle switch row matching Screenshots #1, #2, #5 (`34x19` track in `#0A84FF`).
pub fn apple_toggle_row(ui: &mut Ui, on: &mut bool, title: &str, subtitle: Option<&str>) -> bool {
    let mut changed = false;
    let id = ui.make_persistent_id(title);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width((ui.available_width() - 48.0).max(120.0));
            ui.label(
                egui::RichText::new(title)
                    .font(font_regular(13.0))
                    .color(Color32::from_white_alpha(232)),
            );
            if let Some(sub) = subtitle {
                ui.label(
                    egui::RichText::new(sub)
                        .font(font_regular(11.0))
                        .color(Color32::from_white_alpha(138)),
                );
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let desired = vec2(34.0, 19.0);
            let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
            if resp.clicked() {
                *on = !*on;
                changed = true;
            }
            let t = ui.ctx().animate_bool_with_time(id, *on, 0.14);
            let track_col = lerp_color(
                Color32::from_rgba_unmultiplied(255, 255, 255, 42),
                APPLE_BLUE,
                t,
            );
            let r = rect.height() * 0.5;
            ui.painter().rect_filled(rect, r, track_col);

            let knob_x = rect.left() + r + t * (rect.width() - rect.height());
            let knob_c = pos2(knob_x, rect.center().y);
            let knob_r = r - 2.0;
            ui.painter().circle_filled(
                knob_c + vec2(0.0, 0.8),
                knob_r,
                Color32::from_black_alpha(65),
            );
            ui.painter().circle_filled(knob_c, knob_r, Color32::WHITE);
        });
    });
    changed
}

/// Borderless macOS segmented bar matching Screenshot #2 & #5 (`27pt` height, dark recessed rail).
pub fn apple_segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    current: &mut T,
    items: &[(T, &str)],
) -> bool {
    let mut changed = false;
    let total_w = ui.available_width().max(120.0);
    let n = items.len().max(1);
    let outer_h = 27.0;
    let (outer, _) = ui.allocate_exact_size(vec2(total_w, outer_h), Sense::hover());
    ui.painter().rect_filled(
        outer,
        7.5,
        Color32::from_rgba_unmultiplied(255, 255, 255, 20),
    );

    let pad = 2.0;
    let seg_w = (outer.width() - pad * 2.0) / n as f32;
    for (idx, (val, label)) in items.iter().enumerate() {
        let seg_rect = Rect::from_min_size(
            pos2(outer.left() + pad + idx as f32 * seg_w, outer.top() + pad),
            vec2(seg_w, outer_h - pad * 2.0),
        );
        let resp = ui.interact(seg_rect, ui.id().with(("seg", idx, *label)), Sense::click());
        if resp.clicked() && *current != *val {
            *current = *val;
            changed = true;
        }
        let active = *current == *val;
        if active {
            ui.painter().rect_filled(seg_rect, 6.0, APPLE_PINK);
        } else if resp.hovered() {
            ui.painter().rect_filled(
                seg_rect,
                6.0,
                Color32::from_rgba_unmultiplied(255, 255, 255, 16),
            );
        }
        ui.painter().text(
            seg_rect.center(),
            Align2::CENTER_CENTER,
            *label,
            if active {
                font_semibold(11.8)
            } else {
                font_regular(11.8)
            },
            if active || resp.hovered() {
                Color32::WHITE
            } else {
                Color32::from_white_alpha(205)
            },
        );
    }
    changed
}

/// Clean Apple slider row matching Screenshot #2 (`Scatter` / `Tilt`) with double-click reset support.
pub fn apple_slider_row(
    ui: &mut Ui,
    title: &str,
    val: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    mult: f64,
    unit: &str,
) -> bool {
    let mut changed = false;
    let min_v = *range.start();
    let max_v = *range.end();
    let span = (max_v - min_v).max(1e-6);

    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(title)
                .font(font_regular(12.8))
                .color(Color32::from_white_alpha(228)),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let val_txt = if unit == "+" || unit == "%+" {
                format!("{:+.0}%", *val * mult)
            } else if mult == 100.0 && unit == "x" {
                format!("{:.2}x", *val)
            } else {
                format!("{:.0}{unit}", *val * mult)
            };
            let (badge_rect, _) = ui.allocate_exact_size(vec2(54.0, 21.0), Sense::hover());
            ui.painter().rect_filled(
                badge_rect,
                6.0,
                Color32::from_rgba_unmultiplied(255, 255, 255, 22),
            );
            ui.painter().text(
                badge_rect.center(),
                Align2::CENTER_CENTER,
                val_txt,
                FontId::monospace(11.0),
                Color32::from_white_alpha(215),
            );

            ui.add_space(6.0);
            let bar_w = ui.available_width().clamp(118.0, 212.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(bar_w, 20.0), Sense::click_and_drag());
            if resp.dragged() || resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let usable_w = (rect.width() - 14.0).max(1.0);
                    let t = ((pos.x - (rect.left() + 7.0)) / usable_w).clamp(0.0, 1.0) as f64;
                    let nv = min_v + t * span;
                    if (nv - *val).abs() > 1e-6 {
                        *val = nv;
                        changed = true;
                    }
                }
            }

            let t_cur = ((*val - min_v) / span).clamp(0.0, 1.0) as f32;
            let track_y = rect.center().y;
            let track_l = rect.left() + 7.0;
            let track_r = rect.right() - 7.0;
            let track_rect =
                Rect::from_min_max(pos2(track_l, track_y - 1.75), pos2(track_r, track_y + 1.75));
            ui.painter()
                .rect_filled(track_rect, 1.75, Color32::from_white_alpha(44));

            let knob_x = track_l + t_cur * (track_r - track_l);
            let fill_rect =
                Rect::from_min_max(pos2(track_l, track_y - 1.75), pos2(knob_x, track_y + 1.75));
            ui.painter().rect_filled(fill_rect, 1.75, APPLE_PINK);

            let knob_r = if resp.hovered() || resp.dragged() {
                7.2
            } else {
                6.2
            };
            ui.painter().circle_filled(
                pos2(knob_x, track_y + 0.9),
                knob_r,
                Color32::from_black_alpha(75),
            );
            ui.painter()
                .circle_filled(pos2(knob_x, track_y), knob_r, Color32::WHITE);
        });
    });
    changed
}

/// Borderless Apple tile grid matching Screenshot #1 (`Desktop`) and Screenshot #2 (`Lyrics` 19 presets).
pub fn apple_tile_grid<T: PartialEq + Copy>(
    ui: &mut Ui,
    current: &mut T,
    cols: usize,
    items: &[(T, &str, VectorIcon)],
    tall: bool,
) -> bool {
    let mut changed = false;
    let gap = 8.0;
    let avail = ui.available_width().max(200.0);
    let tile_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32)
        .floor()
        .max(48.0);
    let tile_h = if tall { 60.0 } else { 52.0 };
    let rad = if tall { 11.5 } else { 10.0 };

    for row in items.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for &(val, label, icon) in row {
                let active = *current == val;
                let (rect, resp) = ui.allocate_exact_size(vec2(tile_w, tile_h), Sense::click());
                if resp.clicked() && !active {
                    *current = val;
                    changed = true;
                }
                let bg = if active {
                    APPLE_PINK
                } else if resp.hovered() {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 34)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 20)
                };
                ui.painter().rect_filled(rect, rad, bg);
                let icon_c = pos2(rect.center().x, rect.top() + if tall { 22.0 } else { 19.0 });
                draw_icon(
                    ui.painter(),
                    icon_c,
                    if tall { 16.0 } else { 14.0 },
                    icon,
                    Color32::from_white_alpha(if active { 255 } else { 228 }),
                );
                ui.painter().text(
                    pos2(
                        rect.center().x,
                        rect.bottom() - if tall { 13.5 } else { 12.0 },
                    ),
                    Align2::CENTER_CENTER,
                    label,
                    font_semibold(10.4),
                    Color32::from_white_alpha(if active { 255 } else { 220 }),
                );
            }
        });
    }
    changed
}

pub fn apple_text_color_swatches(ui: &mut Ui, mode: &mut LyricsTextColorMode) -> bool {
    let mut changed = false;
    let swatches: &[(LyricsTextColorMode, Color32)] = &[
        (LyricsTextColorMode::White, Color32::WHITE),
        (LyricsTextColorMode::Black, Color32::BLACK),
        (LyricsTextColorMode::Sand, Color32::from_rgb(245, 227, 191)),
        (LyricsTextColorMode::Amber, Color32::from_rgb(255, 189, 64)),
        (LyricsTextColorMode::Coral, Color32::from_rgb(255, 117, 102)),
        (LyricsTextColorMode::Pink, Color32::from_rgb(255, 82, 163)),
        (
            LyricsTextColorMode::Lavender,
            Color32::from_rgb(199, 158, 255),
        ),
        (LyricsTextColorMode::Sky, Color32::from_rgb(102, 199, 255)),
        (LyricsTextColorMode::Teal, Color32::from_rgb(61, 219, 199)),
        (LyricsTextColorMode::Mint, Color32::from_rgb(143, 242, 173)),
    ];

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        let from_alb = *mode == LyricsTextColorMode::FromAlbum;
        let (pill_r, pill_resp) = ui.allocate_exact_size(vec2(126.0, 26.0), Sense::click());
        if pill_resp.clicked() {
            *mode = LyricsTextColorMode::FromAlbum;
            changed = true;
        }
        let pill_bg = if from_alb {
            Color32::from_rgba_unmultiplied(255, 255, 255, 42)
        } else if pill_resp.hovered() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 24)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 14)
        };
        ui.painter().rect_filled(pill_r, 13.0, pill_bg);
        let wheel_c = pos2(pill_r.left() + 14.0, pill_r.center().y);
        let rainbow = [
            Color32::from_rgb(255, 70, 70),
            Color32::from_rgb(255, 185, 50),
            Color32::from_rgb(100, 230, 120),
            Color32::from_rgb(60, 195, 255),
            Color32::from_rgb(185, 100, 255),
            Color32::from_rgb(255, 80, 175),
        ];
        for (i, c) in rainbow.iter().enumerate() {
            let a = (i as f32 / rainbow.len() as f32) * TAU;
            ui.painter()
                .circle_filled(wheel_c + vec2(a.cos() * 4.5, a.sin() * 4.5), 4.2, *c);
        }
        ui.painter().circle_filled(wheel_c, 2.2, Color32::WHITE);
        ui.painter().text(
            pos2(pill_r.left() + 27.0, pill_r.center().y),
            Align2::LEFT_CENTER,
            "From the album",
            font_semibold(11.3),
            Color32::WHITE,
        );

        for &(m, col) in swatches {
            let active = *mode == m;
            let (sr, sresp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
            if sresp.clicked() {
                *mode = m;
                changed = true;
            }
            let c = sr.center();
            ui.painter().circle_filled(c, 9.0, col);
            ui.painter().circle_stroke(
                c,
                if active { 10.5 } else { 9.0 },
                Stroke::new(
                    if active { 2.4_f32 } else { 1.0_f32 },
                    if active {
                        APPLE_PINK
                    } else {
                        Color32::from_white_alpha(65)
                    },
                ),
            );
        }
    });
    changed
}

pub fn apple_pill_button(ui: &mut Ui, label: &str, prominent: bool) -> bool {
    let text = egui::RichText::new(label)
        .font(font_semibold(12.0))
        .color(Color32::WHITE);
    let btn = egui::Button::new(text)
        .fill(if prominent {
            APPLE_PINK
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 28)
        })
        .stroke(Stroke::NONE)
        .rounding(7.5)
        .min_size(vec2(0.0, 26.0));
    ui.add(btn).clicked()
}

pub fn apple_icon_circle_btn(
    ui: &mut Ui,
    size: f32,
    icon: VectorIcon,
    bg_alpha: u8,
    accent: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let bg = if accent {
        APPLE_PINK
    } else if resp.hovered() {
        Color32::from_rgba_unmultiplied(255, 255, 255, bg_alpha.saturating_add(28))
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, bg_alpha)
    };
    ui.painter().circle_filled(rect.center(), size * 0.5, bg);
    draw_icon(
        ui.painter(),
        rect.center(),
        size * 0.44,
        icon,
        Color32::WHITE,
    );
    resp
}

/// Port of `NotchShape.swift` from App-Design-Skills (`NotchCapsuleShape`):
/// Concave top ear curves (`ear_r`) flaring smoothly into the screen top edge + convex rounded bottom corners (`corner_r`).
pub fn draw_notch_capsule_shape(
    p: &Painter,
    rect: Rect,
    corner_r: f32,
    ear_r: f32,
    fill: Color32,
    stroke_col: Color32,
) {
    if ear_r <= 0.25 {
        p.rect_filled(rect, corner_r, fill);
        p.rect_stroke(rect, corner_r, Stroke::new(0.8_f32, stroke_col));
        return;
    }

    let r = corner_r.min(rect.height() * 0.45).min(rect.width() * 0.45);
    let e = ear_r.min(rect.width() * 0.12);
    let mut pts: Vec<Pos2> = Vec::with_capacity(48);

    // Top-left concave ear: P0=(minX, minY), P1=(minX+e, minY), P2=(minX+e, minY+e)
    push_quad_bezier(
        &mut pts,
        pos2(rect.left(), rect.top()),
        pos2(rect.left() + e, rect.top()),
        pos2(rect.left() + e, rect.top() + e),
        8,
    );
    // Bottom-left convex corner: (minX+e, maxY-r) -> (minX+e, maxY) -> (minX+e+r, maxY)
    push_quad_bezier(
        &mut pts,
        pos2(rect.left() + e, rect.bottom() - r),
        pos2(rect.left() + e, rect.bottom()),
        pos2(rect.left() + e + r, rect.bottom()),
        10,
    );
    // Bottom-right convex corner: (maxX-e-r, maxY) -> (maxX-e, maxY) -> (maxX-e, maxY-r)
    push_quad_bezier(
        &mut pts,
        pos2(rect.right() - e - r, rect.bottom()),
        pos2(rect.right() - e, rect.bottom()),
        pos2(rect.right() - e, rect.bottom() - r),
        10,
    );
    // Top-right concave ear: (maxX-e, minY+e) -> (maxX-e, minY) -> (maxX, minY)
    push_quad_bezier(
        &mut pts,
        pos2(rect.right() - e, rect.top() + e),
        pos2(rect.right() - e, rect.top()),
        pos2(rect.right(), rect.top()),
        8,
    );

    p.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
    // Outline along visible bottom & ear walls (omitting flush top screen border)
    p.add(egui::Shape::line(pts, Stroke::new(0.85_f32, stroke_col)));
}

fn push_quad_bezier(pts: &mut Vec<Pos2>, p0: Pos2, c: Pos2, p2: Pos2, steps: usize) {
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let x = u * u * p0.x + 2.0 * u * t * c.x + t * t * p2.x;
        let y = u * u * p0.y + 2.0 * u * t * c.y + t * t * p2.y;
        pts.push(pos2(x, y));
    }
}

/// Animated 4-bar equalizer matching macOS `MiniWaveformView`.
pub fn draw_mini_waveform(p: &Painter, origin: Pos2, active: bool, t_now: f32, tint: Color32) {
    let freqs = [5.8_f32, 7.1, 6.4, 5.2];
    for (i, f) in freqs.iter().enumerate() {
        let h = if active {
            let s = (t_now * *f + i as f32 * 1.15).sin() * 0.5 + 0.5;
            4.5 + s * 9.5
        } else {
            4.0
        };
        let x = origin.x + i as f32 * 4.5;
        let bar = Rect::from_center_size(pos2(x, origin.y), vec2(2.6, h));
        p.rect_filled(bar, 1.3, tint);
    }
}

pub fn draw_icon(p: &Painter, c: Pos2, sz: f32, icon: VectorIcon, col: Color32) {
    let r = sz * 0.5;
    let s = Stroke::new((sz * 0.115).clamp(1.2, 2.2), col);
    let thin = Stroke::new((sz * 0.09).clamp(1.0, 1.8), col);
    match icon {
        VectorIcon::Waveform => {
            for (dx, h) in [
                (-0.56, 0.36),
                (-0.28, 0.85),
                (0.0, 0.56),
                (0.28, 0.96),
                (0.56, 0.44),
            ] {
                let x = c.x + dx * r;
                p.line_segment([pos2(x, c.y - h * r * 0.8), pos2(x, c.y + h * r * 0.8)], s);
            }
        }
        VectorIcon::LockDisplay => {
            let mon = Rect::from_center_size(c + vec2(0.0, 1.5), vec2(sz * 0.96, sz * 0.72));
            p.rect_stroke(mon, 2.5, thin);
            draw_arc(
                p,
                c - vec2(0.0, sz * 0.14),
                sz * 0.18,
                std::f32::consts::PI,
                TAU,
                thin,
            );
            p.rect_filled(
                Rect::from_center_size(c + vec2(0.0, sz * 0.08), vec2(sz * 0.40, sz * 0.28)),
                1.5,
                col,
            );
        }
        VectorIcon::PlayVideo => {
            let rect = Rect::from_center_size(c, vec2(sz * 0.95, sz * 0.72));
            p.rect_stroke(rect, 3.0, thin);
            let tri = vec![
                c + vec2(-r * 0.20, -r * 0.32),
                c + vec2(r * 0.34, 0.0),
                c + vec2(-r * 0.20, r * 0.32),
            ];
            p.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
        }
        VectorIcon::DesktopWindow => {
            let back =
                Rect::from_center_size(c + vec2(-r * 0.18, -r * 0.16), vec2(sz * 0.70, sz * 0.56));
            let front =
                Rect::from_center_size(c + vec2(r * 0.18, r * 0.18), vec2(sz * 0.70, sz * 0.56));
            p.rect_stroke(back, 2.5, thin);
            p.rect_filled(
                front,
                2.5,
                Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 35),
            );
            p.rect_stroke(front, 2.5, thin);
        }
        VectorIcon::QuoteBubble => {
            let b = Rect::from_center_size(c - vec2(0.0, r * 0.1), vec2(sz * 0.92, sz * 0.72));
            p.rect_stroke(b, 4.0, thin);
            p.line_segment(
                [
                    c + vec2(-r * 0.32, -r * 0.18),
                    c + vec2(r * 0.32, -r * 0.18),
                ],
                thin,
            );
            p.line_segment(
                [c + vec2(-r * 0.32, r * 0.05), c + vec2(r * 0.14, r * 0.05)],
                thin,
            );
        }
        VectorIcon::Sparkles => {
            draw_four_star(p, c - vec2(r * 0.14, 0.0), r * 0.72, col);
            draw_four_star(p, c + vec2(r * 0.52, -r * 0.45), r * 0.34, col);
        }
        VectorIcon::CapsuleIsland => {
            let cap = Rect::from_center_size(c, vec2(sz * 1.02, sz * 0.46));
            p.rect_stroke(cap, sz * 0.23, thin);
            p.circle_filled(c - vec2(r * 0.42, 0.0), sz * 0.11, col);
            p.line_segment([c - vec2(r * 0.12, 0.0), c + vec2(r * 0.52, 0.0)], thin);
        }
        VectorIcon::EngineCpu | VectorIcon::SettingsGear => {
            p.circle_stroke(c, r * 0.52, s);
            p.circle_stroke(c, r * 0.20, thin);
            for i in 0..8 {
                let a = i as f32 * (TAU / 8.0);
                p.line_segment(
                    [
                        c + vec2(a.cos(), a.sin()) * (r * 0.54),
                        c + vec2(a.cos(), a.sin()) * (r * 0.85),
                    ],
                    s,
                );
            }
        }
        VectorIcon::MagnifyingGlass => {
            p.circle_stroke(c - vec2(r * 0.15, r * 0.15), r * 0.52, thin);
            p.line_segment(
                [c + vec2(r * 0.22, r * 0.22), c + vec2(r * 0.72, r * 0.72)],
                s,
            );
        }
        VectorIcon::ChevronLeft => {
            let pts = vec![
                c + vec2(r * 0.28, -r * 0.56),
                c + vec2(-r * 0.28, 0.0),
                c + vec2(r * 0.28, r * 0.56),
            ];
            p.add(egui::Shape::line(pts, s));
        }
        VectorIcon::ChevronRight => {
            let pts = vec![
                c + vec2(-r * 0.28, -r * 0.56),
                c + vec2(r * 0.28, 0.0),
                c + vec2(-r * 0.28, r * 0.56),
            ];
            p.add(egui::Shape::line(pts, s));
        }
        VectorIcon::Lines => {
            for (dy, w) in [(-0.42, 0.85), (0.0, 0.62), (0.42, 0.90)] {
                p.line_segment(
                    [
                        pos2(c.x - r * 0.78, c.y + dy * r),
                        pos2(c.x - r * 0.78 + w * sz * 0.85, c.y + dy * r),
                    ],
                    s,
                );
            }
        }
        VectorIcon::BigWords => {
            p.text(
                c,
                Align2::CENTER_CENTER,
                "AA",
                font_semibold(sz * 0.78),
                col,
            );
        }
        VectorIcon::Lens => {
            p.circle_stroke(c, r * 0.78, thin);
            p.circle_stroke(c, r * 0.34, s);
        }
        VectorIcon::Terminal => {
            let box_r = Rect::from_center_size(c, vec2(sz * 0.95, sz * 0.74));
            p.rect_stroke(box_r, 3.0, thin);
            p.text(
                c,
                Align2::CENTER_CENTER,
                ">_",
                FontId::monospace(sz * 0.54),
                col,
            );
        }
        VectorIcon::ChromeDrop => {
            let tip = c + vec2(0.0, -r * 0.75);
            let pts = vec![
                tip,
                c + vec2(r * 0.55, r * 0.18),
                c + vec2(0.0, r * 0.78),
                c + vec2(-r * 0.55, r * 0.18),
            ];
            p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
        }
        VectorIcon::FlyThrough => {
            let wing = vec![
                c + vec2(r * 0.82, 0.0),
                c + vec2(-r * 0.55, -r * 0.58),
                c + vec2(-r * 0.22, 0.0),
                c + vec2(-r * 0.55, r * 0.58),
            ];
            p.add(egui::Shape::closed_line(wing, thin));
        }
        VectorIcon::FlyCamera => {
            let body = Rect::from_center_size(c - vec2(r * 0.18, 0.0), vec2(sz * 0.58, sz * 0.52));
            p.rect_filled(body, 2.5, col);
            let cone = vec![
                c + vec2(r * 0.26, 0.0),
                c + vec2(r * 0.84, -r * 0.42),
                c + vec2(r * 0.84, r * 0.42),
            ];
            p.add(egui::Shape::convex_polygon(cone, col, Stroke::NONE));
        }
        VectorIcon::Tunnel => {
            p.circle_stroke(c, r * 0.80, thin);
            p.circle_stroke(c, r * 0.45, thin);
            p.circle_filled(c, r * 0.15, col);
        }
        VectorIcon::Spiral => {
            let mut pts = Vec::with_capacity(28);
            for i in 0..28 {
                let t = i as f32 / 27.0;
                let a = t * TAU * 1.9;
                let rr = t * r * 0.82;
                pts.push(c + vec2(a.cos() * rr, a.sin() * rr));
            }
            p.add(egui::Shape::line(pts, thin));
        }
        VectorIcon::Globe => {
            p.circle_stroke(c, r * 0.78, thin);
            p.line_segment([c - vec2(r * 0.78, 0.0), c + vec2(r * 0.78, 0.0)], thin);
            p.line_segment([c - vec2(0.0, r * 0.78), c + vec2(0.0, r * 0.78)], thin);
            p.circle_stroke(c, r * 0.42, thin);
        }
        VectorIcon::ZoomPlus => {
            p.circle_stroke(c - vec2(r * 0.14, r * 0.14), r * 0.54, thin);
            p.line_segment(
                [c + vec2(r * 0.25, r * 0.25), c + vec2(r * 0.76, r * 0.76)],
                s,
            );
            p.line_segment(
                [
                    c + vec2(-r * 0.36, -r * 0.14),
                    c + vec2(r * 0.08, -r * 0.14),
                ],
                thin,
            );
            p.line_segment(
                [
                    c + vec2(-r * 0.14, -r * 0.36),
                    c + vec2(-r * 0.14, r * 0.08),
                ],
                thin,
            );
        }
        VectorIcon::Collage => {
            p.rect_stroke(
                Rect::from_center_size(c - vec2(r * 0.20, r * 0.15), vec2(sz * 0.55, sz * 0.55)),
                2.0,
                thin,
            );
            p.rect_stroke(
                Rect::from_center_size(c + vec2(r * 0.20, r * 0.15), vec2(sz * 0.55, sz * 0.55)),
                2.0,
                thin,
            );
        }
        VectorIcon::EmojiPop => {
            p.circle_stroke(c, r * 0.76, thin);
            p.circle_filled(c + vec2(-r * 0.25, -r * 0.18), 1.4, col);
            p.circle_filled(c + vec2(r * 0.25, -r * 0.18), 1.4, col);
            draw_arc(
                p,
                c + vec2(0.0, r * 0.05),
                r * 0.34,
                0.25,
                std::f32::consts::PI - 0.25,
                thin,
            );
        }
        VectorIcon::NeonPulse => {
            let pts = vec![
                c + vec2(r * 0.12, -r * 0.76),
                c + vec2(-r * 0.42, r * 0.08),
                c + vec2(r * 0.05, r * 0.08),
                c + vec2(-r * 0.18, r * 0.76),
                c + vec2(r * 0.44, -r * 0.08),
                c + vec2(-r * 0.04, -r * 0.08),
            ];
            p.add(egui::Shape::closed_line(pts, thin));
        }
        VectorIcon::Spotlight => {
            let cone = vec![
                c + vec2(-r * 0.25, -r * 0.70),
                c + vec2(r * 0.25, -r * 0.70),
                c + vec2(r * 0.72, r * 0.65),
                c + vec2(-r * 0.72, r * 0.65),
            ];
            p.add(egui::Shape::closed_line(cone, thin));
        }
        VectorIcon::VinylDisc => {
            p.circle_stroke(c, r * 0.78, thin);
            p.circle_stroke(c, r * 0.42, thin);
            p.circle_filled(c, r * 0.16, col);
        }
        VectorIcon::PrismTriangle => {
            let pts = vec![
                c + vec2(0.0, -r * 0.72),
                c + vec2(r * 0.72, r * 0.62),
                c + vec2(-r * 0.72, r * 0.62),
            ];
            p.add(egui::Shape::closed_line(pts, s));
        }
        VectorIcon::Sleeve => {
            p.rect_stroke(
                Rect::from_center_size(c + vec2(-r * 0.16, 0.0), vec2(sz * 0.64, sz * 0.64)),
                2.5,
                thin,
            );
            p.circle_stroke(c + vec2(r * 0.34, 0.0), r * 0.42, thin);
        }
        VectorIcon::PrevTrack => {
            p.line_segment(
                [
                    c + vec2(-r * 0.56, -r * 0.46),
                    c + vec2(-r * 0.56, r * 0.46),
                ],
                s,
            );
            let tri = vec![
                c + vec2(-r * 0.38, 0.0),
                c + vec2(r * 0.52, -r * 0.46),
                c + vec2(r * 0.52, r * 0.46),
            ];
            p.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
        }
        VectorIcon::Play => {
            let tri = vec![
                c + vec2(-r * 0.36, -r * 0.54),
                c + vec2(r * 0.58, 0.0),
                c + vec2(-r * 0.36, r * 0.54),
            ];
            p.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
        }
        VectorIcon::Pause => {
            let bar_w = sz * 0.18;
            let bar_h = sz * 0.58;
            p.rect_filled(
                Rect::from_center_size(c - vec2(r * 0.28, 0.0), vec2(bar_w, bar_h)),
                1.5,
                col,
            );
            p.rect_filled(
                Rect::from_center_size(c + vec2(r * 0.28, 0.0), vec2(bar_w, bar_h)),
                1.5,
                col,
            );
        }
        VectorIcon::NextTrack => {
            p.line_segment(
                [c + vec2(r * 0.56, -r * 0.46), c + vec2(r * 0.56, r * 0.46)],
                s,
            );
            let tri = vec![
                c + vec2(r * 0.38, 0.0),
                c + vec2(-r * 0.52, -r * 0.46),
                c + vec2(-r * 0.52, r * 0.46),
            ];
            p.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
        }
        VectorIcon::HeartFilled | VectorIcon::HeartOutline => {
            let l = c + vec2(-r * 0.34, -r * 0.18);
            let rt = c + vec2(r * 0.34, -r * 0.18);
            let tip = c + vec2(0.0, r * 0.68);
            if icon == VectorIcon::HeartFilled {
                p.circle_filled(l, r * 0.36, APPLE_PINK);
                p.circle_filled(rt, r * 0.36, APPLE_PINK);
                let tri = vec![
                    c + vec2(-r * 0.68, -r * 0.06),
                    c + vec2(r * 0.68, -r * 0.06),
                    tip,
                ];
                p.add(egui::Shape::convex_polygon(tri, APPLE_PINK, Stroke::NONE));
            } else {
                let pts = vec![
                    c + vec2(0.0, -r * 0.22),
                    c + vec2(-r * 0.46, -r * 0.56),
                    c + vec2(-r * 0.72, -r * 0.06),
                    tip,
                    c + vec2(r * 0.72, -r * 0.06),
                    c + vec2(r * 0.46, -r * 0.56),
                ];
                p.add(egui::Shape::closed_line(pts, thin));
            }
        }
        VectorIcon::CloseX => {
            p.line_segment(
                [c - vec2(r * 0.45, r * 0.45), c + vec2(r * 0.45, r * 0.45)],
                s,
            );
            p.line_segment(
                [c + vec2(r * 0.45, -r * 0.45), c - vec2(r * 0.45, r * 0.45)],
                s,
            );
        }
        VectorIcon::MinimizeDash => {
            p.line_segment([c - vec2(r * 0.50, 0.0), c + vec2(r * 0.50, 0.0)], s);
        }
        VectorIcon::MaximizePlus => {
            p.line_segment([c - vec2(r * 0.48, 0.0), c + vec2(r * 0.48, 0.0)], s);
            p.line_segment([c - vec2(0.0, r * 0.48), c + vec2(0.0, r * 0.48)], s);
        }
        VectorIcon::Replay5 => {
            p.text(
                c,
                Align2::CENTER_CENTER,
                "-5",
                font_semibold(sz * 0.68),
                col,
            );
        }
        VectorIcon::Forward5 => {
            p.text(
                c,
                Align2::CENTER_CENTER,
                "+5",
                font_semibold(sz * 0.68),
                col,
            );
        }
    }
}

fn draw_four_star(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let inner = r * 0.26;
    let pts = vec![
        c + vec2(0.0, -r),
        c + vec2(inner, -inner),
        c + vec2(r, 0.0),
        c + vec2(inner, inner),
        c + vec2(0.0, r),
        c + vec2(-inner, inner),
        c + vec2(-r, 0.0),
        c + vec2(-inner, -inner),
    ];
    p.add(egui::Shape::closed_line(pts, Stroke::new(1.3_f32, col)));
}

fn draw_arc(p: &Painter, c: Pos2, r: f32, start_ang: f32, end_ang: f32, stroke: Stroke) {
    let steps = 16;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = start_ang + (end_ang - start_ang) * (i as f32 / steps as f32);
            c + vec2(a.cos() * r, a.sin() * r)
        })
        .collect();
    p.add(egui::Shape::line(pts, stroke));
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t).round() as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t).round() as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t).round() as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t).round() as u8,
    )
}
