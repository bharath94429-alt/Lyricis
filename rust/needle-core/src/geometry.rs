use crate::types::{IslandMode, IslandPage, IslandShapeChoice};

/// Display metrics supplied by `NSScreen` on macOS.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct DisplayGeometryInput {
    pub screen_x: f64,
    pub screen_y: f64,
    pub screen_width: f64,
    pub screen_height: f64,
    pub menu_bar_height: f64,
    pub has_hardware_notch: bool,
    pub hardware_notch_width: f64,
    pub hardware_notch_height: f64,
    pub simulate_notch: bool,
    pub shape: IslandShapeChoice,
    pub float_gap: f64,
    pub scale: f64,
    pub mode: IslandMode,
    pub active_page: IslandPage,
    pub has_playing_media: bool,
}

/// Deterministic AppKit-coordinate layout for the Notch Island window and inner capsule.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct IslandFrameLayout {
    pub content_width: f64,
    pub content_height: f64,
    pub panel_width: f64,
    pub panel_height: f64,
    pub panel_x: f64,
    pub panel_y: f64,
    pub top_offset: f64,
    pub corner_radius: f64,
    pub ear_radius: f64,
    pub show_simulated_notch: bool,
}

/// Computes exact island panel and capsule geometry for any display and state.
#[uniffi::export]
pub fn compute_island_layout(input: DisplayGeometryInput) -> IslandFrameLayout {
    let scale = input.scale.clamp(0.75, 1.45);
    let base_notch_w = if input.has_hardware_notch && input.hardware_notch_width > 40.0 {
        input.hardware_notch_width
    } else {
        186.0
    };
    let base_notch_h = if input.has_hardware_notch && input.hardware_notch_height > 20.0 {
        input.hardware_notch_height
    } else {
        input.menu_bar_height.clamp(28.0, 40.0)
    };

    let (raw_w, raw_h, corner_radius) = match input.mode {
        IslandMode::Closed => {
            if input.has_playing_media {
                (base_notch_w + 92.0, base_notch_h, 14.0)
            } else {
                (base_notch_w, base_notch_h, 12.0)
            }
        }
        IslandMode::Peek => (base_notch_w + 148.0, base_notch_h + 10.0, 18.0),
        IslandMode::Expanded => {
            let (w, h) = match input.active_page {
                IslandPage::Lyrics => (480.0, 248.0),
                IslandPage::Glow => (460.0, 224.0),
                IslandPage::Player => (454.0, 198.0),
            };
            (w * scale, h * scale, 26.0)
        }
    };

    let (top_offset, ear_radius) = match input.shape {
        IslandShapeChoice::Classic => (0.0, 10.0),
        IslandShapeChoice::Floating => {
            let gap = if matches!(input.mode, IslandMode::Closed) && input.has_hardware_notch {
                0.0
            } else {
                input.float_gap.clamp(4.0, 28.0)
            };
            (gap, 0.0)
        }
    };

    // Expand content_width by 2 * ear_radius so inner notch walls wrap flush around hardware notch.
    let ear_pad = ear_radius * 2.0;
    let content_width = (raw_w + ear_pad).min((input.screen_width - 32.0).max(160.0));
    let content_height = raw_h.min((input.screen_height * 0.48).max(80.0));

    let panel_width = (content_width + 16.0).min(input.screen_width);
    let panel_height = content_height + top_offset + 16.0;

    let center_x = input.screen_x + input.screen_width * 0.5;
    let panel_x = center_x - panel_width * 0.5;
    let screen_top = input.screen_y + input.screen_height;
    let panel_y = screen_top - panel_height;

    let show_simulated_notch = !input.has_hardware_notch && input.simulate_notch;

    IslandFrameLayout {
        content_width,
        content_height,
        panel_width,
        panel_height,
        panel_x,
        panel_y,
        top_offset,
        corner_radius,
        ear_radius,
        show_simulated_notch,
    }
}

