use needle_core::{
    geometry::{
        compute_desktop_lyrics_rect, compute_island_layout, DesktopLyricsInput,
        DisplayGeometryInput,
    },
    lyrics::{compute_lyric_frame, parse_lrc},
    lyrics_fx::{analyze_lyric_line_fx, compute_wallpaper_crossfade, LyricMood},
    now_playing::{normalize_track_query, parse_mediaremote_json},
    settings::default_settings,
    types::{EmojiIntensity, IslandMode, IslandPage, IslandShapeChoice},
    ytm_rs::parse_ytm_rs_lyrics_json,
};
use std::env;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("selftest") => run_selftest(),
        Some("settings") => {
            let s = default_settings();
            println!("{}", serde_json::to_string_pretty(&s).unwrap());
        }
        _ => {
            eprintln!("Usage: needle-cli <selftest|settings>");
            std::process::exit(2);
        }
    }
}

fn run_selftest() {
    let layout = compute_island_layout(DisplayGeometryInput {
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
        mode: IslandMode::Expanded,
        active_page: IslandPage::Lyrics,
        has_playing_media: true,
    });
    assert!(layout.panel_width >= layout.content_width);

    let desk = compute_desktop_lyrics_rect(DesktopLyricsInput {
        screen_x: 0.0,
        screen_y: 0.0,
        screen_width: 1512.0,
        screen_height: 982.0,
        saved_x: -1.0,
        saved_y: -1.0,
        saved_width: 480.0,
        saved_height: 300.0,
    });
    assert!(desk.x > 0.0 && desk.y > 0.0);

    let track = parse_mediaremote_json(
        r#"{"title":"Aeroplane (Official Video)","artist":"Paal Dabba - Topic","bundleIdentifier":"io.github.grapedjuice.ytm-rs","playing":true,"duration":169}"#,
    )
    .expect("valid json")
    .expect("track present");
    assert!(track.is_ytm_rs);

    let cleaned = normalize_track_query(&track.title, &track.artist, "");
    assert_eq!(cleaned.title, "Aeroplane");
    assert_eq!(cleaned.artist, "Paal Dabba");

    let doc = parse_lrc("[00:01.00]Line one\n[00:03.00]Line two", 10.0);
    let frame = compute_lyric_frame(&doc, 1.5);
    assert_eq!(frame.active_line_index, Some(0));

    let ytm_doc = parse_ytm_rs_lyrics_json(
        r#"{"sources":[{"lines":[{"start":1000,"dur":2000,"text":"Hi","parts":[{"start":1000,"dur":500,"text":"Hi","bg":false}]}]}]}"#,
        Some("vid".into()),
        60.0,
    )
    .expect("ytm-rs lyrics");
    assert!(ytm_doc.is_word_synced);

    let fx = analyze_lyric_line_fx("Midnight dreams", EmojiIntensity::Balanced);
    assert_eq!(fx.mood, LyricMood::Cosmic);
    assert!(!fx.primary_emoji.is_empty());

    let s = default_settings();
    let idle = compute_wallpaper_crossfade(s.clone(), false, false, 2.0);
    assert_eq!(idle.ambient_glow_alpha, 0.0);
    let playing = compute_wallpaper_crossfade(s, true, true, 2.0);
    assert!((playing.ambient_glow_alpha - 1.0).abs() < 1e-6);

    println!("needle-cli selftest ok");
}
