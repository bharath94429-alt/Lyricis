use crate::error::NeedleError;
use crate::now_playing::{is_label_or_generic_channel, normalize_track_query, primary_artist_name};
use serde::{Deserialize, Serialize};

/// A single word/syllable slice inside a lyric line with smooth timing interpolation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct LyricWordSpan {
    pub text: String,
    pub start_secs: f64,
    pub end_secs: f64,
    pub is_bg: bool,
}

/// A parsed line of synced, word-synced, or plain lyrics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct LyricLine {
    pub start_secs: f64,
    pub end_secs: f64,
    pub text: String,
    pub words: Vec<LyricWordSpan>,
    pub agent: Option<String>,
    pub is_instrumental: bool,
    pub romanization: Option<String>,
    pub translation: Option<String>,
}

/// Complete lyrics document for a track.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct LyricsDocument {
    pub is_synced: bool,
    pub is_word_synced: bool,
    pub is_instrumental: bool,
    pub source_label: String,
    pub video_id: Option<String>,
    pub lines: Vec<LyricLine>,
}

/// Per-word progress `[0.0, 1.0]` for rising letter-by-letter / karaoke wipe animation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct WordProgress {
    pub text: String,
    pub progress: f64,
    pub is_bg: bool,
}

/// Active playback frame returned to Notch Island, Desktop Lyrics, and Lock Screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct LyricPlaybackFrame {
    pub active_line_index: Option<u32>,
    pub line_progress: f64,
    pub active_words: Vec<WordProgress>,
    pub is_instrumental_break: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrclibEntry {
    #[serde(default)]
    track_name: Option<String>,
    #[serde(default)]
    artist_name: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    instrumental: bool,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    synced_lyrics: Option<String>,
}

/// Builds a prioritized list of LRCLIB lookup URLs handling topic/label YouTube channels cleanly.
#[uniffi::export]
pub fn build_lrclib_search_urls(
    title: &str,
    artist: &str,
    album: &str,
    duration_secs: f64,
) -> Vec<String> {
    let cleaned = normalize_track_query(title, artist, album);
    let primary_art = primary_artist_name(&cleaned.artist);
    let artist_is_label = is_label_or_generic_channel(&cleaned.artist);

    let mut urls = Vec::new();
    let mut push_unique = |u: String| {
        if !urls.contains(&u) {
            urls.push(u);
        }
    };

    if !cleaned.title.is_empty() && !primary_art.is_empty() && !artist_is_label {
        let mut parts = vec![
            format!("track_name={}", url_encode(&cleaned.title)),
            format!("artist_name={}", url_encode(&primary_art)),
        ];
        if !cleaned.album.is_empty() {
            parts.push(format!("album_name={}", url_encode(&cleaned.album)));
        }
        if duration_secs > 1.0 {
            parts.push(format!("duration={}", duration_secs.round() as u64));
        }
        push_unique(format!("https://lrclib.net/api/get?{}", parts.join("&")));
        push_unique(format!(
            "https://lrclib.net/api/search?track_name={}&artist_name={}",
            url_encode(&cleaned.title),
            url_encode(&primary_art)
        ));
    }

    if !cleaned.title.is_empty() && !primary_art.is_empty() && !artist_is_label {
        let q = format!("{} {}", cleaned.title, primary_art);
        push_unique(format!(
            "https://lrclib.net/api/search?q={}",
            url_encode(q.trim())
        ));
    }

    if !cleaned.title.is_empty() {
        push_unique(format!(
            "https://lrclib.net/api/search?q={}",
            url_encode(&cleaned.title)
        ));
        if let Some((base, _)) = cleaned.title.split_once(" - ") {
            let b = base.trim();
            if b.len() >= 2 {
                push_unique(format!("https://lrclib.net/api/search?q={}", url_encode(b)));
            }
        }
    }

    urls
}

/// Builds a LRCLIB `/api/get` URL for exact track metadata lookup.
#[uniffi::export]
pub fn build_lrclib_url(title: &str, artist: &str, album: &str, duration_secs: f64) -> String {
    let cleaned = normalize_track_query(title, artist, album);
    let mut parts = vec![
        format!("track_name={}", url_encode(&cleaned.title)),
        format!("artist_name={}", url_encode(&cleaned.artist)),
    ];
    if !cleaned.album.is_empty() {
        parts.push(format!("album_name={}", url_encode(&cleaned.album)));
    }
    if duration_secs > 1.0 {
        parts.push(format!("duration={}", duration_secs.round() as u64));
    }
    format!("https://lrclib.net/api/get?{}", parts.join("&"))
}

