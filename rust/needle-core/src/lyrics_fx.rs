use crate::lyrics::{split_words_with_timing, LyricsDocument};
use crate::types::{EmojiIntensity, FlyCameraArrivalMode, NeedleSettings};
use serde::{Deserialize, Serialize};

/// Mood classification for matching emojis and ambient floating elements to lyric lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum LyricMood {
    Romantic,
    Cosmic,
    Ocean,
    Fire,
    Melancholy,
    Morning,
    Euphoria,
    Groove,
}

/// Emoji and visual particle metadata computed for a single lyric line in pure Rust.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct LyricLineFx {
    pub mood: LyricMood,
    pub primary_emoji: String,
    pub accent_emojis: Vec<String>,
    pub particle_symbol: String,
}

/// A rapid kinetic phrase/word chunk ready for smooth 60/120fps 3D Fly-Through projection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct FlyWordChunk {
    pub id: u32,
    pub text: String,
    pub trailing_emoji: String,
    pub between_emoji: String,
    pub start_secs: f64,
    pub end_secs: f64,
    pub seed: u64,
    pub is_bg: bool,
    pub font_variant: u32,
}

/// Instantaneous 3D camera transform for one visible word chunk at playback time `t`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct FlyCameraNode {
    pub id: u32,
    pub text: String,
    pub trailing_emoji: String,
    pub between_emoji: String,
    pub z_depth: f64,
    pub scale: f64,
    pub blur_radius: f64,
    pub opacity: f64,
    pub offset_x_norm: f64,
    pub offset_y_norm: f64,
    pub tilt_deg: f64,
    pub is_hero: bool,
    pub rush_factor: f64,
    pub vel_x_norm: f64,
    pub vel_y_norm: f64,
    pub vel_scale: f64,
    pub hero_mix: f64,
    pub word_progress: f64,
    pub font_variant: u32,
    pub camera_cursor: f64,
}

fn fly_rand_signed(seed: u64, salt: u64) -> f64 {
    let mut x = seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    ((x & 0xFFFF) as f64 / 65535.0) * 2.0 - 1.0
}

/// Pure-Rust kinematic state for the animated Butterfly & Blooming Flower interlude.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct InterludeKinematics {
    pub butterfly_x_norm: f64,
    pub butterfly_y_norm: f64,
    pub butterfly_wing_flap: f64,
    pub butterfly_tilt_deg: f64,
    pub flower_bloom: f64,
    pub flower_rotate_deg: f64,
    pub sparkle_pulse: f64,
}

/// Computes smooth organic butterfly flight + lotus bloom kinematics in pure Rust.
#[uniffi::export]
pub fn compute_interlude_kinematics(time_secs: f64, bass: f32) -> InterludeKinematics {
    let t = time_secs.max(0.0);
    let bass_boost = (bass as f64).clamp(0.0, 1.0) * 0.14;
    let orbit = t * 0.95;
    let butterfly_x_norm = 0.24 * orbit.sin() + 0.08 * (t * 1.9).cos();
    let butterfly_y_norm = -0.10 + 0.13 * (orbit * 2.0).sin() * 0.85 + 0.04 * (t * 2.3).cos();
    let dx = 0.24 * 0.95 * orbit.cos() - 0.08 * 1.9 * (t * 1.9).sin();
    let dy = 0.13 * 1.9 * (orbit * 2.0).cos() - 0.04 * 2.3 * (t * 2.3).sin();
    let butterfly_tilt_deg = (dy.atan2(dx.abs().max(0.06)).to_degrees() * 0.35
        + if dx < 0.0 { -12.0 } else { 12.0 })
    .clamp(-28.0, 28.0);
    let wing_flap = (t * 10.5).sin();
    let flower_bloom = 0.80 + 0.16 * (t * 1.15).sin() + bass_boost;
    let flower_rotate_deg = (t * 8.0) % 360.0;
    let sparkle_pulse = 0.5 + 0.5 * (t * 2.7).sin();

    InterludeKinematics {
        butterfly_x_norm,
        butterfly_y_norm,
        butterfly_wing_flap: wing_flap,
        butterfly_tilt_deg,
        flower_bloom,
        flower_rotate_deg,
        sparkle_pulse,
    }
}

/// Deterministic crossfade & low-power playback state across Live Wallpaper Video,
/// Full-Desktop Lyrics, and Ambient Neon Ring Light.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct WallpaperCrossfadePlan {
    pub live_video_alpha: f64,
    pub should_pause_video_decoder: bool,
    pub desktop_lyrics_alpha: f64,
    pub ambient_glow_alpha: f64,
    pub show_no_lyrics_state: bool,
}

/// Analyzes a lyric line in pure Rust and selects matching emojis & ambient motif.
#[uniffi::export]
pub fn analyze_lyric_line_fx(text: &str, intensity: EmojiIntensity) -> LyricLineFx {
    let mood = classify_mood(text);
    if matches!(intensity, EmojiIntensity::Off) || text.trim().is_empty() {
        return LyricLineFx {
            mood,
            primary_emoji: String::new(),
            accent_emojis: vec![],
            particle_symbol: String::new(),
        };
    }

    let (primary, extras, particle) = match mood {
        LyricMood::Romantic => ("❤️‍🔥", ["💘", "✨", "🌹", "🫶"], "✦"),
        LyricMood::Cosmic => ("🌙", ["✨", "🪐", "⭐️", "💫"], "✦"),
        LyricMood::Ocean => ("🌊", ["🐚", "🫧", "💙", "✨"], "◌"),
        LyricMood::Fire => ("🔥", ["⚡️", "💥", "✨", "🌟"], "✧"),
        LyricMood::Melancholy => ("🌧️", ["💧", "🥀", "🤍", "🪽"], "•"),
        LyricMood::Morning => ("☀️", ["🌸", "🌤️", "✨", "🦋"], "✶"),
        LyricMood::Euphoria => ("🪩", ["💫", "🌈", "🎉", "✨"], "✸"),
        LyricMood::Groove => ("🎵", ["✨", "🦋", "🎶", "💫"], "♪"),
    };

    let count = match intensity {
        EmojiIntensity::Off => 0,
        EmojiIntensity::Subtle => 1,
        EmojiIntensity::Balanced => 2,
        EmojiIntensity::Lively => 4,
    };

    LyricLineFx {
        mood,
        primary_emoji: primary.to_string(),
        accent_emojis: extras
            .iter()
            .take(count)
            .map(|s| (*s).to_string())
            .collect(),
        particle_symbol: particle.to_string(),
    }
}

