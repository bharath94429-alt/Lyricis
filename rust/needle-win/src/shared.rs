use needle_core::types::NeedleSettings;

/// Platform-agnostic helpers shared across tests (on macOS & Windows) and Windows runtime.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorMetrics {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub dpi_scale: f32,
    pub is_primary: bool,
}

pub fn app_data_dir_relative() -> &'static str {
    "Lyricis"
}

pub fn compute_simulated_notch_metrics(settings: &NeedleSettings, width_px: f32) -> (f32, f32) {
    if !settings.glow_hug_notch {
        return (0.0, 0.0);
    }
    let has_island_cutout = settings.island_enabled || settings.simulate_notch;
    if !has_island_cutout {
        return (0.0, 0.0);
    }
    let base_w = (196.0 + settings.glow_notch_width_offset as f32).clamp(60.0, width_px * 0.45);
    let base_h = (34.0 + settings.glow_notch_height_offset as f32).clamp(12.0, 72.0);
    (base_w, base_h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use needle_core::settings::default_settings;

    #[test]
    fn simulated_notch_cutout_respects_offsets_and_toggle() {
        let mut s = default_settings();
        let (w, h) = compute_simulated_notch_metrics(&s, 1920.0);
        assert!(w > 100.0 && h > 20.0);

        s.glow_notch_width_offset = 24.0;
        s.glow_notch_height_offset = -6.0;
        let (w2, h2) = compute_simulated_notch_metrics(&s, 1920.0);
        assert!((w2 - (w + 24.0)).abs() < 1e-4);
        assert!((h2 - (h - 6.0)).abs() < 1e-4);

        s.glow_hug_notch = false;
        assert_eq!(compute_simulated_notch_metrics(&s, 1920.0), (0.0, 0.0));
    }

    #[test]
    fn embedded_fonts_and_app_dir_match_lyricis_branding() {
        assert_eq!(app_data_dir_relative(), "Lyricis");
        assert_eq!(crate::fonts::EMBEDDED_FONTS.len(), 7);
        for font in crate::fonts::EMBEDDED_FONTS {
            assert!(!font.name.is_empty());
            assert!(!font.family.is_empty());
            assert!(
                font.bytes.len() > 1024,
                "font {} unexpectedly small",
                font.name
            );
        }
    }
}
