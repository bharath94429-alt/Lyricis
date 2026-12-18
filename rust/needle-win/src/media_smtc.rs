use crate::lyrics_fetcher::spawn_fetch_lyrics_and_art;
use crate::win_state::{decode_image_bytes, unix_now_secs, MediaCommand, RgbaImage, SharedState};
use needle_core::now_playing::{normalize_track_query, TrackSnapshot};
use needle_core::state::IslandEvent;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use windows::Foundation::TimeSpan;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

pub fn start_smtc_worker(state: SharedState, shutdown: Arc<AtomicBool>) {
    thread::spawn(move || unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        let mgr = loop {
            if shutdown.load(Ordering::Relaxed) {
                return;
            }
            if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
                if let Ok(m) = op.get() {
                    break m;
                }
            }
            thread::sleep(Duration::from_millis(800));
        };

        let mut cached_art_key = String::new();
        let mut last_poll = Instant::now() - Duration::from_secs(1);

        while !shutdown.load(Ordering::Relaxed) {
            // Drain outbound player commands immediately
            let cmds: Vec<MediaCommand> = {
                if let Ok(mut st) = state.lock() {
                    std::mem::take(&mut st.pending_media_cmds)
                } else {
                    Vec::new()
                }
            };
            if !cmds.is_empty() {
                if let Some(session) = pick_active_session(&mgr) {
                    for c in cmds {
                        match c {
                            MediaCommand::PlayPause => {
                                let _ = session.TryTogglePlayPauseAsync();
                            }
                            MediaCommand::Next => {
                                let _ = session.TrySkipNextAsync();
                            }
                            MediaCommand::Previous => {
                                let _ = session.TrySkipPreviousAsync();
                            }
                            MediaCommand::SeekSecs(secs) => {
                                let ticks = (secs.max(0.0) * 10_000_000.0) as i64;
                                let _ = session.TryChangePlaybackPositionAsync(
                                    TimeSpan { Duration: ticks }.Duration,
                                );
                            }
                        }
                    }
                    last_poll = Instant::now() - Duration::from_secs(1);
                }
            }

            if last_poll.elapsed() >= Duration::from_millis(320) {
                last_poll = Instant::now();
                poll_smtc(&mgr, &state, &mut cached_art_key);
            }

            thread::sleep(Duration::from_millis(60));
        }
    });
}

fn pick_active_session(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
) -> Option<GlobalSystemMediaTransportControlsSession> {
    if let Ok(sessions) = mgr.GetSessions() {
        let count = sessions.Size().unwrap_or(0);
        // Prefer actively Playing session (especially ytm-rs), else current session
        let mut fallback: Option<GlobalSystemMediaTransportControlsSession> = None;
        for i in 0..count {
            if let Ok(s) = sessions.GetAt(i) {
                let app_id = s
                    .SourceAppUserModelId()
                    .map(|h| h.to_string().to_lowercase())
                    .unwrap_or_default();
                let playing = s
                    .GetPlaybackInfo()
                    .and_then(|pi| pi.PlaybackStatus())
                    .map(|st| {
                        st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing
                    })
                    .unwrap_or(false);
                if playing && (app_id.contains("ytm") || app_id.contains("yts")) {
                    return Some(s);
                }
                if playing && fallback.is_none() {
                    fallback = Some(s);
                }
            }
        }
        if fallback.is_some() {
            return fallback;
        }
    }
    mgr.GetCurrentSession().ok()
}