/// Computes bounded AppKit coordinates for the Desktop Lyrics overlay window.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct DesktopLyricsRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Input screen and saved frame metrics for the Desktop Lyrics overlay.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct DesktopLyricsInput {
    pub screen_x: f64,
    pub screen_y: f64,
    pub screen_width: f64,
    pub screen_height: f64,
    pub saved_x: f64,
    pub saved_y: f64,
    pub saved_width: f64,
    pub saved_height: f64,
}

#[uniffi::export]
pub fn compute_desktop_lyrics_rect(input: DesktopLyricsInput) -> DesktopLyricsRect {
    let w = input
        .saved_width
        .clamp(280.0, (input.screen_width - 40.0).max(280.0));
    let h = input
        .saved_height
        .clamp(160.0, (input.screen_height - 80.0).max(160.0));
    let default_x = input.screen_x + input.screen_width - w - 36.0;
    let default_y = input.screen_y + 44.0;

    let x = if input.saved_x < 0.0 && input.saved_y < 0.0 {
        default_x
    } else {
        input.saved_x.clamp(
            input.screen_x + 12.0,
            (input.screen_x + input.screen_width - w - 12.0).max(input.screen_x + 12.0),
        )
    };
    let y = if input.saved_x < 0.0 && input.saved_y < 0.0 {
        default_y
    } else {
        input.saved_y.clamp(
            input.screen_y + 12.0,
            (input.screen_y + input.screen_height - h - 44.0).max(input.screen_y + 12.0),
        )
    };

    DesktopLyricsRect {
        x,
        y,
        width: w,
        height: h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input(mode: IslandMode) -> DisplayGeometryInput {
        DisplayGeometryInput {
            screen_x: 0.0,
            screen_y: 0.0,
            screen_width: 1512.0,
            screen_height: 982.0,
            menu_bar_height: 38.0,
            has_hardware_notch: true,
            hardware_notch_width: 200.0,
            hardware_notch_height: 38.0,
            simulate_notch: true,
            shape: IslandShapeChoice::Classic,
            float_gap: 10.0,
            scale: 1.0,
            mode,
            active_page: IslandPage::Lyrics,
            has_playing_media: false,
        }
    }

    #[test]
    fn closed_with_media_widens_around_notch() {
        let bare = compute_island_layout(sample_input(IslandMode::Closed));
        let mut with_media = sample_input(IslandMode::Closed);
        with_media.has_playing_media = true;
        let playing = compute_island_layout(with_media);
        assert!(playing.content_width > bare.content_width);
        assert!(bare.content_width - bare.ear_radius * 2.0 >= 200.0 - 1e-6);
        assert_eq!(playing.content_height, 38.0);
        assert_eq!(playing.top_offset, 0.0);
    }

    #[test]
    fn floating_expanded_respects_gap_and_centered_panel() {
        let mut input = sample_input(IslandMode::Expanded);
        input.shape = IslandShapeChoice::Floating;
        input.float_gap = 12.0;
        let layout = compute_island_layout(input);
        assert_eq!(layout.top_offset, 12.0);
        assert_eq!(layout.ear_radius, 0.0);
        let center = layout.panel_x + layout.panel_width * 0.5;
        assert!((center - 756.0).abs() < 1e-6);
    }

    #[test]
    fn desktop_lyrics_default_positions_bottom_right() {
        let rect = compute_desktop_lyrics_rect(DesktopLyricsInput {
            screen_x: 0.0,
            screen_y: 0.0,
            screen_width: 1512.0,
            screen_height: 982.0,
            saved_x: -1.0,
            saved_y: -1.0,
            saved_width: 480.0,
            saved_height: 300.0,
        });
        assert!((rect.x - (1512.0 - 480.0 - 36.0)).abs() < 1e-6);
        assert!((rect.y - 44.0).abs() < 1e-6);
    }
}
