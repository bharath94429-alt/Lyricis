use crate::lyrics::{split_words_with_timing, LyricLine, LyricWordSpan, LyricsDocument};
use crate::now_playing::normalize_track_query;
use flate2::read::GzDecoder;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
struct YtmSession {
    #[serde(default)]
    queue: Vec<YtmQueueTrack>,
}

#[derive(Debug, Deserialize)]
struct YtmQueueTrack {
    #[serde(default)]
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artists: Vec<YtmArtist>,
    #[serde(default)]
    duration: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct YtmArtist {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize)]
struct YtmLyricsCacheEnvelope {
    #[serde(default)]
    video_id: Option<String>,
    set: Option<YtmLyricsSet>,
}

#[derive(Debug, Deserialize)]
struct YtmLyricsSet {
    #[serde(default)]
    sources: Vec<YtmLyricsSource>,
}

#[derive(Debug, Deserialize)]
struct YtmLyricsSource {
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    lines: Vec<YtmLyricsLineRaw>,
}

#[derive(Debug, Deserialize)]
struct YtmExternalTranslationFile {
    #[serde(default)]
    roman: Vec<Option<String>>,
    #[serde(default)]
    trans: Vec<Option<String>>,
}

#[derive(Debug, Deserialize)]
struct YtmLyricsLineRaw {
    #[serde(default)]
    start: f64,
    #[serde(default)]
    dur: f64,
    #[serde(default)]
    text: String,
    #[serde(default)]
    parts: Vec<YtmLyricsPartRaw>,
    #[serde(default)]
    agent: Option<String>,
    #[serde(default)]
    instrumental: bool,
    #[serde(default)]
    translations: Vec<YtmTranslationRaw>,
    #[serde(default)]
    romanization: Option<String>,
    #[serde(default)]
    timed_roman: Vec<YtmLyricsPartRaw>,
}

#[derive(Debug, Deserialize)]
struct YtmLyricsPartRaw {
    #[serde(default)]
    start: f64,
    #[serde(default)]
    dur: f64,
    #[serde(default)]
    text: String,
    #[serde(default)]
    bg: bool,
}

#[derive(Debug, Deserialize)]
struct YtmTranslationRaw {
    #[serde(default)]
    text: String,
}

/// Resolves synced/word-synced lyrics directly from the local `ytm-rs` cache directory (`app.ron`, `lyrics/`, `lyrics_cache/`).
#[uniffi::export]
pub fn load_ytm_rs_lyrics_for_track(
    support_dir: &str,
    title: &str,
    artist: &str,
    duration_secs: f64,
) -> Option<LyricsDocument> {
    let base = Path::new(support_dir);
    if !base.exists() {
        return None;
    }

    let app_ron_path = base.join("app.ron");
    let raw_ron = fs::read_to_string(&app_ron_path).ok()?;
    let config_map = parse_ron_string_map(&raw_ron)?;

    let video_id = match_video_id_from_session(&config_map, title, artist, duration_secs)?;

    // Prefer uncompressed rich JSON in `lyrics/<videoId>.json`, then `lyrics_cache/<videoId>-*.json.gz`.
    let lyrics_json_path = base.join("lyrics").join(format!("{video_id}.json"));
    if let Ok(raw) = fs::read_to_string(&lyrics_json_path) {
        if let Some(mut doc) = parse_ytm_rs_lyrics_json(&raw, Some(video_id.clone()), duration_secs)
        {
            attach_external_translations(base, &video_id, &mut doc);
            return Some(doc);
        }
    }

    let cache_dir = base.join("lyrics_cache");
    if let Ok(entries) = fs::read_dir(&cache_dir) {
        let prefix = format!("{video_id}-");
        let mut candidates: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".json.gz"))
            })
            .collect();
        candidates.sort();
        for gz_path in candidates {
            if let Ok(bytes) = fs::read(&gz_path) {
                let mut decoder = GzDecoder::new(&bytes[..]);
                let mut text = String::new();
                if decoder.read_to_string(&mut text).is_ok() {
                    if let Some(mut doc) =
                        parse_ytm_rs_lyrics_json(&text, Some(video_id.clone()), duration_secs)
                    {
                        attach_external_translations(base, &video_id, &mut doc);
                        return Some(doc);
                    }
                }
            }
        }
    }

    None
}

