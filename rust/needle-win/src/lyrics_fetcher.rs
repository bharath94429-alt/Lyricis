use crate::win_state::{decode_image_bytes, ytm_rs_support_dir, RgbaImage, SharedState};
use needle_core::lyrics::{build_lrclib_search_urls, parse_lrclib_json_for_track, LyricsDocument};
use needle_core::now_playing::{build_artwork_search_url, TrackSnapshot};
use needle_core::ytm_rs::load_ytm_rs_lyrics_for_track;
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

struct Cache {
    docs: HashMap<String, LyricsDocument>,
    order: VecDeque<String>,
}

static LYRICS_CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();

fn cache() -> &'static Mutex<Cache> {
    LYRICS_CACHE.get_or_init(|| {
        Mutex::new(Cache {
            docs: HashMap::new(),
            order: VecDeque::new(),
        })
    })
}

fn cache_store(key: String, doc: LyricsDocument) {
    if let Ok(mut c) = cache().lock() {
        if !c.docs.contains_key(&key) {
            while c.order.len() >= 8 {
                if let Some(old) = c.order.pop_front() {
                    c.docs.remove(&old);
                }
            }
            c.order.push_back(key.clone());
        }
        c.docs.insert(key, doc);
    }
}

fn cache_get(key: &str) -> Option<LyricsDocument> {
    cache().lock().ok().and_then(|c| c.docs.get(key).cloned())
}

pub fn spawn_fetch_lyrics_and_art(
    state: SharedState,
    track: TrackSnapshot,
    track_gen: u64,
    need_artwork: bool,
) {
    thread::spawn(move || {
        fetch_lyrics_sync(&state, &track, track_gen);
        if need_artwork {
            fetch_fallback_artwork_sync(&state, &track, track_gen);
        }
    });
}

fn fetch_lyrics_sync(state: &SharedState, track: &TrackSnapshot, track_gen: u64) {
    let key = track.track_key.clone();
    let (use_ytm_rs, cache_dir) = {
        let Ok(st) = state.lock() else { return };
        (
            st.settings.ytm_rs_integration,
            st.data_dir.join("LyricsCache"),
        )
    };

    // 1. Check ytm-rs rich cache first when enabled
    if use_ytm_rs && (track.is_ytm_rs || track.is_youtube) {
        let support = ytm_rs_support_dir().display().to_string();
        if let Some(ytm_doc) =
            load_ytm_rs_lyrics_for_track(&support, &track.title, &track.artist, track.duration_secs)
        {
            cache_store(key.clone(), ytm_doc.clone());
            apply_loaded_doc(state, &key, track_gen, ytm_doc.clone());
            if !ytm_doc.is_word_synced && track.is_ytm_rs {
                schedule_ytm_rs_retry(state.clone(), track.clone(), track_gen, support);
            }
            return;
        }
    }

    // 2. Check in-memory and disk cache
    if let Some(doc) = cache_get(&key) {
        apply_loaded_doc(state, &key, track_gen, doc);
        return;
    }

    let safe_name = sanitize_key_filename(&key);
    let disk_path = cache_dir.join(format!("{safe_name}.json"));
    if let Ok(raw) = fs::read_to_string(&disk_path) {
        if let Ok(doc) =
            parse_lrclib_json_for_track(&raw, &track.title, &track.artist, track.duration_secs)
        {
            if !doc.lines.is_empty() || doc.is_instrumental {
                cache_store(key.clone(), doc.clone());
                apply_loaded_doc(state, &key, track_gen, doc);
                return;
            }
        }
    }

    if let Ok(mut st) = state.lock() {
        if st.track_gen == track_gen {
            st.lyrics_loading = true;
        }
    }

    // 3. LRCLIB waterfall search via native WinHTTP
    let urls = build_lrclib_search_urls(
        &track.title,
        &track.artist,
        &track.album,
        track.duration_secs,
    );
    let mut best_doc: Option<LyricsDocument> = None;
    let mut best_raw: Option<String> = None;

    for url in urls {
        if state
            .lock()
            .map(|st| st.track_gen != track_gen)
            .unwrap_or(true)
        {
            return;
        }
        if let Some(bytes) = winhttp_get(&url) {
            if let Ok(json_str) = String::from_utf8(bytes) {
                if let Ok(doc) = parse_lrclib_json_for_track(
                    &json_str,
                    &track.title,
                    &track.artist,
                    track.duration_secs,
                ) {
                    if doc.is_synced && !doc.lines.is_empty() {
                        best_raw = Some(json_str);
                        best_doc = Some(doc);
                        break;
                    }
                    if best_doc.is_none() && (!doc.lines.is_empty() || doc.is_instrumental) {
                        best_raw = Some(json_str);
                        best_doc = Some(doc);
                    }
                }
            }
        }
    }

    if let Some(doc) = best_doc {
        if let Some(raw) = best_raw {
            let _ = fs::write(&disk_path, raw);
        }
        cache_store(key.clone(), doc.clone());
        apply_loaded_doc(state, &key, track_gen, doc);
    } else if let Ok(mut st) = state.lock() {
        if st.track_gen == track_gen {
            st.lyrics_loading = false;
            st.lyrics_doc = None;
            st.rebuild_line_fx_cache();
            st.recompute_crossfade(false);
        }
    }
}