/// Builds a LRCLIB `/api/search` URL as fallback when exact metadata misses.
#[uniffi::export]
pub fn build_lrclib_search_url(title: &str, artist: &str) -> String {
    let cleaned = normalize_track_query(title, artist, "");
    format!(
        "https://lrclib.net/api/search?track_name={}&artist_name={}",
        url_encode(&cleaned.title),
        url_encode(&cleaned.artist)
    )
}

/// Builds a broad LRCLIB free-text `/api/search?q=...` URL (ideal for YouTube titles).
#[uniffi::export]
pub fn build_lrclib_query_url(title: &str, artist: &str) -> String {
    let cleaned = normalize_track_query(title, artist, "");
    let q = format!("{} {}", cleaned.title, cleaned.artist)
        .trim()
        .to_string();
    format!("https://lrclib.net/api/search?q={}", url_encode(&q))
}

/// Parses LRCLIB response JSON and selects the best-matching entry scored by
/// synced coverage, track title/artist similarity, and duration match.
#[uniffi::export]
pub fn parse_lrclib_json_for_track(
    json_str: &str,
    title: &str,
    artist: &str,
    duration_secs: f64,
) -> Result<LyricsDocument, NeedleError> {
    let trimmed = json_str.trim();
    if trimmed.is_empty() {
        return Err(NeedleError::InvalidJson {
            detail: "empty lrclib payload".to_string(),
        });
    }
    if trimmed.starts_with('[') {
        let entries: Vec<LrclibEntry> =
            serde_json::from_str(trimmed).map_err(|e| NeedleError::InvalidJson {
                detail: e.to_string(),
            })?;
        let cleaned = normalize_track_query(title, artist, "");
        let target_title = cleaned.title.to_ascii_lowercase();
        let target_artist = primary_artist_name(&cleaned.artist).to_ascii_lowercase();
        let target_tokens: Vec<&str> = target_title.split_whitespace().collect();

        let score_entry = |entry: &LrclibEntry| -> i32 {
            let has_synced = entry
                .synced_lyrics
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty());
            let has_plain = entry
                .plain_lyrics
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty());
            if !has_synced && !has_plain && !entry.instrumental {
                return -10_000;
            }
            let mut sc = if has_synced {
                1200
            } else if has_plain {
                220
            } else {
                40
            };

            if !target_title.is_empty() {
                if let Some(et) = entry.track_name.as_deref() {
                    let e_low = normalize_track_query(et, "", "").title.to_ascii_lowercase();
                    if e_low == target_title {
                        sc += 450;
                    } else if e_low.contains(&target_title) || target_title.contains(&e_low) {
                        sc += 260;
                    } else if !target_tokens.is_empty() {
                        let overlap = target_tokens
                            .iter()
                            .filter(|t| t.len() >= 2 && e_low.contains(*t))
                            .count();
                        if overlap == 0 {
                            sc -= 260;
                        } else {
                            sc += (overlap as i32 * 90).min(240);
                        }
                    }
                }
            }

            if !target_artist.is_empty() && !is_label_or_generic_channel(&target_artist) {
                if let Some(ea) = entry.artist_name.as_deref() {
                    let ea_low = ea.to_ascii_lowercase();
                    if ea_low == target_artist
                        || ea_low.contains(&target_artist)
                        || target_artist.contains(&ea_low)
                    {
                        sc += 240;
                    }
                }
            }

            if duration_secs > 5.0 {
                if let Some(ed) = entry.duration.filter(|d| *d > 5.0) {
                    let diff = (ed - duration_secs).abs();
                    if diff <= 2.5 {
                        sc += 360;
                    } else if diff <= 6.0 {
                        sc += 180;
                    } else if diff <= 15.0 {
                        sc += 40;
                    } else if diff > 25.0 {
                        sc -= 420;
                    }
                }
            }
            sc
        };

        if let Some((best_score, best)) = entries
            .iter()
            .map(|e| (score_entry(e), e))
            .max_by_key(|(s, _)| *s)
        {
            if best_score > -5000 {
                if let Some(synced) = best
                    .synced_lyrics
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                {
                    return Ok(parse_lrc(synced, duration_secs));
                }
                if best.instrumental {
                    return Ok(LyricsDocument {
                        is_synced: false,
                        is_word_synced: false,
                        is_instrumental: true,
                        source_label: "LRCLIB".to_string(),
                        video_id: None,
                        lines: vec![],
                    });
                }
                if let Some(plain) = best
                    .plain_lyrics
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                {
                    return Ok(parse_plain_lyrics(plain, "LRCLIB"));
                }
            }
        }
        return Ok(LyricsDocument {
            is_synced: false,
            is_word_synced: false,
            is_instrumental: false,
            source_label: "LRCLIB".to_string(),
            video_id: None,
            lines: vec![],
        });
    }

    let entry: LrclibEntry =
        serde_json::from_str(trimmed).map_err(|e| NeedleError::InvalidJson {
            detail: e.to_string(),
        })?;
    if entry.instrumental {
        return Ok(LyricsDocument {
            is_synced: false,
            is_word_synced: false,
            is_instrumental: true,
            source_label: "LRCLIB".to_string(),
            video_id: None,
            lines: vec![],
        });
    }
    if let Some(synced) = entry
        .synced_lyrics
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        return Ok(parse_lrc(synced, duration_secs));
    }
    if let Some(plain) = entry
        .plain_lyrics
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        return Ok(parse_plain_lyrics(plain, "LRCLIB"));
    }
    Ok(LyricsDocument {
        is_synced: false,
        is_word_synced: false,
        is_instrumental: false,
        source_label: "LRCLIB".to_string(),
        video_id: None,
        lines: vec![],
    })
}