fn attach_external_translations(base: &Path, video_id: &str, doc: &mut LyricsDocument) {
    let needs_extra = doc
        .lines
        .iter()
        .any(|l| l.translation.is_none() && l.romanization.is_none());
    if !needs_extra {
        return;
    }
    let tr_dir = base.join("translations");
    let Ok(entries) = fs::read_dir(&tr_dir) else {
        return;
    };
    let prefix = format!("{video_id}_");
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".json"))
        })
        .collect();
    files.sort();
    for path in files {
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(parsed) = serde_json::from_str::<YtmExternalTranslationFile>(&raw) else {
            continue;
        };
        let mut attached = false;
        for (idx, line) in doc.lines.iter_mut().enumerate() {
            if line.translation.is_none() {
                if let Some(Some(t)) = parsed.trans.get(idx) {
                    let trimmed = t.trim();
                    if !trimmed.is_empty() {
                        line.translation = Some(trimmed.to_string());
                        attached = true;
                    }
                }
            }
            if line.romanization.is_none() {
                if let Some(Some(r)) = parsed.roman.get(idx) {
                    let trimmed = r.trim();
                    if !trimmed.is_empty() {
                        line.romanization = Some(trimmed.to_string());
                        attached = true;
                    }
                }
            }
        }
        if attached {
            break;
        }
    }
}

/// Parses `ytm-rs` lyrics JSON (either `{ "sources": [...] }` or cached `{ "set": { "sources": [...] } }`).
#[uniffi::export]
pub fn parse_ytm_rs_lyrics_json(
    json_str: &str,
    video_id: Option<String>,
    duration_secs: f64,
) -> Option<LyricsDocument> {
    let trimmed = json_str.trim();
    if trimmed.is_empty() {
        return None;
    }

    let (resolved_id, sources) =
        if let Ok(env) = serde_json::from_str::<YtmLyricsCacheEnvelope>(trimmed) {
            if let Some(set) = env.set {
                (video_id.or(env.video_id), set.sources)
            } else {
                let direct: YtmLyricsSet = serde_json::from_str(trimmed).ok()?;
                (video_id, direct.sources)
            }
        } else {
            let direct: YtmLyricsSet = serde_json::from_str(trimmed).ok()?;
            (video_id, direct.sources)
        };

    let best_source = sources
        .into_iter()
        .filter(|s| !s.lines.is_empty())
        .max_by_key(|s| {
            let has_parts = s.lines.iter().any(|l| !l.parts.is_empty());
            let has_times = s.lines.iter().any(|l| l.start > 0.0 || l.dur > 0.0);
            let has_extras = s
                .lines
                .iter()
                .any(|l| !l.translations.is_empty() || l.romanization.is_some());
            let provider_bonus = match s.provider.as_deref().unwrap_or("") {
                "UnisonRich" => 2500,
                "PortatoRich" => 1800,
                "BLyricsSynced" => 950,
                "BinimumSynced" => 900,
                "LrclibSynced" => 750,
                "LegatoSynced" => 550,
                _ => 0,
            };
            (
                provider_bonus
                    + i32::from(has_parts) * 1000
                    + i32::from(has_times) * 100
                    + i32::from(has_extras) * 10,
                s.lines.len(),
            )
        })?;
    let mut has_any_time = false;
    let mut has_word_parts = false;

    for l in &best_source.lines {
        if l.start > 0.0 || l.dur > 0.0 {
            has_any_time = true;
        }
        if !l.parts.is_empty() {
            has_word_parts = true;
        }
    }

    let raw_count = best_source.lines.len();
    let mut out_lines = Vec::with_capacity(raw_count);
    for idx in 0..raw_count {
        let l = &best_source.lines[idx];
        let start_s = (l.start / 1000.0).max(0.0);
        let mut end_s = ((l.start + l.dur) / 1000.0).max(start_s);
        if end_s <= start_s && has_any_time {
            if idx + 1 < raw_count {
                let next_start = (best_source.lines[idx + 1].start / 1000.0).max(start_s + 0.35);
                end_s = next_start;
            } else if duration_secs > start_s {
                end_s = duration_secs;
            } else {
                end_s = start_s + 4.0;
            }
        }

        let words: Vec<LyricWordSpan> = if !l.parts.is_empty() {
            l.parts
                .iter()
                .filter(|p| !p.text.trim().is_empty())
                .map(|p| {
                    let ws = (p.start / 1000.0).max(0.0);
                    let we = ((p.start + p.dur) / 1000.0).max(ws + 0.05);
                    LyricWordSpan {
                        text: p.text.trim().to_string(),
                        start_secs: ws,
                        end_secs: we,
                        is_bg: p.bg,
                    }
                })
                .collect()
        } else if has_any_time && !l.instrumental && !l.text.trim().is_empty() {
            split_words_with_timing(&l.text, start_s, end_s.max(start_s + 0.5))
        } else {
            vec![]
        };

        let translation = l
            .translations
            .iter()
            .map(|t| t.text.trim())
            .find(|t| !t.is_empty())
            .map(ToString::to_string);

        let romanization = l
            .romanization
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .or_else(|| {
                let joined = l
                    .timed_roman
                    .iter()
                    .map(|p| p.text.as_str())
                    .collect::<String>()
                    .trim()
                    .to_string();
                if joined.is_empty() {
                    None
                } else {
                    Some(joined)
                }
            });

        out_lines.push(LyricLine {
            start_secs: start_s,
            end_secs: end_s,
            text: l.text.trim().to_string(),
            words,
            agent: l.agent.clone(),
            is_instrumental: l.instrumental,
            romanization,
            translation,
        });
    }

    if out_lines.is_empty() {
        return None;
    }

    let source_label = if has_word_parts {
        "ytm-rs (word-synced)".to_string()
    } else if has_any_time {
        "ytm-rs (synced)".to_string()
    } else {
        "ytm-rs (plain)".to_string()
    };

    Some(LyricsDocument {
        is_synced: has_any_time,
        is_word_synced: has_word_parts,
        is_instrumental: out_lines.iter().all(|l| l.is_instrumental),
        source_label,
        video_id: resolved_id,
        lines: out_lines,
    })
}

