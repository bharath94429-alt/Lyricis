use crate::error::NeedleError;
use crate::types::{ColorPalette, RgbColor};
use serde::{Deserialize, Serialize};

/// Unified Now Playing track snapshot produced from MediaRemote (`ytm-rs`, browsers, Spotify, Apple Music).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct TrackSnapshot {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub bundle_id: String,
    pub source_name: String,
    pub source_symbol: String,
    pub is_browser: bool,
    pub is_ytm_rs: bool,
    pub is_youtube: bool,
    pub domain_hint: Option<String>,
    pub favicon_url: Option<String>,
    pub duration_secs: f64,
    pub elapsed_secs: f64,
    pub playback_rate: f64,
    pub timestamp_unix_secs: f64,
    pub is_playing: bool,
    pub is_explicit: bool,
    pub artwork_base64: Option<String>,
    pub artwork_mime: Option<String>,
    pub track_key: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMediaRemotePayload {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    artist: Option<String>,
    #[serde(default)]
    album: Option<String>,
    #[serde(default)]
    bundle_identifier: Option<String>,
    #[serde(default)]
    parent_application_bundle_identifier: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    elapsed_time: Option<f64>,
    #[serde(default)]
    playback_rate: Option<f64>,
    #[serde(default)]
    timestamp: Option<f64>,
    #[serde(default)]
    playing: Option<bool>,
    #[serde(default)]
    is_explicit: Option<bool>,
    #[serde(default)]
    artwork_data: Option<String>,
    #[serde(default)]
    artwork_mime_type: Option<String>,
    #[serde(default)]
    content_item_identifier: Option<String>,
}

/// Metadata identifying the media player or browser host.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MediaSourceInfo {
    pub display_name: String,
    pub sf_symbol: String,
    pub is_browser: bool,
    pub is_ytm_rs: bool,
    pub is_youtube: bool,
    pub domain_hint: Option<String>,
    pub favicon_url: Option<String>,
}

/// Cleaned title/artist for lyrics lookups (strips YouTube suffixes like `(Official Video)` & `- Topic`).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CleanedTrackQuery {
    pub title: String,
    pub artist: String,
    pub album: String,
}

/// Parses JSON emitted by the clean-room `needle_mr_bridge` Perl helper.
#[uniffi::export]
pub fn parse_mediaremote_json(json_str: &str) -> Result<Option<TrackSnapshot>, NeedleError> {
    let trimmed = json_str.trim();
    if trimmed.is_empty() || trimmed == "null" || trimmed == "{}" {
        return Ok(None);
    }
    let raw: RawMediaRemotePayload =
        serde_json::from_str(trimmed).map_err(|e| NeedleError::InvalidJson {
            detail: e.to_string(),
        })?;
    let title = raw.title.unwrap_or_default().trim().to_string();
    let artist = raw.artist.unwrap_or_default().trim().to_string();
    let album = raw.album.unwrap_or_default().trim().to_string();
    if title.is_empty() && artist.is_empty() {
        return Ok(None);
    }

    let bundle_id = raw
        .parent_application_bundle_identifier
        .or(raw.bundle_identifier)
        .unwrap_or_default();
    let source = classify_media_source(&bundle_id, &title, &artist);
    let playback_rate = raw.playback_rate.unwrap_or(0.0).max(0.0);
    let is_playing = raw.playing.unwrap_or(playback_rate > 0.01);
    let duration_secs = raw.duration.unwrap_or(0.0).max(0.0);
    let elapsed_secs = raw.elapsed_time.unwrap_or(0.0).max(0.0);
    let timestamp_unix_secs = raw.timestamp.unwrap_or(0.0);
    let track_key = raw
        .content_item_identifier
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{title}|{artist}|{album}|{bundle_id}"));

    Ok(Some(TrackSnapshot {
        title,
        artist,
        album,
        bundle_id,
        source_name: source.display_name,
        source_symbol: source.sf_symbol,
        is_browser: source.is_browser,
        is_ytm_rs: source.is_ytm_rs,
        is_youtube: source.is_youtube,
        domain_hint: source.domain_hint,
        favicon_url: source.favicon_url,
        duration_secs,
        elapsed_secs,
        playback_rate,
        timestamp_unix_secs,
        is_playing,
        is_explicit: raw.is_explicit.unwrap_or(false),
        artwork_base64: raw.artwork_data,
        artwork_mime: raw.artwork_mime_type,
        track_key,
    }))
}