/// Parses either a single LRCLIB object or a search result array.
#[uniffi::export]
pub fn parse_lrclib_json(
    json_str: &str,
    duration_secs: f64,
) -> Result<LyricsDocument, NeedleError> {
    parse_lrclib_json_for_track(json_str, "", "", duration_secs)
}

/// Parses standard LRC `[mm:ss.xx]` timestamps and synthesizes word timings.
#[uniffi::export]
pub fn parse_lrc(lrc_text: &str, duration_secs: f64) -> LyricsDocument {
    struct ParsedLrcLine {
        start: f64,
        text: String,
        timed_words: Vec<(f64, String)>,
    }

    let mut parsed: Vec<ParsedLrcLine> = Vec::new();
    let mut lrc_offset_secs = 0.0_f64;
    for raw_line in lrc_text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let mut cursor = line;
        let mut timestamps = Vec::new();
        while cursor.starts_with('[') {
            if let Some(close) = cursor.find(']') {
                let tag = &cursor[1..close];
                if let Some(off_ms_str) = tag
                    .strip_prefix("offset:")
                    .or_else(|| tag.strip_prefix("OFFSET:"))
                {
                    if let Ok(ms) = off_ms_str.trim().parse::<f64>() {
                        if ms.is_finite() {
                            lrc_offset_secs = (ms / 1000.0).clamp(-15.0, 15.0);
                        }
                    }
                } else if let Some(ts) = parse_lrc_timestamp(tag) {
                    timestamps.push(ts);
                }
                cursor = &cursor[close + 1..];
            } else {
                break;
            }
        }
        let raw_text = cursor.trim();
        let (lyric_text, timed_words) = parse_enhanced_words(raw_text);
        if timestamps.is_empty() {
            continue;
        }
        for ts in timestamps {
            let adjusted_ts = (ts + lrc_offset_secs).max(0.0);
            let shifted_words = timed_words
                .iter()
                .map(|(wt, word)| ((*wt + lrc_offset_secs).max(adjusted_ts), word.clone()))
                .collect();
            parsed.push(ParsedLrcLine {
                start: adjusted_ts,
                text: lyric_text.clone(),
                timed_words: shifted_words,
            });
        }
    }

    parsed.sort_by(|a, b| a.start.total_cmp(&b.start));

    let mut lines = Vec::with_capacity(parsed.len());
    let mut has_any_word_tags = false;
    for i in 0..parsed.len() {
        let start = parsed[i].start;
        let end = if i + 1 < parsed.len() {
            parsed[i + 1].start.max(start + 0.35)
        } else if duration_secs > start {
            duration_secs
        } else {
            start + 4.0
        };
        let text = parsed[i].text.clone();
        let is_inst = text.is_empty() || text == "♪" || text == "...";
        let words = if is_inst {
            vec![]
        } else if !parsed[i].timed_words.is_empty() {
            has_any_word_tags = true;
            finalize_enhanced_words(&parsed[i].timed_words, start, end)
        } else {
            split_words_with_timing(&text, start, end)
        };
        lines.push(LyricLine {
            start_secs: start,
            end_secs: end,
            text,
            words,
            agent: None,
            is_instrumental: is_inst,
            romanization: None,
            translation: None,
        });
    }

    LyricsDocument {
        is_synced: !lines.is_empty(),
        is_word_synced: has_any_word_tags,
        is_instrumental: false,
        source_label: "LRCLIB (synced)".to_string(),
        video_id: None,
        lines,
    }
}

