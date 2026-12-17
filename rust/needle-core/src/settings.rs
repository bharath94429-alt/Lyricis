use crate::error::NeedleError;
use crate::types::NeedleSettings;

#[uniffi::export]
pub fn default_settings() -> NeedleSettings {
    NeedleSettings::default()
}

#[uniffi::export]
pub fn parse_settings_json(json_str: &str) -> Result<NeedleSettings, NeedleError> {
    if json_str.trim().is_empty() {
        return Ok(NeedleSettings::default());
    }
    let mut settings: NeedleSettings =
        serde_json::from_str(json_str).map_err(|e| NeedleError::InvalidJson {
            detail: e.to_string(),
        })?;
    sanitize_settings(&mut settings);
    Ok(settings)
}

#[uniffi::export]
pub fn serialize_settings_json(settings: NeedleSettings) -> Result<String, NeedleError> {
    let mut sanitized = settings;
    sanitize_settings(&mut sanitized);
    serde_json::to_string_pretty(&sanitized).map_err(|e| NeedleError::InvalidJson {
        detail: e.to_string(),
    })
}

fn sanitize_settings(s: &mut NeedleSettings) {
    s.float_gap = s.float_gap.clamp(4.0, 28.0);
    s.glass_tint = s.glass_tint.clamp(0.0, 1.0);
    s.island_scale = s.island_scale.clamp(0.75, 1.45);
    s.hover_speed = s.hover_speed.clamp(0.05, 1.5);
    s.desktop_opacity = s.desktop_opacity.clamp(0.25, 1.0);
    s.live_wallpaper_fade_secs = s.live_wallpaper_fade_secs.clamp(0.2, 2.5);
    s.live_wallpaper_loop_speed = s.live_wallpaper_loop_speed.clamp(0.25, 2.0);
    s.fly_camera_behind_lift = s.fly_camera_behind_lift.clamp(0.0, 0.60);
    s.fly_camera_behind_opacity = s.fly_camera_behind_opacity.clamp(0.15, 0.85);
    s.fly_camera_behind_blur = s.fly_camera_behind_blur.clamp(0.0, 1.50);
    s.fly_camera_pass_zoom = s.fly_camera_pass_zoom.clamp(0.40, 1.80);
    s.lyrics_scatter = s.lyrics_scatter.clamp(0.0, 1.0);
    s.lyrics_tilt = s.lyrics_tilt.clamp(0.0, 1.0);
    s.lyrics_pos_x = s.lyrics_pos_x.clamp(-0.40, 0.40);
    s.lyrics_pos_y = s.lyrics_pos_y.clamp(-0.40, 0.40);
    s.lyrics_spread_x = s.lyrics_spread_x.clamp(0.0, 1.50);
    s.lyrics_spread_y = s.lyrics_spread_y.clamp(0.0, 1.50);
    s.lyrics_font_size = s.lyrics_font_size.clamp(16.0, 72.0);
    s.lyrics_glow_halo = s.lyrics_glow_halo.clamp(0.0, 1.5);
    s.lyrics_motion_blur = s.lyrics_motion_blur.clamp(0.0, 2.0);
    s.lyrics_shutter_angle = s.lyrics_shutter_angle.clamp(0.15, 1.50);
    s.lyrics_sweep_intensity = s.lyrics_sweep_intensity.clamp(0.0, 1.50);
    s.lyrics_star_streaks = s.lyrics_star_streaks.clamp(0.0, 1.5);
    s.lyrics_star_flow_speed = s.lyrics_star_flow_speed.clamp(0.0, 3.0);
    s.lyrics_star_density = s.lyrics_star_density.clamp(0.0, 1.50);
    s.lyrics_bokeh_count = s.lyrics_bokeh_count.clamp(0, 24);
    s.lyrics_third_word_chance = s.lyrics_third_word_chance.clamp(0, 100);
    s.lyrics_translation_size = s.lyrics_translation_size.clamp(0.65, 1.60);
    s.lyrics_bounce_amount = s.lyrics_bounce_amount.clamp(0.0, 1.5);
    s.lyrics_offset_secs = s.lyrics_offset_secs.clamp(-10.0, 10.0);
    s.lock_player_lift = s.lock_player_lift.clamp(0.0, 1.0);
    s.lock_player_size = s.lock_player_size.clamp(0.75, 1.45);
    s.live_speed = s.live_speed.clamp(0.2, 2.5);
    s.live_reaction = s.live_reaction.clamp(0.0, 2.0);
    s.glow_thickness = s.glow_thickness.clamp(4.0, 64.0);
    s.glow_soft_reach = s.glow_soft_reach.clamp(0.15, 1.0);
    s.glow_brightness = s.glow_brightness.clamp(0.1, 2.0);
    s.glow_ring_inset = s.glow_ring_inset.clamp(0.0, 24.0);
    s.glow_corner_radius = s.glow_corner_radius.clamp(0.0, 48.0);
    s.glow_core_sharpness = s.glow_core_sharpness.clamp(0.1, 1.0);
    s.glow_notch_width_offset = s.glow_notch_width_offset.clamp(-40.0, 40.0);
    s.glow_notch_height_offset = s.glow_notch_height_offset.clamp(-20.0, 20.0);
    s.cover_bg_blur = s.cover_bg_blur.clamp(0.0, 1.0);
    s.cover_bg_brightness = s.cover_bg_brightness.clamp(0.25, 1.20);
    s.cover_bg_vignette = s.cover_bg_vignette.clamp(0.0, 0.85);
    s.cover_bg_refraction = s.cover_bg_refraction.clamp(0.0, 1.0);
    s.eco_fps = match s.eco_fps {
        0..=44 => 30,
        45..=90 => 60,
        _ => 120,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_json_merges_with_defaults_and_clamps_bounds() {
        let parsed = parse_settings_json(
            r#"{"islandScale": 99.0, "glowBrightness": 8.0, "glowSyncToMusic": false, "ecoFps": 240}"#,
        )
        .unwrap();
        assert_eq!(parsed.island_scale, 1.45);
        assert_eq!(parsed.glow_brightness, 2.0);
        assert!(!parsed.glow_sync_to_music);
        assert!(parsed.glow_only_when_playing);
        assert_eq!(parsed.eco_fps, 120);
        assert!(parsed.lyrics_emoji_mix);
    }
}