/// Pre-splits a full `LyricsDocument` into dynamic 1, 2, or 3-word front-row chunks.
/// Fast back-to-back words pair cleanly into 2-word (or occasional random 3-word) frontline rows
/// while dramatic slower words hold crisp solo focus, enriched deterministically with emojis.
#[uniffi::export]
pub fn build_fly_chunks(
    doc: &LyricsDocument,
    emoji_mix: bool,
    intensity: EmojiIntensity,
) -> Vec<FlyWordChunk> {
    let mut chunks = Vec::new();
    let mut next_id: u32 = 0;
    let mut prev_font_variant: u32 = 99;
    const EXPRESSIVE_FONT_POOL_SIZE: u32 = 14;

    for (line_idx, line) in doc.lines.iter().enumerate() {
        if line.is_instrumental || line.text.trim().is_empty() {
            continue;
        }
        let line_mood = classify_mood(&line.text);
        let spans = if !line.words.is_empty() {
            line.words.clone()
        } else {
            let end = line.end_secs.max(line.start_secs + 0.6);
            split_words_with_timing(&line.text, line.start_secs, end)
        };

        let mut idx = 0;
        while idx < spans.len() {
            let cur = &spans[idx];
            let mut combined = cur.text.clone();
            let mut end_secs = cur.end_secs.max(cur.start_secs + 0.14);
            let is_bg = cur.is_bg;

            let c1 = cur.text.chars().count();
            let d1 = cur.end_secs - cur.start_secs;
            let roll = fnv1a_seed(line_idx as u64, idx as u64, &cur.text) % 100;

            if idx + 1 < spans.len() && !cur.is_bg && !spans[idx + 1].is_bg {
                let next = &spans[idx + 1];
                let c2 = next.text.chars().count();
                let d2 = next.end_secs - next.start_secs;
                let pair_gap = (next.start_secs - cur.end_secs).max(0.0);
                // Held/sustained words (`>= 0.58s`) stay solo so they lock center for their full hold.
                let not_held_pair = d1 < 0.58 && d2 < 0.65 && pair_gap <= 0.32;
                let is_fast_pair = d1 <= 0.36 && d2 <= 0.38 && pair_gap <= 0.25 && not_held_pair;
                let can_pair_chars = c1 + c2 <= 15 && not_held_pair;
                let want_random_pair = can_pair_chars && (c1 <= 3 || roll < 52);

                if is_fast_pair || want_random_pair {
                    combined.push(' ');
                    combined.push_str(&next.text);
                    end_secs = next.end_secs.max(cur.start_secs + 0.22);
                    idx += 1;

                    // Occasionally pull in a fast 3rd short word (seeded ~28% when compact)
                    if idx + 1 < spans.len() && !spans[idx + 1].is_bg {
                        let third = &spans[idx + 1];
                        let c3 = third.text.chars().count();
                        let d3 = third.end_secs - third.start_secs;
                        let sum_chars = c1 + c2 + c3;
                        let total_span = third.end_secs - cur.start_secs;
                        if (d3 <= 0.32 || sum_chars <= 14)
                            && d3 < 0.55
                            && sum_chars <= 18
                            && total_span <= 1.05
                            && (roll % 10) < 3
                        {
                            combined.push(' ');
                            combined.push_str(&third.text);
                            end_secs = third.end_secs.max(cur.start_secs + 0.28);
                            idx += 1;
                        }
                    }
                }
            }

            let seed = fnv1a_seed(line_idx as u64, next_id as u64, &combined);
            let mut font_variant = ((seed >> 9) as u32) % EXPRESSIVE_FONT_POOL_SIZE;
            if font_variant == prev_font_variant {
                font_variant =
                    (font_variant + 1 + ((seed >> 3) as u32 % 3)) % EXPRESSIVE_FONT_POOL_SIZE;
            }
            prev_font_variant = font_variant;

            let (trailing_emoji, between_emoji) = if emoji_mix {
                pick_chunk_emojis(seed, line_mood, intensity)
            } else {
                (String::new(), String::new())
            };

            chunks.push(FlyWordChunk {
                id: next_id,
                text: combined,
                trailing_emoji,
                between_emoji,
                start_secs: cur.start_secs,
                end_secs,
                seed,
                is_bg,
                font_variant,
            });
            next_id += 1;
            idx += 1;
        }
    }

    chunks
}

struct FlyEvalFrame {
    nodes: std::collections::HashMap<u32, (f64, f64, f64)>,
    items: Vec<FlyCameraNode>,
}

fn fly_settle_after(chunks: &[FlyWordChunk], idx: usize) -> f64 {
    if idx == 0 || (chunks[idx].start_secs - chunks[idx - 1].end_secs) > 1.2 {
        return 0.055;
    }
    let prev_span = (chunks[idx].start_secs - chunks[idx - 1].start_secs).max(0.14);
    let next_span = if idx + 1 < chunks.len() {
        (chunks[idx + 1].start_secs - chunks[idx].start_secs).max(0.14)
    } else {
        0.75
    };
    let chase_dur = (prev_span.min(next_span) * 0.48)
        .clamp(0.14, 0.32)
        .min(prev_span * 0.86);
    (chase_dur * 0.22).clamp(0.020, 0.065)
}