/// Extrapolates live playback position from the MediaRemote anchor timestamp.
#[uniffi::export]
pub fn extrapolate_elapsed(
    elapsed_secs: f64,
    playback_rate: f64,
    anchor_unix_secs: f64,
    now_unix_secs: f64,
    duration_secs: f64,
) -> f64 {
    let base = if playback_rate > 0.01 && anchor_unix_secs > 0.0 && now_unix_secs > anchor_unix_secs
    {
        elapsed_secs + (now_unix_secs - anchor_unix_secs) * playback_rate
    } else {
        elapsed_secs
    };
    let clamped = base.max(0.0);
    if duration_secs > 0.0 {
        clamped.min(duration_secs)
    } else {
        clamped
    }
}

/// Identifies player app (`ytm-rs`, Spotify, Apple Music, YouTube in browsers) from bundle ID & title cues.
#[uniffi::export]
pub fn classify_media_source(bundle_id: &str, title: &str, artist: &str) -> MediaSourceInfo {
    let lower_bundle = bundle_id.to_ascii_lowercase();
    let lower_title = title.to_ascii_lowercase();
    let lower_artist = artist.to_ascii_lowercase();

    if lower_bundle.contains("ytm-rs") || lower_bundle.contains("ytm_rs") {
        return MediaSourceInfo {
            display_name: "YT Music (ytm-rs)".to_string(),
            sf_symbol: "play.circle.fill".to_string(),
            is_browser: false,
            is_ytm_rs: true,
            is_youtube: true,
            domain_hint: Some("music.youtube.com".to_string()),
            favicon_url: Some("https://music.youtube.com/img/favicon_144.png".to_string()),
        };
    }

    if lower_bundle.contains("spotify") {
        return MediaSourceInfo {
            display_name: "Spotify".to_string(),
            sf_symbol: "dot.radiowaves.left.and.right".to_string(),
            is_browser: false,
            is_ytm_rs: false,
            is_youtube: false,
            domain_hint: Some("spotify.com".to_string()),
            favicon_url: None,
        };
    }

    if lower_bundle == "com.apple.music" || lower_bundle.contains("itunes") {
        return MediaSourceInfo {
            display_name: "Apple Music".to_string(),
            sf_symbol: "music.note".to_string(),
            is_browser: false,
            is_ytm_rs: false,
            is_youtube: false,
            domain_hint: Some("music.apple.com".to_string()),
            favicon_url: None,
        };
    }

    let is_browser = [
        "safari", "chrome", "arc", "brave", "firefox", "webkit", "edge", "vivaldi", "opera", "zen",
    ]
    .iter()
    .any(|b| lower_bundle.contains(b));

    let browser_name = if lower_bundle.contains("safari") {
        "Safari"
    } else if lower_bundle.contains("arc") {
        "Arc"
    } else if lower_bundle.contains("brave") {
        "Brave"
    } else if lower_bundle.contains("firefox") {
        "Firefox"
    } else if lower_bundle.contains("chrome") {
        "Chrome"
    } else {
        "Browser"
    };

    if is_browser {
        if lower_title.contains("youtube music") || lower_artist.contains("youtube music") {
            return MediaSourceInfo {
                display_name: "YouTube Music".to_string(),
                sf_symbol: "play.circle.fill".to_string(),
                is_browser: true,
                is_ytm_rs: false,
                is_youtube: true,
                domain_hint: Some("music.youtube.com".to_string()),
                favicon_url: Some("https://music.youtube.com/img/favicon_144.png".to_string()),
            };
        }
        if lower_title.contains("youtube") || lower_artist.contains("youtube") {
            return MediaSourceInfo {
                display_name: "YouTube".to_string(),
                sf_symbol: "play.rectangle.fill".to_string(),
                is_browser: true,
                is_ytm_rs: false,
                is_youtube: true,
                domain_hint: Some("youtube.com".to_string()),
                favicon_url: Some("https://www.youtube.com/img/favicon_144.png".to_string()),
            };
        }
        return MediaSourceInfo {
            display_name: browser_name.to_string(),
            sf_symbol: "safari".to_string(),
            is_browser: true,
            is_ytm_rs: false,
            is_youtube: false,
            domain_hint: None,
            favicon_url: None,
        };
    }

    MediaSourceInfo {
        display_name: if bundle_id.is_empty() {
            "Now Playing".to_string()
        } else {
            bundle_id
                .rsplit('.')
                .next()
                .unwrap_or("Now Playing")
                .to_string()
        },
        sf_symbol: "music.note".to_string(),
        is_browser: false,
        is_ytm_rs: false,
        is_youtube: false,
        domain_hint: None,
        favicon_url: None,
    }
}