pub fn parse_plain_lyrics(plain_text: &str, source_label: &str) -> LyricsDocument {
    let lines = plain_text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| LyricLine {
            start_secs: 0.0,
            end_secs: 0.0,
            text: l.to_string(),
            words: vec![],
            agent: None,
            is_instrumental: false,
            romanization: None,
            translation: None,
        })
        .collect();
    LyricsDocument {
        is_synced: false,
        is_word_synced: false,
        is_instrumental: false,
        source_label: format!("{source_label} (plain)"),
        video_id: None,
        lines,
    }
}

/// Evaluates the active line and per-word rising animation progress at `position_secs`.
#[uniffi::export]
pub fn compute_lyric_frame(doc: &LyricsDocument, position_secs: f64) -> LyricPlaybackFrame {
    if !doc.is_synced || doc.lines.is_empty() {
        return LyricPlaybackFrame {
            active_line_index: None,
            line_progress: 0.0,
            active_words: vec![],
            is_instrumental_break: false,
        };
    }

    let mut active_idx: Option<usize> = None;
    for (idx, line) in doc.lines.iter().enumerate() {
        if position_secs >= line.start_secs {
            active_idx = Some(idx);
        } else {
            break;
        }
    }

    let Some(idx) = active_idx else {
        return LyricPlaybackFrame {
            active_line_index: None,
            line_progress: 0.0,
            active_words: vec![],
            is_instrumental_break: position_secs < doc.lines[0].start_secs
                && doc.lines[0].start_secs > 3.0,
        };
    };

    let line = &doc.lines[idx];
    let span = (line.end_secs - line.start_secs).max(0.25);
    let line_progress = ((position_secs - line.start_secs) / span).clamp(0.0, 1.0);
    let active_words = line
        .words
        .iter()
        .map(|w| {
            let w_span = (w.end_secs - w.start_secs).max(0.04);
            let p = ((position_secs - w.start_secs) / w_span).clamp(0.0, 1.0);
            WordProgress {
                text: w.text.clone(),
                progress: p,
                is_bg: w.is_bg,
            }
        })
        .collect();

    let is_instrumental_break = line.is_instrumental || (line.text.trim().is_empty() && span > 2.5);

    LyricPlaybackFrame {
        active_line_index: Some(idx as u32),
        line_progress,
        active_words,
        is_instrumental_break,
    }
}

fn parse_enhanced_words(raw: &str) -> (String, Vec<(f64, String)>) {
    if !raw.contains('<') {
        return (raw.to_string(), vec![]);
    }
    let mut clean_parts: Vec<String> = Vec::new();
    let mut timed: Vec<(f64, String)> = Vec::new();
    let mut rest = raw;
    let mut active_ts: Option<f64> = None;

    while !rest.is_empty() {
        if let Some(open) = rest.find('<') {
            let before = rest[..open].trim();
            if !before.is_empty() {
                for tok in before.split_whitespace() {
                    clean_parts.push(tok.to_string());
                    if let Some(ts) = active_ts {
                        timed.push((ts, tok.to_string()));
                    }
                }
            }
            let after_open = &rest[open + 1..];
            if let Some(close) = after_open.find('>') {
                let tag = &after_open[..close];
                if let Some(ts) = parse_lrc_timestamp(tag) {
                    active_ts = Some(ts);
                }
                rest = &after_open[close + 1..];
                continue;
            }
        }
        let rem = rest.trim();
        if !rem.is_empty() {
            for tok in rem.split_whitespace() {
                clean_parts.push(tok.to_string());
                if let Some(ts) = active_ts {
                    timed.push((ts, tok.to_string()));
                }
            }
        }
        break;
    }

    if timed.is_empty() {
        return (raw.to_string(), vec![]);
    }
    (clean_parts.join(" "), timed)
}