fn eval_fly_cursor(
    chunks: &[FlyWordChunk],
    position_secs: f64,
) -> Option<(f64, usize, usize, f64, f64)> {
    if chunks.is_empty() {
        return None;
    }

    let entry_dur = 0.28;
    let entry_settle = 0.055;
    let entry_lead = entry_dur - entry_settle;

    let cur_idx = chunks.iter().rposition(|c| c.start_secs <= position_secs);

    if let Some(i) = cur_idx {
        let mut chain_start = i;
        while chain_start > 0
            && (chunks[chain_start].start_secs - chunks[chain_start - 1].end_secs) <= 1.2
        {
            chain_start -= 1;
        }
        let mut chain_end = i;
        while chain_end + 1 < chunks.len()
            && (chunks[chain_end + 1].start_secs - chunks[chain_end].end_secs) <= 1.2
        {
            chain_end += 1;
        }

        let mut continuous = chain_start as f64;
        let mut rush = 0.0_f64;

        let pos_since_entry = position_secs - chunks[chain_start].start_secs;
        if pos_since_entry < entry_settle {
            let raw = ((pos_since_entry + entry_lead) / entry_dur).clamp(0.0, 1.0);
            continuous += smootherstep(raw) - 1.0;
            rush = rush.max((std::f64::consts::PI * raw).sin() * 0.72);
        }

        for k in (chain_start + 1)..=chain_end {
            let prev_span = (chunks[k].start_secs - chunks[k - 1].start_secs).max(0.14);
            let next_span = if k + 1 < chunks.len() {
                (chunks[k + 1].start_secs - chunks[k].start_secs).max(0.14)
            } else {
                0.75
            };
            let chase_dur = (prev_span.min(next_span) * 0.48)
                .clamp(0.14, 0.32)
                .min(prev_span * 0.86);
            let settle_after = (chase_dur * 0.22).clamp(0.020, 0.065);
            let raw_start = chunks[k].start_secs + settle_after - chase_dur;
            let chase_start =
                raw_start.max(chunks[k - 1].start_secs + (prev_span * 0.14).min(0.05));
            let effective_dur = ((chunks[k].start_secs + settle_after) - chase_start).max(0.08);
            let raw = (position_secs - chase_start) / effective_dur;
            if raw >= 1.0 {
                continuous += 1.0;
            } else if raw > 0.0 {
                let s_val = smootherstep(raw);
                continuous += s_val;
                rush = rush.max((std::f64::consts::PI * raw).sin());
            }
        }

        let exit_start = chunks[chain_end]
            .end_secs
            .max(chunks[chain_end].start_secs + 0.18);
        let exit_dur = 0.28;
        if (continuous - chain_end as f64).abs() < 0.99 && position_secs > exit_start {
            let p_exit = ((position_secs - exit_start) / exit_dur).clamp(0.0, 1.0);
            continuous = chain_end as f64 + smootherstep(p_exit);
            rush = rush.max((std::f64::consts::PI * p_exit).sin() * 0.85);
        }

        if position_secs > exit_start + exit_dur && chain_end + 1 < chunks.len() {
            let next_idx = chain_end + 1;
            let lead = chunks[next_idx].start_secs - position_secs;
            if lead <= 1.05 {
                let mut next_chain_end = next_idx;
                while next_chain_end + 1 < chunks.len()
                    && (chunks[next_chain_end + 1].start_secs - chunks[next_chain_end].end_secs)
                        <= 1.2
                {
                    next_chain_end += 1;
                }
                let raw = ((entry_lead - lead) / entry_dur).clamp(0.0, 1.0);
                let e = smootherstep(raw);
                let fade_in = smootherstep(((1.05 - lead) / 0.35).clamp(0.0, 1.0));
                Some((
                    (next_idx as f64 - 1.0) + e,
                    next_idx,
                    (next_idx + 2).min(next_chain_end),
                    fade_in,
                    (std::f64::consts::PI * raw).sin() * 0.72,
                ))
            } else {
                None
            }
        } else if position_secs > exit_start + exit_dur {
            None
        } else {
            let base = continuous.floor().max(0.0) as usize;
            Some((
                continuous,
                base.saturating_sub(1),
                (base + 3).min(chain_end),
                1.0,
                rush,
            ))
        }
    } else {
        let lead = chunks[0].start_secs - position_secs;
        if lead <= 1.05 {
            let mut chain_end = 0;
            while chain_end + 1 < chunks.len()
                && (chunks[chain_end + 1].start_secs - chunks[chain_end].end_secs) <= 1.2
            {
                chain_end += 1;
            }
            let raw = ((entry_lead - lead) / entry_dur).clamp(0.0, 1.0);
            let e = smootherstep(raw);
            let fade_in = smootherstep(((1.05 - lead) / 0.35).clamp(0.0, 1.0));
            Some((
                -1.0 + e,
                0,
                2.min(chain_end),
                fade_in,
                (std::f64::consts::PI * raw).sin() * 0.72,
            ))
        } else {
            None
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn eval_fly_snapshot(
    chunks: &[FlyWordChunk],
    position_secs: f64,
    s: f64,
    tlt: f64,
    blur_mult: f64,
    bounce_amp: f64,
    spread_x: f64,
    spread_y: f64,
    third_word_chance: u32,
) -> FlyEvalFrame {
    let empty = FlyEvalFrame {
        nodes: std::collections::HashMap::new(),
        items: vec![],
    };
    let Some((cursor, min_idx, max_idx, intro_alpha, active_rush)) =
        eval_fly_cursor(chunks, position_secs)
    else {
        return empty;
    };
    let lerp = |a: f64, b: f64, t: f64| -> f64 { a + (b - a) * t };
    let sx = spread_x.clamp(0.0, 1.50);
    let sy = spread_y.clamp(0.0, 1.50);
    let third_pct = u64::from(third_word_chance.min(100));

    let mut items = Vec::with_capacity((max_idx - min_idx + 1).min(4));
    let mut map = std::collections::HashMap::with_capacity(4);
    for (idx, chunk) in chunks.iter().enumerate().take(max_idx + 1).skip(min_idx) {
        let slot = idx as f64 - cursor;
        if !(-0.96..=2.25).contains(&slot) {
            continue;
        }

        // Strict Left (-1) / Right (+1) alternating forward corridors modulated by X/Y spread controls
        let side: f64 = if idx % 2 == 1 { -1.0 } else { 1.0 };

        // 3rd word probability driven directly by user Control Panel slider
        let show_third = (chunk.seed % 100) < third_pct;
        if slot > 1.38 && !show_third {
            continue;
        }

        // Backline #1 (distinct depth: clearly dimmer `0.50` & noticeably blurry `3.4 px`)
        let ox1 = side * (0.14 + 0.13 * s) * sx;
        let oy1 = -(0.09 + 0.09 * s) * sy;
        let tilt1 = side * (9.0 + 18.0 * tlt);
        let scale1 = 0.60;
        let blur1 = 3.4 * blur_mult.max(0.60);
        let op1 = 0.50;

        // Backline #2 / 3rd word (very dim `0.17` & heavily defocused `6.2 px`)
        let ox2 = side * (0.20 + 0.15 * s) * sx;
        let oy2 = -(0.13 + 0.11 * s) * sy;
        let tilt2 = side * (13.0 + 22.0 * tlt);
        let scale2 = 0.43;
        let blur2 = 6.2 * blur_mult.max(0.75);
        let op2 = 0.17;

        let (
            z_depth,
            base_scale,
            blur_radius,
            opacity,
            offset_x_norm,
            offset_y_norm,
            tilt_deg,
            is_hero,
            hero_mix,
        ) = if slot <= 0.0 {
            if slot >= -0.001 {
                (0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, true, 1.0)
            } else {
                // Camera chases PAST active word: peels off sideways past lens with directional blur
                let past = (-slot).clamp(0.0, 1.0);
                let sc = 1.0 + past * 0.58;
                let blur = past * past * 13.0 * blur_mult;
                let op = 1.0 - smootherstep((past / 0.82).clamp(0.0, 1.0));
                let ox = -side * (0.24 + 0.22 * s.max(0.35)) * sx * past;
                let oy = (0.14 * sy) * past;
                let td = side * (5.0 + 8.0 * tlt) * past;
                let hmix = 1.0 - smootherstep((past / 0.30).clamp(0.0, 1.0));
                (-past, sc, blur, op, ox, oy, td, false, hmix)
            }
        } else if slot <= 1.0 {
            let p = smootherstep(slot);
            let hmix = 1.0 - smootherstep((slot / 0.28).clamp(0.0, 1.0));
            (
                slot * 0.5,
                lerp(1.0, scale1, p),
                lerp(0.0, blur1, p),
                lerp(1.0, op1, p) * lerp(1.0, intro_alpha, p),
                ox1 * p,
                oy1 * p,
                tilt1 * p,
                slot <= 0.015,
                hmix,
            )
        } else if slot <= 2.0 {
            let mut op = if show_third {
                let p = smootherstep(slot - 1.0);
                lerp(op1, op2, p) * intro_alpha
            } else {
                let fade = 1.0 - smootherstep(((slot - 1.0) / 0.38).clamp(0.0, 1.0));
                op1 * fade * intro_alpha
            };
            op = op.clamp(0.0, 1.0);
            let p = smootherstep(slot - 1.0);
            (
                0.5 + (slot - 1.0) * 0.5,
                lerp(scale1, scale2, p),
                lerp(blur1, blur2, p),
                op,
                lerp(ox1, ox2, p),
                lerp(oy1, oy2, p),
                lerp(tilt1, tilt2, p),
                false,
                0.0,
            )
        } else {
            let p = smootherstep(((slot - 2.0) / 0.25).clamp(0.0, 1.0));
            (
                1.0 + (slot - 2.0),
                scale2 * (1.0 - 0.10 * p),
                blur2 * (1.0 + 0.3 * p),
                op2 * (1.0 - p) * intro_alpha,
                ox2 * (1.0 + 0.05 * p),
                oy2 * (1.0 + 0.06 * p),
                tilt2,
                false,
                0.0,
            )
        };

        if opacity <= 0.01 {
            continue;
        }

        // Tactile landing spring bounce right after chunk reaches frontline (`bounce_amp = 0.0` when disabled)
        let settle_idx = fly_settle_after(chunks, idx);
        let land_t = chunk.start_secs + settle_idx;
        let bt = position_secs - land_t;
        let bounce_scale = if bounce_amp > 0.001 && bt > 0.0 && bt < 0.55 && slot > -0.18 {
            let fade_exit = ((slot + 0.18) / 0.18).clamp(0.0, 1.0);
            let spring = (-11.5 * bt).exp() * (bt * 22.0).sin() * 0.24 * bounce_amp * fade_exit;
            1.0 + spring
        } else {
            1.0
        };

        // Subtle organic sustain breathing on long held words (`>= 0.85s`) after initial settle
        let chunk_dur = (chunk.end_secs - chunk.start_secs).max(0.0);
        let sustain_scale = if is_hero && chunk_dur >= 0.85 {
            let held_t = (position_secs - land_t).max(0.0);
            let ramp = smoothstep(((held_t - 0.14) / 0.32).clamp(0.0, 1.0));
            1.0 + 0.022 * (held_t * 2.1).sin() * ramp
        } else {
            1.0
        };
        let word_progress =
            ((position_secs - chunk.start_secs) / chunk_dur.max(0.22)).clamp(0.0, 1.0);

        let scale = base_scale * bounce_scale * sustain_scale;

        map.insert(chunk.id, (offset_x_norm, offset_y_norm, base_scale));
        items.push(FlyCameraNode {
            id: chunk.id,
            text: chunk.text.clone(),
            trailing_emoji: chunk.trailing_emoji.clone(),
            between_emoji: chunk.between_emoji.clone(),
            z_depth,
            scale,
            blur_radius,
            opacity: opacity.clamp(0.0, 1.0),
            offset_x_norm,
            offset_y_norm,
            tilt_deg,
            is_hero,
            rush_factor: active_rush,
            vel_x_norm: 0.0,
            vel_y_norm: 0.0,
            vel_scale: 0.0,
            hero_mix: hero_mix.clamp(0.0, 1.0),
            word_progress,
            font_variant: chunk.font_variant,
            camera_cursor: cursor,
        });
    }

    FlyEvalFrame { nodes: map, items }
}

#[allow(clippy::too_many_arguments)]
fn eval_fly_camera_mode_snapshot(
    chunks: &[FlyWordChunk],
    position_secs: f64,
    s: f64,
    tlt: f64,
    blur_mult: f64,
    bounce_amp: f64,
    arrival: FlyCameraArrivalMode,
    behind_lift: f64,
    behind_op: f64,
    behind_blur: f64,
    pass_zoom: f64,
    spread_x: f64,
    spread_y: f64,
    third_word_chance: u32,
) -> FlyEvalFrame {
    let empty = FlyEvalFrame {
        nodes: std::collections::HashMap::new(),
        items: vec![],
    };
    if chunks.is_empty() {
        return empty;
    }

    let lerp = |a: f64, b: f64, t: f64| -> f64 { a + (b - a) * t };
    let sx = spread_x.clamp(0.0, 1.50);
    let sy = spread_y.clamp(0.0, 1.50);
    let third_pct = u64::from(third_word_chance.min(100));
    let Some((cursor, min_idx, max_idx, intro_alpha, active_rush)) =
        eval_fly_cursor(chunks, position_secs)
    else {
        return empty;
    };

    let mut items = Vec::with_capacity((max_idx - min_idx + 1).min(4));
    let mut map = std::collections::HashMap::with_capacity(4);
    for (idx, chunk) in chunks.iter().enumerate().take(max_idx + 1).skip(min_idx) {
        let slot = idx as f64 - cursor;
        if !(-0.96..=2.25).contains(&slot) {
            continue;
        }

        // Decorrelated SplitMix64 random vectors so each chunk swoops & stacks across unique XY pockets
        let mix_seed = chunk.seed ^ (idx as u64).wrapping_mul(0x517C_C1B7_2722_0A95);
        let rx = fly_rand_signed(mix_seed, 0xA1B2_C3D4);
        let ry = fly_rand_signed(mix_seed, 0xE5F6_0718);
        let rt = fly_rand_signed(mix_seed, 0x293A_4B5C);
        let angle = fly_rand_signed(mix_seed, 0x7711_3355) * std::f64::consts::PI;
        let side_x: f64 = if rx >= 0.0 { 1.0 } else { -1.0 };

        let show_third = (chunk.seed % 100) < third_pct;
        if slot > 1.42 && !show_third {
            continue;
        }

        // Backline #1 sits behind frontline along genuinely randomized XY depth pockets
        let (ox1, oy1, tilt1) = match arrival {
            FlyCameraArrivalMode::ZDepthTunnel => (
                rx * (0.04 + 0.08 * s.max(0.25)) * sx,
                (-(0.05 + 0.24 * behind_lift) + ry * 0.06) * sy,
                (side_x * 4.0 + rt * 10.0) * tlt,
            ),
            FlyCameraArrivalMode::RandomSidesToCenter => (
                side_x * (0.07 + 0.25 * rx.abs()) * s.max(0.32) * sx,
                (-(0.04 + 0.22 * behind_lift) + ry * (0.14 + 0.14 * s.max(0.30))) * sy,
                (rx * 12.0 + rt * 10.0) * tlt.max(0.20),
            ),
            FlyCameraArrivalMode::WideRandomWings => (
                side_x * (0.13 + 0.29 * rx.abs()) * s.max(0.38) * sx,
                (-(0.03 + 0.20 * behind_lift) + ry * (0.20 + 0.16 * s.max(0.35))) * sy,
                (rx * 16.0 + rt * 12.0) * tlt.max(0.25),
            ),
        };
        let scale1 = 0.45;
        let blur1 = 4.6 * behind_blur.max(0.05) * blur_mult.max(0.45);
        let op1 = behind_op;

        // Backline #2 / off-screen arrival pocket swooping in from full-circle random directions
        let (ox2, oy2, tilt2) = match arrival {
            FlyCameraArrivalMode::ZDepthTunnel => (
                rx * (0.06 + 0.10 * s) * sx,
                oy1 - (0.06 + 0.05 * behind_lift) * sy,
                tilt1 * 1.25,
            ),
            FlyCameraArrivalMode::RandomSidesToCenter => (
                (angle.cos() * (0.42 + 0.30 * s.max(0.35)) + rx * 0.12) * sx,
                (angle.sin() * (0.28 + 0.22 * s.max(0.35)) + oy1 * 0.45) * sy,
                tilt1 * 1.45 + rt * 12.0 * tlt,
            ),
            FlyCameraArrivalMode::WideRandomWings => (
                (angle.cos() * (0.56 + 0.34 * s.max(0.40)) + rx * 0.15) * sx,
                (angle.sin() * (0.36 + 0.26 * s.max(0.40)) + oy1 * 0.40) * sy,
                tilt1 * 1.65 + rt * 16.0 * tlt,
            ),
        };
        let scale2 = 0.26;
        let blur2 = 9.0 * behind_blur.max(0.05) * blur_mult.max(0.55);
        let op2 = (behind_op * 0.44).clamp(0.10, 0.35);

        let (
            z_depth,
            base_scale,
            blur_radius,
            opacity,
            offset_x_norm,
            offset_y_norm,
            tilt_deg,
            is_hero,
            hero_mix,
        ) = if slot <= 0.0 {
            if slot >= -0.001 {
                (0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, true, 1.0)
            } else {
                // Rush forward straight TOWARD & THROUGH the camera lens (`1.0x -> ~3.0x`)
                let past = (-slot).clamp(0.0, 1.0);
                let pe = smootherstep(past);
                let sc = 1.0 + pe * (0.95 + 0.85 * pass_zoom);
                let blur = pe * 13.5 * blur_mult * (0.65 + 0.35 * pass_zoom);
                let op = 1.0 - smootherstep((past / 0.78).clamp(0.0, 1.0));
                let ox = -side_x * (0.03 + 0.06 * s) * sx * pe;
                let oy = (0.075 * sy) * pe;
                let td = side_x * (3.0 + 5.0 * tlt) * pe;
                let hmix = 1.0 - smootherstep((past / 0.28).clamp(0.0, 1.0));
                (-past, sc, blur, op, ox, oy, td, false, hmix)
            }
        } else if slot <= 1.0 {
            let p = smootherstep(slot);
            let hmix = 1.0 - smootherstep((slot / 0.25).clamp(0.0, 1.0));
            (
                slot * 0.5,
                lerp(1.0, scale1, p),
                lerp(0.0, blur1, p),
                lerp(1.0, op1, p) * lerp(1.0, intro_alpha, p),
                ox1 * p,
                oy1 * p,
                tilt1 * p,
                slot <= 0.015,
                hmix,
            )
        } else if slot <= 2.0 {
            let p = smootherstep(slot - 1.0);
            let op = if show_third {
                lerp(op1, op2, p) * intro_alpha
            } else {
                let fade = 1.0 - smootherstep(((slot - 1.0) / 0.40).clamp(0.0, 1.0));
                op1 * fade * intro_alpha
            };
            (
                0.5 + (slot - 1.0) * 0.5,
                lerp(scale1, scale2, p),
                lerp(blur1, blur2, p),
                op.clamp(0.0, 1.0),
                lerp(ox1, ox2, p),
                lerp(oy1, oy2, p),
                lerp(tilt1, tilt2, p),
                false,
                0.0,
            )
        } else {
            let p = smootherstep(((slot - 2.0) / 0.25).clamp(0.0, 1.0));
            (
                1.0 + (slot - 2.0),
                scale2 * (1.0 - 0.10 * p),
                blur2 * (1.0 + 0.3 * p),
                op2 * (1.0 - p) * intro_alpha,
                ox2 * (1.0 + 0.05 * p),
                oy2 * (1.0 + 0.06 * p),
                tilt2,
                false,
                0.0,
            )
        };

        if opacity <= 0.01 {
            continue;
        }

        let settle_idx = fly_settle_after(chunks, idx);
        let land_t = chunk.start_secs + settle_idx;
        let bt = position_secs - land_t;
        let bounce_scale = if bounce_amp > 0.001 && bt > 0.0 && bt < 0.55 && slot > -0.18 {
            let fade_exit = ((slot + 0.18) / 0.18).clamp(0.0, 1.0);
            let spring = (-11.5 * bt).exp() * (bt * 22.0).sin() * 0.22 * bounce_amp * fade_exit;
            1.0 + spring
        } else {
            1.0
        };

        let chunk_dur = (chunk.end_secs - chunk.start_secs).max(0.0);
        let sustain_scale = if is_hero && chunk_dur >= 0.85 {
            let held_t = (position_secs - land_t).max(0.0);
            let ramp = smoothstep(((held_t - 0.14) / 0.32).clamp(0.0, 1.0));
            1.0 + 0.022 * (held_t * 2.1).sin() * ramp
        } else {
            1.0
        };
        let word_progress =
            ((position_secs - chunk.start_secs) / chunk_dur.max(0.22)).clamp(0.0, 1.0);

        let scale = base_scale * bounce_scale * sustain_scale;
        map.insert(chunk.id, (offset_x_norm, offset_y_norm, base_scale));
        items.push(FlyCameraNode {
            id: chunk.id,
            text: chunk.text.clone(),
            trailing_emoji: chunk.trailing_emoji.clone(),
            between_emoji: chunk.between_emoji.clone(),
            z_depth,
            scale,
            blur_radius,
            opacity: opacity.clamp(0.0, 1.0),
            offset_x_norm,
            offset_y_norm,
            tilt_deg,
            is_hero,
            rush_factor: active_rush,
            vel_x_norm: 0.0,
            vel_y_norm: 0.0,
            vel_scale: 0.0,
            hero_mix: hero_mix.clamp(0.0, 1.0),
            word_progress,
            font_variant: chunk.font_variant,
            camera_cursor: cursor,
        });
    }

    FlyEvalFrame { nodes: map, items }
}

/// Dedicated `FlyCamera` Z-depth stack + random off-screen side swoop + through-camera zoom pass.
#[allow(clippy::too_many_arguments)]
#[uniffi::export]
pub fn compute_fly_camera_mode_nodes(
    chunks: &[FlyWordChunk],
    position_secs: f64,
    scatter: f64,
    tilt: f64,
    blur_strength: f64,
    bounce_strength: f64,
    arrival: FlyCameraArrivalMode,
    behind_lift: f64,
    behind_opacity: f64,
    behind_blur: f64,
    pass_zoom: f64,
    spread_x: f64,
    spread_y: f64,
    shutter_angle: f64,
    third_word_chance: u32,
) -> Vec<FlyCameraNode> {
    if chunks.is_empty() {
        return vec![];
    }

    let s = scatter.clamp(0.0, 1.0);
    let tlt = tilt.clamp(0.0, 1.0);
    let blur_mult = blur_strength.clamp(0.0, 2.0);
    let b_amp = bounce_strength.clamp(0.0, 1.5);
    let lift = behind_lift.clamp(0.0, 0.60);
    let b_op = behind_opacity.clamp(0.15, 0.85);
    let b_blur = behind_blur.clamp(0.0, 1.50);
    let pz = pass_zoom.clamp(0.40, 1.80);
    let sx = spread_x.clamp(0.0, 1.50);
    let sy = spread_y.clamp(0.0, 1.50);
    let dt_shutter = (0.015 + 0.055 * shutter_angle.clamp(0.15, 1.50)).clamp(0.014, 0.098);
    let third_pct = third_word_chance.min(100);

    let mut cur = eval_fly_camera_mode_snapshot(
        chunks,
        position_secs,
        s,
        tlt,
        blur_mult,
        b_amp,
        arrival,
        lift,
        b_op,
        b_blur,
        pz,
        sx,
        sy,
        third_pct,
    );
    let prev = eval_fly_camera_mode_snapshot(
        chunks,
        (position_secs - dt_shutter).max(0.0),
        s,
        tlt,
        blur_mult,
        b_amp,
        arrival,
        lift,
        b_op,
        b_blur,
        pz,
        sx,
        sy,
        third_pct,
    );

    for node in &mut cur.items {
        if let Some(&(px, py, psc)) = prev.nodes.get(&node.id) {
            node.vel_x_norm = (node.offset_x_norm - px) * blur_mult;
            node.vel_y_norm = (node.offset_y_norm - py) * blur_mult;
            if let Some(&(_, _, cur_base_sc)) = cur.nodes.get(&node.id) {
                node.vel_scale = (cur_base_sc - psc) * blur_mult;
            }
        }
    }

    cur.items.sort_by(|a, b| b.z_depth.total_cmp(&a.z_depth));
    cur.items
}

/// Computes instantaneous 60/120fps Fly-Through transforms with alternating diagonal entry lanes,
/// configurable optical shutter-interval velocity vectors, and optional landing bounce.
#[allow(clippy::too_many_arguments)]
#[uniffi::export]
pub fn compute_fly_camera_nodes(
    chunks: &[FlyWordChunk],
    position_secs: f64,
    scatter: f64,
    tilt: f64,
    blur_strength: f64,
    bounce_strength: f64,
    spread_x: f64,
    spread_y: f64,
    shutter_angle: f64,
    third_word_chance: u32,
) -> Vec<FlyCameraNode> {
    if chunks.is_empty() {
        return vec![];
    }

    let s = scatter.clamp(0.0, 1.0);
    let tlt = tilt.clamp(0.0, 1.0);
    let blur_mult = blur_strength.clamp(0.0, 2.0);
    let b_amp = bounce_strength.clamp(0.0, 1.5);
    let sx = spread_x.clamp(0.0, 1.50);
    let sy = spread_y.clamp(0.0, 1.50);
    let dt_shutter = (0.015 + 0.055 * shutter_angle.clamp(0.15, 1.50)).clamp(0.014, 0.098);
    let third_pct = third_word_chance.min(100);

    let mut cur = eval_fly_snapshot(
        chunks,
        position_secs,
        s,
        tlt,
        blur_mult,
        b_amp,
        sx,
        sy,
        third_pct,
    );
    let prev = eval_fly_snapshot(
        chunks,
        (position_secs - dt_shutter).max(0.0),
        s,
        tlt,
        blur_mult,
        b_amp,
        sx,
        sy,
        third_pct,
    );

    for node in &mut cur.items {
        if let Some(&(px, py, psc)) = prev.nodes.get(&node.id) {
            node.vel_x_norm = (node.offset_x_norm - px) * blur_mult;
            node.vel_y_norm = (node.offset_y_norm - py) * blur_mult;
            // Shutter zoom velocity uses depth `base_scale` so landing bounce keeps hero razor sharp.
            if let Some(&(_, _, cur_base_sc)) = cur.nodes.get(&node.id) {
                node.vel_scale = (cur_base_sc - psc) * blur_mult;
            }
        }
    }

    cur.items.sort_by(|a, b| b.z_depth.total_cmp(&a.z_depth));
    cur.items
}

/// Computes exact crossfade alphas (`0.0..=1.0`) and decoder pause state.
#[uniffi::export]
pub fn compute_wallpaper_crossfade(
    settings: NeedleSettings,
    is_playing: bool,
    has_lyrics: bool,
    seconds_since_transition: f64,
) -> WallpaperCrossfadePlan {
    let fade_dur = settings.live_wallpaper_fade_secs.clamp(0.2, 2.5);
    let t = smoothstep((seconds_since_transition / fade_dur).clamp(0.0, 1.0));
    let has_video = settings.live_wallpaper_enabled && !settings.live_wallpaper_path.is_empty();

    let wants_lyrics_takeover = is_playing
        && settings.desktop_lyrics_enabled
        && settings.lyrics_on_desktop
        && (has_lyrics || !settings.live_wallpaper_only_fade_with_lyrics);

    let live_video_alpha = if !has_video {
        0.0
    } else if wants_lyrics_takeover {
        1.0 - t
    } else if is_playing {
        if has_lyrics {
            0.25
        } else {
            1.0
        }
    } else {
        t
    };

    let desktop_lyrics_alpha = if wants_lyrics_takeover {
        t
    } else if !is_playing && settings.desktop_lyrics_enabled && settings.lyrics_on_desktop {
        1.0 - t
    } else {
        0.0
    };

    let should_pause_video_decoder =
        has_video && settings.live_wallpaper_pause_on_music && live_video_alpha <= 0.02;

    let glow_active = settings.beat_glow
        && (if settings.glow_only_when_playing {
            is_playing
        } else {
            is_playing || settings.glow_calm_when_idle
        });

    let ambient_glow_alpha = if glow_active {
        t
    } else if settings.beat_glow && !is_playing {
        1.0 - t
    } else {
        0.0
    };

    WallpaperCrossfadePlan {
        live_video_alpha,
        should_pause_video_decoder,
        desktop_lyrics_alpha,
        ambient_glow_alpha,
        show_no_lyrics_state: is_playing && !has_lyrics,
    }
}

fn pick_chunk_emojis(seed: u64, mood: LyricMood, intensity: EmojiIntensity) -> (String, String) {
    if matches!(intensity, EmojiIntensity::Off) {
        return (String::new(), String::new());
    }

    let pool: &[&str] = match mood {
        LyricMood::Romantic => &["❤️‍🔥", "✨", "🦋", "🪷", "💫", "🫶", "🤍", "🌹"],
        LyricMood::Cosmic => &["🌙", "✨", "💫", "🪽", "🪐", "⭐️", "🫧", "🤍"],
        LyricMood::Ocean => &["🌊", "🫧", "✨", "🐚", "🩵", "🦋", "💫"],
        LyricMood::Fire => &["🔥", "⚡️", "✨", "💥", "🌟", "💫", "🪩"],
        LyricMood::Melancholy => &["🤍", "🪽", "🫧", "✨", "🥀", "🌧️", "🌙"],
        LyricMood::Morning => &["☀️", "🦋", "✨", "🌸", "💫", "🪷", "🤍"],
        LyricMood::Euphoria => &["🪩", "✨", "💫", "🦋", "⚡️", "🌈", "🔥"],
        LyricMood::Groove => &["✨", "🦋", "💫", "🌙", "🪷", "🤍", "🎵", "🫧"],
    };

    let between_pool = ["✨", "💫", "🫧", "🪷", "🤍", "🌸", "⚡️"];

    let pct_trail = (seed % 100) as u8;
    let pct_between = ((seed >> 11) % 100) as u8;

    let (trail_thresh, between_thresh) = match intensity {
        EmojiIntensity::Off => (0, 0),
        EmojiIntensity::Subtle => (28, 10),
        EmojiIntensity::Balanced => (58, 26),
        EmojiIntensity::Lively => (86, 48),
    };

    let trail = if pct_trail < trail_thresh {
        pool[((seed >> 5) as usize) % pool.len()].to_string()
    } else {
        String::new()
    };

    let between = if pct_between < between_thresh {
        between_pool[((seed >> 17) as usize) % between_pool.len()].to_string()
    } else {
        String::new()
    };

    (trail, between)
}

fn fnv1a_seed(line_idx: u64, chunk_idx: u64, text: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in line_idx
        .to_le_bytes()
        .into_iter()
        .chain(chunk_idx.to_le_bytes())
    {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    for b in text.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn classify_mood(text: &str) -> LyricMood {
    let lower = text.to_ascii_lowercase();
    if contains_any(
        &lower,
        &[
            "love", "heart", "forever", "feeling", "kiss", "miss", "kaadhal", "kadhal", "nenjam",
            "uyir", "kannala", "kannal", "pyaar", "ishq", "dil", "baby", "darling", "hold me",
            "unnal", "poove", "kanna",
        ],
    ) {
        LyricMood::Romantic
    } else if contains_any(
        &lower,
        &[
            "night", "midnight", "moon", "star", "dream", "sky", "skies", "cosmos", "galaxy",
            "nilavu", "vaanam", "chand", "raat", "sapna", "shadow", "kanavu",
        ],
    ) {
        LyricMood::Cosmic
    } else if contains_any(
        &lower,
        &[
            "ocean", "sea", "wave", "tide", "water", "blue", "river", "swim", "kadal", "samundar",
        ],
    ) {
        LyricMood::Ocean
    } else if contains_any(
        &lower,
        &[
            "fire", "burn", "flame", "wild", "crazy", "heat", "blaze", "spark", "aag", "neruppu",
        ],
    ) {
        LyricMood::Fire
    } else if contains_any(
        &lower,
        &[
            "rain", "cry", "tear", "alone", "pain", "gone", "lost", "broken", "sad", "mazhai",
            "barish", "dard",
        ],
    ) {
        LyricMood::Melancholy
    } else if contains_any(
        &lower,
        &[
            "morning", "sun", "shine", "bright", "flower", "bloom", "dawn", "gold", "kaalai",
            "subah", "light", "pudhu",
        ],
    ) {
        LyricMood::Morning
    } else if contains_any(
        &lower,
        &[
            "dance", "party", "neon", "high", "fly", "free", "alive", "tonight", "vibe", "glow",
        ],
    ) {
        LyricMood::Euphoria
    } else {
        LyricMood::Groove
    }
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}

fn smoothstep(x: f64) -> f64 {
    x * x * (3.0 - 2.0 * x)
}

fn smootherstep(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::parse_lrc;

    #[test]
    fn enriches_english_and_tamil_lyrics_with_contextual_emojis() {
        let love = analyze_lyric_line_fx("Unnaley vaazhgiren kaadhal", EmojiIntensity::Balanced);
        assert_eq!(love.mood, LyricMood::Romantic);
        assert_eq!(love.primary_emoji, "❤️‍🔥");
        assert_eq!(love.accent_emojis.len(), 2);

        let cosmic =
            analyze_lyric_line_fx("Midnight dreams under neon skies", EmojiIntensity::Lively);
        assert_eq!(cosmic.mood, LyricMood::Cosmic);
        assert_eq!(cosmic.primary_emoji, "🌙");
        assert_eq!(cosmic.accent_emojis.len(), 4);

        let off = analyze_lyric_line_fx("Midnight dreams", EmojiIntensity::Off);
        assert!(off.primary_emoji.is_empty());
        assert!(off.accent_emojis.is_empty());
    }

    #[test]
    fn fly_camera_locks_hero_dead_center_with_zero_blur() {
        let doc = parse_lrc(
            "[00:01.00]<00:01.00>Slow <00:02.50>steady <00:04.00>focused <00:05.50>backline <00:07.00>deep",
            9.0,
        );
        let chunks = build_fly_chunks(&doc, true, EmojiIntensity::Lively);
        assert!(chunks.len() >= 4);

        let target = &chunks[2];
        let mid_t = target.start_secs + 0.35;
        let nodes =
            compute_fly_camera_nodes(&chunks, mid_t, 0.7, 0.5, 0.85, 0.65, 1.0, 1.0, 0.72, 40);
        let hero = nodes.iter().find(|n| n.is_hero).expect("hero chunk active");
        assert_eq!(hero.id, target.id);
        assert_eq!(hero.blur_radius, 0.0);
        assert_eq!(hero.offset_x_norm, 0.0);
        assert_eq!(hero.offset_y_norm, 0.0);
        assert_eq!(hero.tilt_deg, 0.0);
        assert!((hero.opacity - 1.0).abs() < 1e-6);
        assert!(hero.word_progress > 0.15 && hero.word_progress < 0.6);

        // Next (slot 1) sits noticeably softer & lower opacity (`~0.50`) in backline wing
        let mut upcoming: Vec<_> = nodes.iter().filter(|n| n.z_depth > 0.0).collect();
        upcoming.sort_by(|a, b| a.z_depth.total_cmp(&b.z_depth));
        assert!(!upcoming.is_empty());
        let slot1 = upcoming[0];
        assert!((slot1.opacity - 0.50).abs() < 1e-6);
        assert!(slot1.blur_radius >= 2.0);
        assert!(slot1.scale < 0.75);

        // Optional 3rd chunk (when shown) is very dim (`<= 0.18`) and on opposite alternating wing
        if let Some(slot2) = upcoming.get(1) {
            assert!(slot2.opacity <= 0.18);
            assert!(slot1.offset_x_norm * slot2.offset_x_norm < 0.0);
            assert!(slot2.blur_radius > slot1.blur_radius);
        }

        // Next step alternates arrival side cleanly without colliding
        let next_t = chunks[3].start_secs + 0.35;
        let next_nodes =
            compute_fly_camera_nodes(&chunks, next_t, 0.7, 0.5, 0.85, 0.65, 1.0, 1.0, 0.72, 40);
        let next_hero = next_nodes
            .iter()
            .find(|n| n.is_hero)
            .expect("next hero active");
        assert_eq!(next_hero.id, chunks[3].id);
        assert_eq!(next_hero.offset_x_norm, 0.0);
        if let Some(next_slot1) = next_nodes
            .iter()
            .filter(|n| n.z_depth > 0.0)
            .min_by(|a, b| a.z_depth.total_cmp(&b.z_depth))
        {
            assert!(next_slot1.offset_x_norm * slot1.offset_x_norm < 0.0);
        }
    }

    #[test]
    fn landing_bounce_lever_and_held_word_hold_work_cleanly() {
        let doc = parse_lrc("[00:01.00]<00:01.00>Foreveeeer <00:04.50>now", 6.0);
        let chunks = build_fly_chunks(&doc, false, EmojiIntensity::Off);
        // Sustained 3.5s word must remain solo and never merge with the next word.
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].text, "Foreveeeer");

        // Long held word holds hero focus all the way past 3.1s of its 3.5s hold.
        for &probe_t in &[1.25, 2.50, 4.10] {
            let nodes =
                compute_fly_camera_nodes(&chunks, probe_t, 0.6, 0.4, 0.85, 0.0, 1.0, 1.0, 0.72, 40);
            let hero = nodes
                .iter()
                .find(|n| n.is_hero)
                .expect("held word remains hero");
            assert_eq!(hero.id, chunks[0].id);
            assert_eq!(hero.blur_radius, 0.0);
            assert_eq!(hero.offset_x_norm, 0.0);
        }

        // Landing bounce (`bounce_strength = 1.0`) scales hero noticeably above `1.0` right after landing,
        // while `bounce_strength = 0.0` stays completely flat (`1.0`).
        let settle = fly_settle_after(&chunks, 0);
        let peak_t = chunks[0].start_secs + settle + 0.065;
        let bouncy =
            compute_fly_camera_nodes(&chunks, peak_t, 0.6, 0.4, 0.85, 1.0, 1.0, 1.0, 0.72, 40);
        let flat =
            compute_fly_camera_nodes(&chunks, peak_t, 0.6, 0.4, 0.85, 0.0, 1.0, 1.0, 0.72, 40);
        let bouncy_hero = bouncy.iter().find(|n| n.is_hero).expect("bouncy hero");
        let flat_hero = flat.iter().find(|n| n.is_hero).expect("flat hero");
        assert!(
            bouncy_hero.scale > 1.08,
            "expected landing pop, got {}",
            bouncy_hero.scale
        );
        assert!(
            (flat_hero.scale - 1.0).abs() < 1e-4,
            "expected disabled bounce to stay flat, got {}",
            flat_hero.scale
        );

        // Camera cursor remains completely static while held word sustains, advancing only when next word arrives,
        // while word_progress advances across the hero chunk duration for timed sweeplight wipe.
        let n_hold_a =
            compute_fly_camera_nodes(&chunks, 1.50, 0.6, 0.4, 0.85, 0.65, 1.0, 1.0, 0.72, 40);
        let n_hold_b =
            compute_fly_camera_nodes(&chunks, 3.20, 0.6, 0.4, 0.85, 0.65, 1.0, 1.0, 0.72, 40);
        let hero_a = n_hold_a.iter().find(|n| n.is_hero).expect("hero_a");
        let hero_b = n_hold_b.iter().find(|n| n.is_hero).expect("hero_b");
        assert_eq!(hero_a.camera_cursor, hero_b.camera_cursor);
        assert_eq!(hero_b.rush_factor, 0.0);
        assert!(hero_b.word_progress > hero_a.word_progress);

        // Expressive font variants rotate without consecutive duplicates, and interlude kinematics stay bounded.
        assert_ne!(chunks[0].font_variant, chunks[1].font_variant);
        let ik = compute_interlude_kinematics(1.25, 0.4);
        assert!(ik.flower_bloom > 0.5 && ik.butterfly_x_norm.abs() <= 0.4);
    }

    #[test]
    fn fly_camera_mode_stacks_behind_word_and_rushes_exiting_word_through_lens() {
        let doc = parse_lrc(
            "[00:01.00]<00:01.00>Okay <00:02.50>sollen <00:04.00>kannaala",
            6.0,
        );
        let chunks = build_fly_chunks(&doc, false, EmojiIntensity::Off);
        assert_eq!(chunks.len(), 3);

        // When chunk 0 is locked center, chunk 1 sits directly above/behind at ~50% opacity & blurry
        let hold_nodes = compute_fly_camera_mode_nodes(
            &chunks,
            1.35,
            0.58,
            0.40,
            0.85,
            0.65,
            FlyCameraArrivalMode::RandomSidesToCenter,
            0.24,
            0.50,
            0.75,
            1.25,
            0.72,
            0.62,
            0.72,
            40,
        );
        let hero = hold_nodes.iter().find(|n| n.is_hero).expect("hero locked");
        assert_eq!(hero.id, chunks[0].id);
        let behind = hold_nodes
            .iter()
            .find(|n| n.id == chunks[1].id)
            .expect("behind word visible");
        assert!(behind.offset_x_norm.hypot(behind.offset_y_norm) > 0.03);
        assert!((behind.opacity - 0.50).abs() < 1e-5);
        assert!(behind.blur_radius > 2.5);

        // Zero X spread collapses horizontal scatter while keeping vertical placement active
        let zero_x = compute_fly_camera_mode_nodes(
            &chunks,
            1.35,
            0.58,
            0.40,
            0.85,
            0.65,
            FlyCameraArrivalMode::RandomSidesToCenter,
            0.24,
            0.50,
            0.75,
            1.25,
            0.0,
            1.0,
            0.72,
            40,
        );
        let zero_x_behind = zero_x
            .iter()
            .find(|n| n.id == chunks[1].id)
            .expect("zero_x behind");
        assert!(zero_x_behind.offset_x_norm.abs() < 1e-6);

        // During transition toward chunk 1, exited chunk 0 scales large (>1.8x) with through-lens blur
        let pass_nodes = compute_fly_camera_mode_nodes(
            &chunks,
            chunks[1].start_secs + 0.16,
            0.58,
            0.40,
            0.85,
            0.65,
            FlyCameraArrivalMode::RandomSidesToCenter,
            0.24,
            0.50,
            0.75,
            1.25,
            0.72,
            0.62,
            0.72,
            40,
        );
        if let Some(exiting) = pass_nodes.iter().find(|n| n.id == chunks[0].id) {
            assert!(
                exiting.scale > 1.7,
                "expected through-camera zoom > 1.7, got {}",
                exiting.scale
            );
        }

        // Higher shutter angle produces longer optical velocity blur vectors on transitioning words
        let mid_rush_t = chunks[1].start_secs - 0.08;
        let short_shutter = compute_fly_camera_mode_nodes(
            &chunks,
            mid_rush_t,
            0.58,
            0.40,
            1.1,
            0.65,
            FlyCameraArrivalMode::RandomSidesToCenter,
            0.24,
            0.50,
            0.75,
            1.25,
            0.72,
            0.62,
            0.20,
            40,
        );
        let long_shutter = compute_fly_camera_mode_nodes(
            &chunks,
            mid_rush_t,
            0.58,
            0.40,
            1.1,
            0.65,
            FlyCameraArrivalMode::RandomSidesToCenter,
            0.24,
            0.50,
            0.75,
            1.25,
            0.72,
            0.62,
            1.35,
            40,
        );
        let short_v = short_shutter
            .iter()
            .find(|n| n.id == chunks[1].id)
            .map(|n| n.vel_x_norm.hypot(n.vel_y_norm) + n.vel_scale.abs())
            .unwrap_or(0.0);
        let long_v = long_shutter
            .iter()
            .find(|n| n.id == chunks[1].id)
            .map(|n| n.vel_x_norm.hypot(n.vel_y_norm) + n.vel_scale.abs())
            .unwrap_or(0.0);
        assert!(
            long_v > short_v,
            "expected higher shutter angle to increase blur velocity ({long_v} > {short_v})"
        );
    }

    #[test]
    fn crossfade_pauses_video_and_enables_glow_only_when_playing() {
        let s = NeedleSettings {
            live_wallpaper_path: "/tmp/wallpaper.mp4".to_string(),
            ..NeedleSettings::default()
        };

        let idle = compute_wallpaper_crossfade(s.clone(), false, false, 2.0);
        assert!((idle.live_video_alpha - 1.0).abs() < 1e-6);
        assert!(!idle.should_pause_video_decoder);
        assert_eq!(idle.ambient_glow_alpha, 0.0);

        let playing = compute_wallpaper_crossfade(s, true, true, 2.0);
        assert_eq!(playing.live_video_alpha, 0.0);
        assert!(playing.should_pause_video_decoder);
        assert!((playing.desktop_lyrics_alpha - 1.0).abs() < 1e-6);
        assert!((playing.ambient_glow_alpha - 1.0).abs() < 1e-6);
    }
}