pub(crate) fn is_label_or_generic_channel(artist: &str) -> bool {
    let lower = artist.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return true;
    }
    [
        "sony music",
        "think music",
        "t-series",
        "saregama",
        "lahari music",
        "aditya music",
        "divo music",
        "zee music",
        "sun tv",
        "tips official",
        "eros now",
        "yrf",
        "youtube",
        "various artists",
        "release",
    ]
    .iter()
    .any(|lbl| lower.contains(lbl))
}

pub(crate) fn primary_artist_name(artist: &str) -> String {
    let mut s = artist.trim();
    for sep in [" feat.", " ft.", " featuring ", " x ", " & ", ",", "/"] {
        if let Some(pos) = s.to_ascii_lowercase().find(sep) {
            if pos >= 2 {
                s = &s[..pos];
            }
        }
    }
    s.trim().to_string()
}

/// Normalizes YouTube / `ytm-rs` track titles and artists for clean online lyrics matching.
#[uniffi::export]
pub fn normalize_track_query(title: &str, artist: &str, album: &str) -> CleanedTrackQuery {
    let mut clean_artist = artist.trim().to_string();
    for suffix in [" - Topic", "VEVO", " Official", " Music"] {
        if clean_artist.len() > suffix.len() + 2 && clean_artist.ends_with(suffix) {
            let trimmed = clean_artist[..clean_artist.len() - suffix.len()].trim();
            if suffix != " Music" || trimmed.split_whitespace().count() >= 1 {
                clean_artist = trimmed.to_string();
            }
        }
    }

    let mut clean_title = title.trim().to_string();
    for suffix in [
        " - YouTube Music",
        " - YouTube",
        " | YouTube Music",
        " | YouTube",
        " #shorts",
    ] {
        if let Some(idx) = clean_title
            .to_ascii_lowercase()
            .find(&suffix.to_ascii_lowercase())
        {
            clean_title.truncate(idx);
        }
    }

    // Handle "Artist - Song Title" when artist field is empty or generic label/channel name
    if is_label_or_generic_channel(&clean_artist) && clean_title.contains(" - ") {
        if let Some((a, t)) = clean_title.split_once(" - ") {
            let a_t = a.trim();
            let t_t = t.trim();
            if !a_t.is_empty()
                && !t_t.is_empty()
                && a_t.len() <= 32
                && !t_t.to_ascii_lowercase().starts_with("from ")
            {
                clean_artist = a_t.to_string();
                clean_title = t_t.to_string();
            }
        }
    }

    // Strip pipe/double-slash YouTube metadata tails: "Song Name | Movie | Singer | Composer"
    for sep in [" | ", " // ", "｜"] {
        if let Some(idx) = clean_title.find(sep) {
            if idx >= 2 {
                clean_title.truncate(idx);
            }
        }
    }

    clean_title = strip_bracketed_noise(&clean_title);

    // Strip "(feat. ...)" / "ft. ..." suffixes for secondary matching cleanliness
    for marker in [" (feat.", " (ft.", " [feat.", " [ft.", " feat. ", " ft. "] {
        if let Some(idx) = clean_title.to_ascii_lowercase().find(marker) {
            clean_title.truncate(idx);
        }
    }

    if is_label_or_generic_channel(&clean_artist) && clean_artist.eq_ignore_ascii_case("youtube") {
        clean_artist.clear();
    }

    CleanedTrackQuery {
        title: clean_title.trim().to_string(),
        artist: clean_artist,
        album: album.trim().to_string(),
    }
}