fn schedule_ytm_rs_retry(
    state: SharedState,
    track: TrackSnapshot,
    track_gen: u64,
    support_dir: String,
) {
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(1600));
        if state
            .lock()
            .map(|st| st.track_gen != track_gen)
            .unwrap_or(true)
        {
            return;
        }
        if let Some(doc) = load_ytm_rs_lyrics_for_track(
            &support_dir,
            &track.title,
            &track.artist,
            track.duration_secs,
        ) {
            if doc.is_word_synced {
                cache_store(track.track_key.clone(), doc.clone());
                apply_loaded_doc(&state, &track.track_key, track_gen, doc);
            }
        }
    });
}

fn apply_loaded_doc(state: &SharedState, key: &str, track_gen: u64, doc: LyricsDocument) {
    if let Ok(mut st) = state.lock() {
        if st.track_gen == track_gen
            && st
                .current_track
                .as_ref()
                .map(|t| t.track_key == key)
                .unwrap_or(false)
        {
            st.lyrics_doc = Some(doc);
            st.lyrics_loading = false;
            st.rebuild_line_fx_cache();
            st.recompute_crossfade(false);
            st.on_tick();
        }
    }
}

fn fetch_fallback_artwork_sync(state: &SharedState, track: &TrackSnapshot, track_gen: u64) {
    let url = build_artwork_search_url(&track.title, &track.artist);
    let Some(bytes) = winhttp_get(&url) else {
        return;
    };
    #[derive(serde::Deserialize)]
    struct SearchRes {
        results: Vec<SearchItem>,
    }
    #[derive(serde::Deserialize)]
    struct SearchItem {
        #[serde(rename = "artworkUrl100")]
        artwork_url_100: Option<String>,
    }
    let Ok(parsed) = serde_json::from_slice::<SearchRes>(&bytes) else {
        return;
    };
    let Some(art_url) = parsed
        .results
        .first()
        .and_then(|r| r.artwork_url_100.as_ref())
        .map(|s| s.replace("100x100bb", "1000x1000bb"))
    else {
        return;
    };
    let Some(img_bytes) = winhttp_get(&art_url) else {
        return;
    };
    let Some(rgba): Option<RgbaImage> = decode_image_bytes(&img_bytes, 1024) else {
        return;
    };
    if let Ok(mut st) = state.lock() {
        if st.track_gen == track_gen {
            st.track_artwork = Some(rgba);
            st.refresh_effective_artwork();
        }
    }
}

fn sanitize_key_filename(key: &str) -> String {
    key.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(120)
        .collect()
}

pub fn winhttp_get(url: &str) -> Option<Vec<u8>> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let secure = url.starts_with("https://");
    let (host, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let port = if secure { 443 } else { 80 };

    unsafe {
        let ua = HSTRING::from("Lyricis/1.7 (Windows)");
        let h_session = WinHttpOpen(
            &ua,
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return None;
        }
        let h_host = HSTRING::from(host);
        let h_connect = WinHttpConnect(h_session, &h_host, port, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return None;
        }
        let method = HSTRING::from("GET");
        let h_path = HSTRING::from(path);
        let flags = if secure {
            WINHTTP_FLAG_SECURE
        } else {
            WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let h_req = WinHttpOpenRequest(
            h_connect,
            &method,
            &h_path,
            None,
            PCWSTR::null(),
            std::ptr::null_mut(),
            flags,
        );
        if h_req.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return None;
        }
        let _ = WinHttpSetTimeouts(h_req, 4000, 5000, 5000, 8000);

        let mut ok = WinHttpSendRequest(h_req, None, None, 0, 0, 0).is_ok()
            && WinHttpReceiveResponse(h_req, std::ptr::null_mut()).is_ok();
        if ok {
            let mut status: u32 = 0;
            let mut status_sz = std::mem::size_of::<u32>() as u32;
            let mut header_idx = 0u32;
            if WinHttpQueryHeaders(
                h_req,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status as *mut u32 as *mut _),
                &mut status_sz,
                &mut header_idx,
            )
            .is_ok()
                && !(200..300).contains(&status)
            {
                ok = false;
            }
        }

        let mut out = Vec::new();
        if ok {
            loop {
                let mut avail = 0u32;
                if WinHttpQueryDataAvailable(h_req, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let mut buf = vec![0u8; avail as usize];
                let mut read = 0u32;
                if WinHttpReadData(h_req, buf.as_mut_ptr() as *mut _, avail, &mut read).is_err()
                    || read == 0
                {
                    break;
                }
                out.extend_from_slice(&buf[..read as usize]);
                if out.len() > 16 * 1024 * 1024 {
                    break;
                }
            }
        }

        let _ = WinHttpCloseHandle(h_req);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);
        if ok && !out.is_empty() {
            Some(out)
        } else {
            None
        }
    }
}

#[allow(dead_code)]
fn _cache_dir_unused_marker(_p: PathBuf) {}