/// Parses top-level `{ "key": "value", ... }` pairs from `ytm-rs/app.ron`,
/// handling RON string escapes (`\'`, `\u{...}`, `\xNN`), trailing commas, and comments.
fn parse_ron_string_map(raw: &str) -> Option<HashMap<String, String>> {
    let bytes = raw.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut out = HashMap::new();

    let skip_ws_and_comments = |idx: &mut usize| {
        while *idx < len {
            let b = bytes[*idx];
            if b.is_ascii_whitespace() || b == b',' {
                *idx += 1;
            } else if *idx + 1 < len && b == b'/' && bytes[*idx + 1] == b'/' {
                *idx += 2;
                while *idx < len && bytes[*idx] != b'\n' {
                    *idx += 1;
                }
            } else if *idx + 1 < len && b == b'/' && bytes[*idx + 1] == b'*' {
                *idx += 2;
                while *idx + 1 < len && !(bytes[*idx] == b'*' && bytes[*idx + 1] == b'/') {
                    *idx += 1;
                }
                *idx = (*idx + 2).min(len);
            } else {
                break;
            }
        }
    };

    skip_ws_and_comments(&mut i);
    if i < len && bytes[i] == b'{' {
        i += 1;
    }

    while i < len {
        skip_ws_and_comments(&mut i);
        if i >= len || bytes[i] == b'}' {
            break;
        }
        if bytes[i] != b'"' {
            i += 1;
            continue;
        }
        let key = read_ron_string(raw, &mut i)?;
        skip_ws_and_comments(&mut i);
        if i >= len || bytes[i] != b':' {
            continue;
        }
        i += 1;
        skip_ws_and_comments(&mut i);
        if i < len && bytes[i] == b'"' {
            let val = read_ron_string(raw, &mut i)?;
            out.insert(key, val);
        }
    }

    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn read_ron_string(raw: &str, byte_idx: &mut usize) -> Option<String> {
    if !raw[*byte_idx..].starts_with('"') {
        return None;
    }
    let mut chars = raw[*byte_idx + 1..].char_indices();
    let start_offset = *byte_idx + 1;
    let mut out = String::new();

    while let Some((rel_pos, ch)) = chars.next() {
        if ch == '"' {
            *byte_idx = start_offset + rel_pos + 1;
            return Some(out);
        }
        if ch == '\\' {
            let (_, esc) = chars.next()?;
            match esc {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '\'' => out.push('\''),
                '/' => out.push('/'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'b' => out.push('\u{0008}'),
                'f' => out.push('\u{000C}'),
                'x' => {
                    let h1 = chars.next()?.1;
                    let h2 = chars.next()?.1;
                    let mut hex = String::with_capacity(2);
                    hex.push(h1);
                    hex.push(h2);
                    if let Ok(code) = u32::from_str_radix(&hex, 16) {
                        if let Some(c) = char::from_u32(code) {
                            out.push(c);
                        }
                    }
                }
                'u' => {
                    let next = chars.next()?.1;
                    if next == '{' {
                        let mut hex = String::new();
                        for (_, c) in chars.by_ref() {
                            if c == '}' {
                                break;
                            }
                            hex.push(c);
                        }
                        if let Ok(code) = u32::from_str_radix(&hex, 16) {
                            if let Some(c) = char::from_u32(code) {
                                out.push(c);
                            }
                        }
                    } else {
                        let mut hex = String::with_capacity(4);
                        hex.push(next);
                        for _ in 0..3 {
                            hex.push(chars.next()?.1);
                        }
                        if let Ok(code) = u32::from_str_radix(&hex, 16) {
                            if let Some(c) = char::from_u32(code) {
                                out.push(c);
                            }
                        }
                    }
                }
                other => out.push(other),
            }
        } else {
            out.push(ch);
        }
    }

    None
}

fn match_video_id_from_session(
    config: &HashMap<String, String>,
    title: &str,
    artist: &str,
    duration_secs: f64,
) -> Option<String> {
    let session_raw = config.get("session")?;
    let session: YtmSession = serde_json::from_str(session_raw).ok()?;
    let target = normalize_track_query(title, artist, "");
    let t_title = target.title.to_ascii_lowercase();
    let t_artist = target.artist.to_ascii_lowercase();
    let raw_lower_title = title.trim().to_ascii_lowercase();

    let mut best: Option<(i32, String)> = None;
    for item in session.queue {
        if item.id.is_empty() {
            continue;
        }
        let q_clean = normalize_track_query(
            &item.title,
            item.artists.first().map(|a| a.name.as_str()).unwrap_or(""),
            "",
        );
        let q_title_raw = item.title.trim().to_ascii_lowercase();
        let q_title_clean = q_clean.title.to_ascii_lowercase();

        let mut score = 0;
        if q_title_raw == raw_lower_title {
            score += 120;
        } else if q_title_clean == t_title && !t_title.is_empty() {
            score += 90;
        } else if !t_title.is_empty()
            && (q_title_clean.contains(&t_title) || t_title.contains(&q_title_clean))
        {
            score += 55;
        } else {
            let t_words: Vec<&str> = t_title
                .split_whitespace()
                .filter(|w| w.len() >= 2)
                .collect();
            let q_words: Vec<&str> = q_title_clean
                .split_whitespace()
                .filter(|w| w.len() >= 2)
                .collect();
            let hits = t_words.iter().filter(|w| q_words.contains(w)).count();
            if !t_words.is_empty() && hits * 2 >= t_words.len() {
                score += (hits as i32 * 18).min(48);
            } else {
                continue;
            }
        }

        if !t_artist.is_empty() {
            let artists_joined = item
                .artists
                .iter()
                .map(|a| a.name.to_ascii_lowercase())
                .collect::<Vec<_>>()
                .join(" ");
            if artists_joined.contains(&t_artist)
                || t_artist.contains(&q_clean.artist.to_ascii_lowercase())
            {
                score += 35;
            }
        }

        if let Some(d) = item.duration {
            if duration_secs > 1.0 && (d - duration_secs).abs() < 3.5 {
                score += 20;
            }
        }

        if best.as_ref().is_none_or(|(b_score, _)| score > *b_score) {
            best = Some((score, item.id));
        }
    }

    best.map(|(_, id)| id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ytm_rs_word_synced_json_with_parts_and_translations() {
        let json = r#"{
            "sources": [{
                "lines": [
                    {
                        "start": 9500,
                        "dur": 4125,
                        "text": "I tried to reach you",
                        "parts": [
                            {"start": 9500, "dur": 269, "text": "I", "bg": false},
                            {"start": 9769, "dur": 567, "text": "tried", "bg": false},
                            {"start": 10336, "dur": 293, "text": "to", "bg": false}
                        ],
                        "agent": "v1",
                        "instrumental": false,
                        "translations": [{"text": "நான் உன்னை அடைய முயன்றேன்"}],
                        "romanization": "Naan unnai"
                    }
                ]
            }]
        }"#;
        let doc = parse_ytm_rs_lyrics_json(json, Some("abc123".into()), 180.0).unwrap();
        assert!(doc.is_synced);
        assert!(doc.is_word_synced);
        assert_eq!(doc.video_id.as_deref(), Some("abc123"));
        assert_eq!(doc.lines[0].words.len(), 3);
        assert_eq!(doc.lines[0].agent.as_deref(), Some("v1"));
        assert!(doc.lines[0].translation.is_some());
    }

    #[test]
    fn matches_session_queue_and_strips_ron_trailing_comma() {
        let ron = r#"{
            "session": "{\"queue\":[{\"id\":\"SXWIeMZy2UY\",\"title\":\"Aeroplane (From \\\"Think Indie\\\")\",\"artists\":[{\"name\":\"Paal Dabba - Topic\"}],\"duration\":169}]}",
        }"#;
        let map = parse_ron_string_map(ron).unwrap();
        let vid = match_video_id_from_session(
            &map,
            "Aeroplane (From \"Think Indie\")",
            "Paal Dabba",
            169.0,
        );
        assert_eq!(vid.as_deref(), Some("SXWIeMZy2UY"));
    }

    #[test]
    fn parses_ron_with_escaped_apostrophes_and_braced_unicode() {
        let ron = r#"{
            "session": "{\"queue\":[{\"id\":\"O-Av6mKnYBY\",\"title\":\"Don\'t Stop தேன\u{bcd}\",\"artists\":[{\"name\":\"Saurav Srisan\"}],\"duration\":190}]}",
        }"#;
        let map = parse_ron_string_map(ron).expect("ron map");
        let vid = match_video_id_from_session(&map, "Don't Stop தேன்", "Saurav Srisan", 190.0);
        assert_eq!(vid.as_deref(), Some("O-Av6mKnYBY"));
    }
}