fn poll_smtc(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
    state: &SharedState,
    cached_art_key: &mut String,
) {
    let browser_videos = state
        .lock()
        .map(|s| s.settings.browser_videos)
        .unwrap_or(true);

    let Some(session) = pick_active_session(mgr) else {
        update_no_track(state, cached_art_key);
        return;
    };

    let raw_id = session
        .SourceAppUserModelId()
        .map(|h| h.to_string())
        .unwrap_or_default();
    let lower_id = raw_id.to_lowercase();
    let is_browser = lower_id.contains("chrome")
        || lower_id.contains("msedge")
        || lower_id.contains("firefox")
        || lower_id.contains("brave")
        || lower_id.contains("opera")
        || lower_id.contains("vivaldi")
        || lower_id.contains("zen")
        || lower_id.contains("arc")
        || lower_id.contains("floorp")
        || lower_id.contains("waterfox");
    if is_browser && !browser_videos {
        update_no_track(state, cached_art_key);
        return;
    }

    let Ok(props_op) = session.TryGetMediaPropertiesAsync() else {
        return;
    };
    let Ok(props) = props_op.get() else {
        return;
    };
    let raw_title = props.Title().map(|h| h.to_string()).unwrap_or_default();
    if raw_title.trim().is_empty() {
        update_no_track(state, cached_art_key);
        return;
    }
    let raw_artist = props.Artist().map(|h| h.to_string()).unwrap_or_default();
    let raw_album = props
        .AlbumTitle()
        .map(|h| h.to_string())
        .unwrap_or_default();

    let cleaned = normalize_track_query(&raw_title, &raw_artist, &raw_album);
    let title = cleaned.title;
    let artist = cleaned.artist;
    let album = cleaned.album;
    let is_ytm_rs = lower_id.contains("ytm") || lower_id.contains("yts");
    let is_youtube = is_ytm_rs || is_browser || lower_id.contains("youtube");

    let playback_info = session.GetPlaybackInfo().ok();
    let is_playing = playback_info
        .as_ref()
        .and_then(|p| p.PlaybackStatus().ok())
        .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);
    let rate = playback_info
        .as_ref()
        .and_then(|p| p.PlaybackRate().ok())
        .and_then(|r| r.Value().ok())
        .filter(|r| *r > 0.05)
        .unwrap_or(if is_playing { 1.0 } else { 0.0 });

    let timeline = session.GetTimelineProperties().ok();
    let (elapsed_secs, duration_secs, anchor_unix) = if let Some(ref tl) = timeline {
        let pos = tl
            .Position()
            .map(|t| (t.Duration as f64 / 10_000_000.0).max(0.0))
            .unwrap_or(0.0);
        let dur = tl
            .EndTime()
            .map(|t| (t.Duration as f64 / 10_000_000.0).max(0.0))
            .unwrap_or(0.0);
        // Convert WinRT DateTime (`UniversalTime` 100ns since 1601-01-01) -> Unix seconds cleanly
        let last_ut = tl.LastUpdatedTime().map(|d| d.UniversalTime).unwrap_or(0);
        let unix = if last_ut > 116_444_736_000_000_000 {
            ((last_ut - 116_444_736_000_000_000) as f64) / 10_000_000.0
        } else {
            unix_now_secs()
        };
        (pos, dur, unix)
    } else {
        (0.0, 0.0, unix_now_secs())
    };

    let track_key = format!(
        "{}|{}|{}",
        title.to_lowercase(),
        artist.to_lowercase(),
        (duration_secs.round() as i64)
    );
    let source_name = friendly_source_name(&raw_id);

    // Fetch SMTC thumbnail only when track key changed
    let mut smtc_art: Option<RgbaImage> = None;
    let track_changed = *cached_art_key != track_key;
    if track_changed {
        if let Ok(thumb_ref) = props.Thumbnail() {
            smtc_art = read_thumbnail_rgba(&thumb_ref);
        }
    }

    let snap = TrackSnapshot {
        title,
        artist,
        album,
        bundle_id: raw_id,
        source_name,
        source_symbol: "music.note".to_string(),
        is_browser,
        is_ytm_rs,
        is_youtube,
        domain_hint: None,
        favicon_url: None,
        duration_secs,
        elapsed_secs,
        playback_rate: rate,
        timestamp_unix_secs: anchor_unix,
        is_playing,
        is_explicit: false,
        artwork_base64: None,
        artwork_mime: None,
        track_key: track_key.clone(),
    };

    let mut fetch_args: Option<(TrackSnapshot, u64, bool)> = None;
    if let Ok(mut st) = state.lock() {
        let old_key = st.last_track_key.clone();
        let was_playing = st.was_playing;
        st.current_track = Some(snap.clone());
        let playing = snap.is_playing;
        let _ = st
            .engine
            .apply_island_event(IslandEvent::PlaybackStateChanged {
                is_playing: playing,
            });
        if playing != was_playing {
            st.was_playing = playing;
            st.transition_at = Instant::now();
        }
        st.live_elapsed_secs = snap.elapsed_secs;

        if track_key != old_key {
            st.last_track_key = track_key.clone();
            st.track_gen = st.track_gen.wrapping_add(1);
            *cached_art_key = track_key;
            let has_smtc_art = smtc_art.is_some();
            if let Some(img) = smtc_art {
                st.track_artwork = Some(img);
            } else {
                st.track_artwork = None;
            }
            st.refresh_effective_artwork();
            let _ = st.engine.apply_island_event(IslandEvent::TrackChanged);
            st.island_state = st.engine.island_snapshot();
            fetch_args = Some((snap, st.track_gen, !has_smtc_art));
        }
        st.recompute_crossfade(false);
    }

    if let Some((t, gen, need_art)) = fetch_args {
        spawn_fetch_lyrics_and_art(state.clone(), t, gen, need_art);
    }
}

fn update_no_track(state: &SharedState, cached_art_key: &mut String) {
    if let Ok(mut st) = state.lock() {
        if st.current_track.is_some() {
            cached_art_key.clear();
            st.current_track = None;
            st.last_track_key.clear();
            st.live_elapsed_secs = 0.0;
            st.track_artwork = None;
            st.lyrics_doc = None;
            st.line_fx_map.clear();
            st.fly_chunks.clear();
            st.refresh_effective_artwork();
            if st.was_playing {
                st.was_playing = false;
                st.transition_at = Instant::now();
            }
            st.recompute_crossfade(false);
        }
    }
}

fn read_thumbnail_rgba(
    thumb: &windows::Storage::Streams::IRandomAccessStreamReference,
) -> Option<RgbaImage> {
    let stream = thumb.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 12 * 1024 * 1024 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let loaded = reader.LoadAsync(size).ok()?.get().ok()?;
    if loaded == 0 {
        return None;
    }
    let mut buf = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut buf).ok()?;
    decode_image_bytes(&buf, 1024)
}

fn friendly_source_name(app_id: &str) -> String {
    let low = app_id.to_lowercase();
    if low.contains("ytm") || low.contains("yts") {
        "ytm-rs".to_string()
    } else if low.contains("spotify") {
        "Spotify".to_string()
    } else if low.contains("applemusic") || low.contains("itunes") {
        "Apple Music".to_string()
    } else if low.contains("chrome") {
        "Chrome".to_string()
    } else if low.contains("msedge") {
        "Edge".to_string()
    } else if low.contains("firefox") {
        "Firefox".to_string()
    } else if low.is_empty() {
        "System Media".to_string()
    } else {
        app_id
            .split(['\\', '/', '!', '.'])
            .next_back()
            .unwrap_or(app_id)
            .to_string()
    }
}