fn strip_bracketed_noise(input: &str) -> String {
    let noise_keywords = [
        "official",
        "video",
        "lyric",
        "audio",
        "visualizer",
        "from ",
        "4k",
        "uhd",
        "hd",
        "hq",
        "remaster",
        "mv",
        "slowed",
        "reverb",
        "lofi",
        "full song",
        "tamil",
        "telugu",
        "hindi",
    ];
    let mut out = input.to_string();
    for (open, close) in [('(', ')'), ('[', ']')] {
        while let Some(start) = out.rfind(open) {
            let Some(rel_end) = out[start..].find(close) else {
                break;
            };
            let inner = out[start + 1..start + rel_end].to_ascii_lowercase();
            if noise_keywords.iter().any(|kw| inner.contains(kw)) {
                out.replace_range(start..=start + rel_end, " ");
            } else {
                break;
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Builds a clean iTunes Search URL for fallback album artwork lookup.
#[uniffi::export]
pub fn build_artwork_search_url(title: &str, artist: &str) -> String {
    let cleaned = normalize_track_query(title, artist, "");
    let query = format!("{} {}", cleaned.artist, cleaned.title)
        .trim()
        .to_string();
    let encoded: String = query
        .bytes()
        .flat_map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                vec![b as char]
            }
            b' ' => vec!['+'],
            other => format!("%{other:02X}").chars().collect(),
        })
        .collect();
    format!("https://itunes.apple.com/search?term={encoded}&entity=song&limit=3")
}

/// Extracts vibrant primary/secondary/accent colors from packed `0xRRGGBB` pixel samples.
#[uniffi::export]
pub fn extract_palette_from_rgb(rgb_samples: Vec<u32>) -> ColorPalette {
    if rgb_samples.is_empty() {
        return ColorPalette {
            primary: RgbColor {
                r: 0.0,
                g: 0.90,
                b: 1.0,
            },
            secondary: RgbColor {
                r: 1.0,
                g: 0.18,
                b: 0.58,
            },
            accent: RgbColor {
                r: 0.58,
                g: 0.42,
                b: 1.0,
            },
            quaternary: RgbColor {
                r: 1.0,
                g: 0.82,
                b: 0.40,
            },
        };
    }

    let mut bins = [(0u64, 0u64, 0u64, 0u64, 0u64); 12];
    for px in rgb_samples {
        let r = ((px >> 16) & 0xff) as f32 / 255.0;
        let g = ((px >> 8) & 0xff) as f32 / 255.0;
        let b = (px & 0xff) as f32 / 255.0;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let delta = max_c - min_c;
        let sat = if max_c > 0.001 { delta / max_c } else { 0.0 };
        let hue_deg = if delta < 0.001 {
            0.0
        } else if (max_c - r).abs() < 1e-6 {
            60.0 * (((g - b) / delta).rem_euclid(6.0))
        } else if (max_c - g).abs() < 1e-6 {
            60.0 * (((b - r) / delta) + 2.0)
        } else {
            60.0 * (((r - g) / delta) + 4.0)
        };
        let bin_idx = ((hue_deg / 30.0).floor() as usize).min(11);
        let weight = ((sat * 100.0) as u64 + 10) * ((max_c * 10.0) as u64 + 1);
        let entry = &mut bins[bin_idx];
        entry.0 += weight;
        entry.1 += ((px >> 16) & 0xff) as u64 * weight;
        entry.2 += ((px >> 8) & 0xff) as u64 * weight;
        entry.3 += (px & 0xff) as u64 * weight;
        entry.4 += 1;
    }

    let mut ranked: Vec<(usize, u64)> = bins.iter().enumerate().map(|(i, b)| (i, b.0)).collect();
    ranked.sort_by_key(|a| std::cmp::Reverse(a.1));

    let to_color = |idx: usize, fallback: RgbColor| -> RgbColor {
        let b = bins[idx];
        if b.0 == 0 {
            return fallback;
        }
        RgbColor {
            r: ((b.1 / b.0) as f32 / 255.0).clamp(0.12, 0.98),
            g: ((b.2 / b.0) as f32 / 255.0).clamp(0.12, 0.98),
            b: ((b.3 / b.0) as f32 / 255.0).clamp(0.12, 0.98),
        }
    };

    let primary = to_color(
        ranked[0].0,
        RgbColor {
            r: 0.0,
            g: 0.90,
            b: 1.0,
        },
    );
    let second_idx = ranked
        .iter()
        .skip(1)
        .find(|(i, w)| *w > 0 && (*i as i32 - ranked[0].0 as i32).abs() >= 2)
        .map(|(i, _)| *i)
        .unwrap_or(ranked[1].0);
    let secondary = to_color(
        second_idx,
        RgbColor {
            r: (primary.r * 0.6 + 0.3).min(0.95),
            g: (primary.g * 0.5 + 0.2).min(0.95),
            b: (primary.b * 0.7 + 0.25).min(0.95),
        },
    );
    let third_idx = ranked
        .iter()
        .skip(2)
        .find(|(i, w)| {
            *w > 0
                && (*i as i32 - ranked[0].0 as i32).abs() >= 2
                && (*i as i32 - second_idx as i32).abs() >= 2
        })
        .map(|(i, _)| *i)
        .unwrap_or(ranked[2].0);
    let accent = to_color(
        third_idx,
        RgbColor {
            r: (primary.r * 0.5 + secondary.r * 0.5 + 0.15).min(1.0),
            g: (primary.g * 0.5 + secondary.g * 0.5 + 0.15).min(1.0),
            b: (primary.b * 0.5 + secondary.b * 0.5 + 0.15).min(1.0),
        },
    );
    let fourth_idx = ranked.get(3).map(|(i, _)| *i).unwrap_or(ranked[0].0);
    let quaternary = to_color(
        fourth_idx,
        RgbColor {
            r: (1.0 - primary.r * 0.35).clamp(0.35, 0.98),
            g: (secondary.g * 0.65 + 0.30).clamp(0.25, 0.98),
            b: (primary.b * 0.55 + 0.35).clamp(0.25, 0.98),
        },
    );

    ColorPalette {
        primary,
        secondary,
        accent,
        quaternary,
    }
}

/// Formats seconds as `m:ss` or `h:mm:ss`.
#[uniffi::export]
pub fn format_duration(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_ytm_rs_and_cleans_youtube_queries() {
        let json = r#"{
            "title": "Aeroplane (From \"Think Indie\")",
            "artist": "Paal Dabba - Topic",
            "bundleIdentifier": "io.github.grapedjuice.ytm-rs",
            "duration": 169.0,
            "elapsedTime": 12.0,
            "playbackRate": 1.0,
            "timestamp": 1000.0
        }"#;
        let track = parse_mediaremote_json(json).unwrap().unwrap();
        assert!(track.is_ytm_rs);
        assert!(track.is_youtube);
        assert_eq!(track.source_name, "YT Music (ytm-rs)");

        let cleaned = normalize_track_query(&track.title, &track.artist, "");
        assert_eq!(cleaned.title, "Aeroplane");
        assert_eq!(cleaned.artist, "Paal Dabba");

        let pipe_clean = normalize_track_query(
            "Anirudh - Hukum (Tamil Lyrical) | Jailer | Superstar",
            "Sun TV",
            "",
        );
        assert_eq!(pipe_clean.title, "Hukum");
        assert_eq!(pipe_clean.artist, "Anirudh");
    }
}