fn finalize_enhanced_words(
    raw_words: &[(f64, String)],
    line_start: f64,
    line_end: f64,
) -> Vec<LyricWordSpan> {
    let mut out = Vec::with_capacity(raw_words.len());
    for i in 0..raw_words.len() {
        let st = raw_words[i].0.max(line_start);
        let en = if i + 1 < raw_words.len() {
            raw_words[i + 1].0.max(st + 0.12)
        } else {
            line_end.max(st + 0.25)
        };
        out.push(LyricWordSpan {
            text: raw_words[i].1.clone(),
            start_secs: st,
            end_secs: en,
            is_bg: false,
        });
    }
    out
}

pub fn split_words_with_timing(text: &str, start: f64, end: f64) -> Vec<LyricWordSpan> {
    let raw_words: Vec<&str> = text.split_whitespace().collect();
    if raw_words.is_empty() {
        return vec![];
    }
    let total_chars: usize = raw_words.iter().map(|w| w.chars().count().max(1)).sum();
    let total_dur = (end - start).max(0.22) * 0.86;
    let mut cursor = start;
    let mut spans = Vec::with_capacity(raw_words.len());
    let word_count = raw_words.len();
    for (idx, word) in raw_words.iter().enumerate() {
        let weight = word.chars().count().max(1) as f64 / total_chars.max(1) as f64;
        let word_dur = (total_dur * weight).max(0.06);
        let word_end = if idx + 1 == word_count {
            end.max(cursor + word_dur)
        } else {
            (cursor + word_dur).min(end)
        };
        spans.push(LyricWordSpan {
            text: (*word).to_string(),
            start_secs: cursor,
            end_secs: word_end,
            is_bg: false,
        });
        cursor = word_end;
    }
    spans
}

fn parse_lrc_timestamp(tag: &str) -> Option<f64> {
    let (min_part, rest) = tag.split_once(':')?;
    let mins: f64 = min_part.trim().parse().ok()?;
    let sec_normalized = rest.trim().replace(':', ".");
    let secs: f64 = sec_normalized.parse().ok()?;
    if mins.is_finite() && secs.is_finite() && mins >= 0.0 && secs >= 0.0 {
        Some(mins * 60.0 + secs)
    } else {
        None
    }
}

fn url_encode(input: &str) -> String {
    input
        .bytes()
        .flat_map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                vec![b as char]
            }
            b' ' => vec!['+'],
            other => format!("%{other:02X}").chars().collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synced_lrc_and_interpolates_words() {
        let doc = parse_lrc("[00:10.00]Hello bright world\n[00:14.00]Next line", 30.0);
        assert!(doc.is_synced);
        assert_eq!(doc.lines.len(), 2);
        let frame = compute_lyric_frame(&doc, 12.0);
        assert_eq!(frame.active_line_index, Some(0));
        assert!((frame.line_progress - 0.5).abs() < 1e-6);
        assert_eq!(frame.active_words.len(), 3);
        assert!(frame.active_words[0].progress > 0.99);
    }

    #[test]
    fn scores_lrclib_search_results_by_duration_and_title() {
        let payload = r#"[
            {"trackName":"Wrong Slowed","artistName":"Random","duration":290.0,"syncedLyrics":"[00:01.00]wrong"},
            {"trackName":"Aeroplane","artistName":"Paal Dabba","duration":169.0,"syncedLyrics":"[00:08.50]Real match line"}
        ]"#;
        let doc = parse_lrclib_json_for_track(
            payload,
            "Aeroplane (Official Video)",
            "Paal Dabba - Topic",
            169.0,
        )
        .unwrap();
        assert_eq!(doc.lines[0].text, "Real match line");
    }
}
