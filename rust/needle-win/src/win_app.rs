use crate::audio_wasapi::start_wasapi_worker;
use crate::control_panel::ControlPanelWindow;
use crate::gfx_d3d11::D3dContext;
use crate::lyrics_stage::LyricsStageRenderer;
use crate::media_smtc::start_smtc_worker;
use crate::video_mf::LiveVideoPlayer;
use crate::win_state::{log_diag, register_embedded_fonts, AppState, SharedState};
use crate::win_windows::{
    apply_dark_glass_backdrop, enumerate_monitors, primary_work_area, set_taskbar_visibility,
    window_dpi_scale, AmbientGlowWindow, DesktopOverlayWindow, LockPreviewWindow, TopIslandWindow,
};
use needle_core::state::IslandEvent;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::HBRUSH;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, RegisterHotKey, ReleaseCapture, SetCapture, TrackMouseEvent, MOD_CONTROL,
    MOD_SHIFT, TME_LEAVE, TRACKMOUSEEVENT, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END,
    VK_ESCAPE, VK_HOME, VK_LEFT, VK_MENU, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    FindWindowW, GetClientRect, GetCursorPos, GetSystemMetrics, GetWindowRect, IsZoomed,
    LoadCursorW, LoadIconW, MessageBoxW, PeekMessageW, PostMessageW, PostQuitMessage,
    RegisterClassExW, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow, TrackPopupMenu,
    TranslateMessage, CS_DBLCLKS, CS_HREDRAW, CS_OWNDC, CS_VREDRAW, HTBOTTOM, HTBOTTOMLEFT,
    HTBOTTOMRIGHT, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, IDC_ARROW,
    MB_ICONASTERISK, MB_ICONERROR, MB_OK, MF_SEPARATOR, MF_STRING, MINMAXINFO, MSG,
    NCCALCSIZE_PARAMS, PM_REMOVE, SM_CXPADDEDBORDER, SM_CXSIZEFRAME, SWP_FRAMECHANGED,
    SWP_NOZORDER, SW_HIDE, SW_RESTORE, SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD,
    WM_CHAR, WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_HOTKEY, WM_KEYDOWN,
    WM_KEYUP, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_NCCALCSIZE, WM_NCHITTEST, WM_RBUTTONUP, WM_SIZE, WM_TIMER, WM_USER, WM_WTSSESSION_CHANGE,
    WNDCLASSEXW, WS_EX_APPWINDOW, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX,
    WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};

const WM_MOUSELEAVE_MSG: u32 = 0x02A3;
const WM_CAPTURECHANGED_MSG: u32 = 0x0215;

const WM_TRAY_ICON: u32 = WM_USER + 101;
const WM_OPEN_PANEL: u32 = WM_USER + 102;
const TIMER_RENDER_ID: usize = 1;
const HOTKEY_TOGGLE_LYRICS: i32 = 1;
const HOTKEY_TOGGLE_GLOW: i32 = 2;

const WTS_SESSION_LOCK_EVENT: usize = 0x7;
const WTS_SESSION_UNLOCK_EVENT: usize = 0x8;

const PANEL_CLASS: &str = "LyricisControlPanelClass";
const DESKTOP_CLASS: &str = "LyricisDesktopCanvasClass";
const GLOW_CLASS: &str = "LyricisAmbientGlowClass";
const ISLAND_CLASS: &str = "LyricisDynamicIslandClass";
const LOCK_CLASS: &str = "LyricisLockPreviewClass";

struct RuntimeState {
    shared: SharedState,
    d3d: D3dContext,
    stage: LyricsStageRenderer,
    video_player: LiveVideoPlayer,
    control: ControlPanelWindow,
    desktop_wins: Vec<DesktopOverlayWindow>,
    glow_wins: Vec<AmbientGlowWindow>,
    island_win: Option<TopIslandWindow>,
    lock_win: Option<LockPreviewWindow>,
    tray_added: bool,
    last_panel_visible: bool,
    last_taskbar_shown: bool,
    last_tray_shown: bool,
}

thread_local! {
    static PANEL_TARGET: RefCell<Option<Rc<RefCell<RuntimeState>>>> = const { RefCell::new(None) };
}

pub fn run() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mtx_name = HSTRING::from("Local\\LyricisSingleInstance");
        let _mtx = CreateMutexW(None, true, &mtx_name);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let cls = HSTRING::from(PANEL_CLASS);
            if let Ok(existing) = FindWindowW(&cls, None) {
                if !existing.0.is_null() {
                    let _ = PostMessageW(existing, WM_OPEN_PANEL, WPARAM(0), LPARAM(0));
                    return;
                }
            }
        }
    }

    register_embedded_fonts();
    let shared = AppState::new();
    let launch_minimized = std::env::args().any(|a| a == "--minimized" || a == "--startup");
    let (open_on_launch, taskbar_shown, tray_shown) = {
        let mut st = shared.lock().unwrap();
        let show_panel = st.settings.open_settings_on_launch && !launch_minimized;
        st.settings_window_open = show_panel;
        (
            show_panel,
            st.settings.show_in_dock,
            st.settings.show_menu_bar_icon,
        )
    };

    register_all_classes();

    let d3d = match D3dContext::new() {
        Ok(d) => d,
        Err(e) => {
            show_fatal_startup_error(&format!(
                "Direct3D 11 graphics initialization failed: {e}\nSee %APPDATA%\\Lyricis\\lyricis.log for details."
            ));
            return;
        }
    };
    let stage = match LyricsStageRenderer::new(&d3d) {
        Ok(s) => s,
        Err(e) => {
            show_fatal_startup_error(&format!("Direct2D/DirectWrite lyrics renderer failed: {e}"));
            return;
        }
    };

    let monitors = enumerate_monitors();
    let primary = monitors
        .iter()
        .copied()
        .find(|m| m.is_primary)
        .unwrap_or(monitors[0]);

    let panel_hwnd = create_control_panel_hwnd(primary, taskbar_shown);
    if panel_hwnd.0.is_null() {
        show_fatal_startup_error("Failed to create Lyricis control panel window.");
        return;
    }
    apply_dark_glass_backdrop(panel_hwnd);
    let panel_dpi = window_dpi_scale(panel_hwnd);
    let work = primary_work_area();
    let work_w = (work.right - work.left).max(760);
    let work_h = (work.bottom - work.top).max(560);
    let panel_w = ((980.0 * panel_dpi).round() as i32)
        .min(work_w - 40)
        .max(760);
    let panel_h = ((700.0 * panel_dpi).round() as i32)
        .min(work_h - 40)
        .max(560);
    let panel_x = work.left + (work_w - panel_w) / 2;
    let panel_y = work.top + (work_h - panel_h) / 2;
    unsafe {
        let _ = SetWindowPos(
            panel_hwnd,
            HWND::default(),
            panel_x,
            panel_y,
            panel_w,
            panel_h,
            SWP_NOZORDER | SWP_FRAMECHANGED,
        );
    }
    let mut init_rc = RECT::default();
    unsafe {
        let _ = GetClientRect(panel_hwnd, &mut init_rc);
    }
    let init_w = (init_rc.right - init_rc.left).max(760) as u32;
    let init_h = (init_rc.bottom - init_rc.top).max(560) as u32;
    let control = match ControlPanelWindow::new(&d3d, panel_hwnd, init_w, init_h) {
        Ok(c) => c,
        Err(e) => {
            show_fatal_startup_error(&format!(
                "DirectComposition control panel surface failed: {e}"
            ));
            return;
        }
    };

    unsafe {
        let _ = WTSRegisterSessionNotification(panel_hwnd, NOTIFY_FOR_THIS_SESSION);
        let _ = RegisterHotKey(
            panel_hwnd,
            HOTKEY_TOGGLE_LYRICS,
            MOD_CONTROL | MOD_SHIFT,
            'L' as u32,
        );
        let _ = RegisterHotKey(
            panel_hwnd,
            HOTKEY_TOGGLE_GLOW,
            MOD_CONTROL | MOD_SHIFT,
            'G' as u32,
        );
        let _ = ShowWindow(panel_hwnd, if open_on_launch { SW_SHOW } else { SW_HIDE });
    }

    let desktop_layer = shared.lock().unwrap().settings.desktop_layer_mode;
    let glow_all = shared.lock().unwrap().settings.glow_all_displays;
    let glow_monitors: Vec<_> = if glow_all {
        monitors.clone()
    } else {
        vec![primary]
    };

    let mut desktop_wins = Vec::new();
    for mon in &glow_monitors {
        if let Ok(w) = DesktopOverlayWindow::new(&d3d, DESKTOP_CLASS, *mon, desktop_layer) {
            desktop_wins.push(w);
        }
    }
    let mut glow_wins = Vec::new();
    for mon in &glow_monitors {
        if let Ok(w) = AmbientGlowWindow::new(&d3d, GLOW_CLASS, *mon) {
            glow_wins.push(w);
        }
    }
    let island_win = TopIslandWindow::new(&d3d, ISLAND_CLASS, primary).ok();

    let mut rt = RuntimeState {
        shared: shared.clone(),
        d3d,
        stage,
        video_player: LiveVideoPlayer::new(),
        control,
        desktop_wins,
        glow_wins,
        island_win,
        lock_win: None,
        tray_added: false,
        last_panel_visible: open_on_launch,
        last_taskbar_shown: taskbar_shown,
        last_tray_shown: tray_shown,
    };
    if tray_shown {
        unsafe {
            add_tray_icon(panel_hwnd);
        }
        rt.tray_added = true;
    }

    let rt_rc = Rc::new(RefCell::new(rt));
    PANEL_TARGET.with(|slot| *slot.borrow_mut() = Some(rt_rc.clone()));

    let shutdown = Arc::new(AtomicBool::new(false));
    start_smtc_worker(shared.clone(), shutdown.clone());
    start_wasapi_worker(shared.clone(), shutdown.clone());

    unsafe {
        let _ = SetTimer(panel_hwnd, TIMER_RENDER_ID, 32, None);
        let mut msg = MSG::default();
        let mut last_render = std::time::Instant::now();
        loop {
            while PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_REMOVE).as_bool() {
                if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                    shutdown.store(true, Ordering::Relaxed);
                    if rt_rc.borrow().tray_added {
                        remove_tray_icon(panel_hwnd);
                    }
                    PANEL_TARGET.with(|slot| *slot.borrow_mut() = None);
                    return;
                }
                let _ = TranslateMessage(&msg);
                let _ = DispatchMessageW(&msg);
            }
            let (fps, idle_sleep) = {
                let st_ok = rt_rc.borrow().shared.lock().ok().map(|st| {
                    let playing = st
                        .current_track
                        .as_ref()
                        .map(|t| t.is_playing)
                        .unwrap_or(false);
                    let active_vis = st.settings_window_open
                        || st.previewing_lock_screen
                        || st.crossfade_plan.desktop_lyrics_alpha > 0.004
                        || st.crossfade_plan.live_video_alpha > 0.004
                        || st.crossfade_plan.ambient_glow_alpha > 0.004
                        || playing;
                    (st.settings.eco_fps.clamp(30, 120), !active_vis)
                });
                st_ok.unwrap_or((60, false))
            };
            let min_interval = if idle_sleep {
                std::time::Duration::from_millis(80)
            } else {
                std::time::Duration::from_micros(1_000_000 / u64::from(fps.max(1)))
            };
            if last_render.elapsed() >= min_interval {
                last_render = std::time::Instant::now();
                tick_and_render_all(&rt_rc);
            }
            std::thread::sleep(std::time::Duration::from_millis(if idle_sleep {
                32
            } else {
                4
            }));
        }
    }
}

fn show_fatal_startup_error(msg: &str) {
    log_diag(&format!("FATAL: {msg}"));
    unsafe {
        let title = HSTRING::from("Lyricis Startup Error");
        let body = HSTRING::from(msg);
        let _ = MessageBoxW(HWND::default(), &body, &title, MB_OK | MB_ICONERROR);
    }
}

fn tick_and_render_all(rt_rc: &Rc<RefCell<RuntimeState>>) {
    let Ok(mut rt) = rt_rc.try_borrow_mut() else {
        return;
    };

    let (
        want_panel,
        show_taskbar,
        show_tray,
        want_lock,
        vid_path,
        vid_pause,
        vid_speed,
        layer_mode,
        desk_alpha,
        vid_alpha,
        album_desk,
        desk_style,
        playing,
        art_copy,
        art_ver,
    ) = {
        let Ok(mut st) = rt.shared.lock() else { return };
        st.on_tick();
        (
            st.settings_window_open,
            st.settings.show_in_dock,
            st.settings.show_menu_bar_icon,
            st.previewing_lock_screen,
            st.settings.live_wallpaper_path.clone(),
            st.crossfade_plan.should_pause_video_decoder,
            st.settings.live_wallpaper_loop_speed,
            st.settings.desktop_layer_mode,
            st.crossfade_plan.desktop_lyrics_alpha,
            st.crossfade_plan.live_video_alpha,
            st.settings.desktop_album_on_desktop,
            st.settings.desktop_style,
            st.current_track
                .as_ref()
                .map(|t| t.is_playing)
                .unwrap_or(false),
            st.artwork.clone(),
            st.artwork_version,
        )
    };

    let panel_hwnd = rt.control.hwnd;
    if show_taskbar != rt.last_taskbar_shown {
        rt.last_taskbar_shown = show_taskbar;
        set_taskbar_visibility(panel_hwnd, show_taskbar);
    }
    unsafe {
        let rt_ref = &mut *rt;
        if show_tray != rt_ref.last_tray_shown {
            rt_ref.last_tray_shown = show_tray;
            if show_tray && !rt_ref.tray_added {
                add_tray_icon(panel_hwnd);
                rt_ref.tray_added = true;
            } else if !show_tray && rt_ref.tray_added {
                remove_tray_icon(panel_hwnd);
                rt_ref.tray_added = false;
            }
        }
    }
    if want_panel != rt.last_panel_visible {
        rt.last_panel_visible = want_panel;
        if !want_panel {
            rt.control.release_transient_resources();
            rt.stage.atlas.trim_idle();
        }
        unsafe {
            let _ = ShowWindow(panel_hwnd, if want_panel { SW_SHOW } else { SW_HIDE });
            if want_panel {
                let _ = SetForegroundWindow(panel_hwnd);
            }
        }
    }

    // Lock screen preview lifecycle
    if want_lock && rt.lock_win.is_none() {
        let mons = enumerate_monitors();
        let pri = mons
            .iter()
            .copied()
            .find(|m| m.is_primary)
            .unwrap_or(mons[0]);
        match LockPreviewWindow::new(&rt.d3d, LOCK_CLASS, pri) {
            Ok(lw) => {
                log_diag("LockPreviewWindow created OK");
                rt.lock_win = Some(lw);
            }
            Err(e) => {
                log_diag(&format!("LockPreviewWindow::new FAILED: {e}"));
                if let Ok(mut st) = rt.shared.lock() {
                    st.previewing_lock_screen = false;
                }
            }
        }
    } else if !want_lock && rt.lock_win.is_some() {
        log_diag("LockPreviewWindow destroyed");
        if let Some(lw) = rt.lock_win.take() {
            lw.destroy();
        }
    }

    rt.d3d.sync_artwork(art_copy.as_ref(), art_ver);

    // Split borrows cleanly by decomposing RuntimeState refs
    let rt_ref = &mut *rt;

    // Sync hardware Live Video decoder & pause automatically when faded out
    let has_vid = !vid_path.is_empty() && vid_alpha > 0.004;
    if !vid_path.is_empty() && vid_pause != rt_ref.video_player.is_paused {
        log_diag(&format!(
            "LiveVideo playback={} vid_alpha={vid_alpha:.3} desk_alpha={desk_alpha:.3}",
            if vid_pause { "paused" } else { "playing" }
        ));
    }
    if !vid_path.is_empty() {
        rt_ref
            .video_player
            .sync(&rt_ref.d3d, &vid_path, vid_pause, vid_speed);
        if !vid_pause {
            let _ = rt_ref.video_player.update_frame(&rt_ref.d3d);
        }
    } else {
        rt_ref.video_player.sync(&rt_ref.d3d, "", true, 1.0);
    }
    let vid_srv = if has_vid {
        rt_ref.video_player.srv.clone()
    } else {
        None
    };

    // 1. Desktop canvas
    let show_desk = has_vid
        || desk_alpha > 0.004
        || (album_desk && playing && desk_style != needle_core::types::DesktopStyle::Lyrics);
    for dw in &mut rt_ref.desktop_wins {
        if dw.current_layer != layer_mode {
            dw.apply_layer(&rt_ref.d3d, layer_mode);
        }
        dw.set_visible(show_desk);
        if show_desk {
            if let Some(ref surf) = dw.surface {
                if let Some(rtv) = surf.rtv_ref().cloned() {
                    let dpi = window_dpi_scale(dw.hwnd);
                    if let Ok(st) = rt_ref.shared.lock() {
                        rt_ref.stage.render_desktop_canvas(
                            &rt_ref.d3d,
                            &rtv,
                            surf.width,
                            surf.height,
                            dpi,
                            &st,
                            vid_srv.as_ref(),
                        );
                    }
                    surf.present();
                }
            }
        }
    }

    // 2. Ambient Light overlays
    for gw in &mut rt_ref.glow_wins {
        if let Ok(st) = rt_ref.shared.lock() {
            gw.render(&rt_ref.d3d, &st);
        }
    }

    // 3. Top Dynamic Island
    if let Some(ref mut iw) = rt_ref.island_win {
        let mons = enumerate_monitors();
        let pri = mons
            .iter()
            .copied()
            .find(|m| m.is_primary)
            .unwrap_or(mons[0]);
        iw.render(&rt_ref.d3d, pri, &rt_ref.shared);
    }

    // 4. Control Panel
    if rt_ref.last_panel_visible {
        let dpi = window_dpi_scale(rt_ref.control.hwnd);
        rt_ref
            .control
            .render(&rt_ref.d3d, &mut rt_ref.stage, &rt_ref.shared, dpi);
    }

    // 5. Lock Preview
    if let Some(ref mut lw) = rt_ref.lock_win {
        lw.render(&rt_ref.d3d, &mut rt_ref.stage, &rt_ref.shared);
    }
}

fn create_control_panel_hwnd(mon: crate::shared::MonitorMetrics, show_in_taskbar: bool) -> HWND {
    unsafe {
        let cls = HSTRING::from(PANEL_CLASS);
        let title = HSTRING::from("Lyricis");
        let base_ex = if show_in_taskbar {
            WS_EX_APPWINDOW
        } else {
            WS_EX_TOOLWINDOW
        };
        let w = 980.min((mon.width - 80).max(760));
        let h = 700.min((mon.height - 80).max(560));
        let x = mon.x + (mon.width - w) / 2;
        let y = mon.y + (mon.height - h) / 2;
        // WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU removes DWM ghost `_ [] X`
        // while keeping native Windows 11 rounded corners, shadow, Aero Snap, and 8-edge resizing.
        CreateWindowExW(
            base_ex | WS_EX_NOREDIRECTIONBITMAP,
            &cls,
            &title,
            WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU,
            x,
            y,
            w,
            h,
            None,
            None,
            None,
            None,
        )
        .unwrap_or_default()
    }
}

#[allow(clippy::manual_dangling_ptr)]
const fn app_icon_res() -> PCWSTR {
    // Win32 MAKEINTRESOURCEW(1) for embedded IDI_APP_ICON
    PCWSTR(1usize as *const u16)
}

fn register_all_classes() {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let icon = LoadIconW(hinst, app_icon_res()).unwrap_or_default();
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        for (name, proc_fn) in [
            (
                PANEL_CLASS,
                panel_wnd_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
            ),
            (DESKTOP_CLASS, overlay_wnd_proc),
            (GLOW_CLASS, overlay_wnd_proc),
            (ISLAND_CLASS, island_wnd_proc),
            (LOCK_CLASS, lock_wnd_proc),
        ] {
            let h_name = HSTRING::from(name);
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW | CS_OWNDC | CS_DBLCLKS,
                lpfnWndProc: Some(proc_fn),
                hInstance: hinst.into(),
                hIcon: icon,
                hIconSm: icon,
                hCursor: cursor,
                hbrBackground: HBRUSH(std::ptr::null_mut()),
                lpszClassName: PCWSTR(h_name.as_ptr()),
                ..Default::default()
            };
            let _ = RegisterClassExW(&wc);
        }
    }
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_ERASEBKGND {
        return LRESULT(1);
    }
    if msg == WM_NCHITTEST {
        return LRESULT(windows::Win32::UI::WindowsAndMessaging::HTTRANSPARENT as isize);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn island_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_ERASEBKGND {
        return LRESULT(1);
    }
    let dpi = window_dpi_scale(hwnd).max(0.5);
    PANEL_TARGET.with(|slot| {
        if let Some(ref rc) = *slot.borrow() {
            if let Ok(mut rt) = rc.try_borrow_mut() {
                if let Some(ref mut iw) = rt.island_win {
                    if iw.hwnd == hwnd {
                        match msg {
                            WM_MOUSEMOVE => {
                                let mut tme = TRACKMOUSEEVENT {
                                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                                    dwFlags: TME_LEAVE,
                                    hwndTrack: hwnd,
                                    dwHoverTime: 0,
                                };
                                let _ = TrackMouseEvent(&mut tme);
                                let (x, y) = unpack_pos(lparam, dpi);
                                iw.push_event(egui::Event::PointerMoved(egui::pos2(x, y)));
                                if let Ok(mut st) = rt.shared.lock() {
                                    st.send_island_event(IslandEvent::HoverEntered);
                                }
                            }
                            WM_MOUSELEAVE_MSG => {
                                iw.push_event(egui::Event::PointerGone);
                                if let Ok(mut st) = rt.shared.lock() {
                                    st.send_island_event(IslandEvent::HoverExited);
                                }
                            }
                            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                                let (x, y) = unpack_pos(lparam, dpi);
                                iw.push_event(egui::Event::PointerButton {
                                    pos: egui::pos2(x, y),
                                    button: egui::PointerButton::Primary,
                                    pressed: true,
                                    modifiers: Default::default(),
                                });
                            }
                            WM_LBUTTONUP => {
                                let (x, y) = unpack_pos(lparam, dpi);
                                iw.push_event(egui::Event::PointerButton {
                                    pos: egui::pos2(x, y),
                                    button: egui::PointerButton::Primary,
                                    pressed: false,
                                    modifiers: Default::default(),
                                });
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    });
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn lock_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_ERASEBKGND {
        return LRESULT(1);
    }
    let dpi = window_dpi_scale(hwnd).max(0.5);
    PANEL_TARGET.with(|slot| {
        if let Some(ref rc) = *slot.borrow() {
            if let Ok(mut rt) = rc.try_borrow_mut() {
                let mut close = false;
                if let Some(ref mut lw) = rt.lock_win {
                    if lw.hwnd == hwnd {
                        match msg {
                            WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 as usize => close = true,
                            WM_MOUSEMOVE => {
                                let (x, y) = unpack_pos(lparam, dpi);
                                lw.push_event(egui::Event::PointerMoved(egui::pos2(x, y)));
                            }
                            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                                let (x, y) = unpack_pos(lparam, dpi);
                                lw.push_event(egui::Event::PointerButton {
                                    pos: egui::pos2(x, y),
                                    button: egui::PointerButton::Primary,
                                    pressed: true,
                                    modifiers: Default::default(),
                                });
                            }
                            WM_LBUTTONUP => {
                                let (x, y) = unpack_pos(lparam, dpi);
                                lw.push_event(egui::Event::PointerButton {
                                    pos: egui::pos2(x, y),
                                    button: egui::PointerButton::Primary,
                                    pressed: false,
                                    modifiers: Default::default(),
                                });
                            }
                            _ => {}
                        }
                    }
                }
                if close {
                    if let Ok(mut st) = rt.shared.lock() {
                        st.previewing_lock_screen = false;
                    }
                }
            }
        }
    });
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn panel_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => {
            return LRESULT(1);
        }
        WM_NCCALCSIZE => {
            if wparam.0 != 0 {
                if IsZoomed(hwnd).as_bool() {
                    let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                    let border =
                        GetSystemMetrics(SM_CXSIZEFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER);
                    params.rgrc[0].left += border;
                    params.rgrc[0].top += border;
                    params.rgrc[0].right -= border;
                    params.rgrc[0].bottom -= border;
                }
                return LRESULT(0);
            }
        }
        WM_GETMINMAXINFO => {
            let dpi = window_dpi_scale(hwnd).max(1.0);
            let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
            mmi.ptMinTrackSize = POINT {
                x: (760.0 * dpi).round() as i32,
                y: (560.0 * dpi).round() as i32,
            };
            return LRESULT(0);
        }
        WM_NCHITTEST => {
            let mut wr = RECT::default();
            if GetWindowRect(hwnd, &mut wr).is_ok() && !IsZoomed(hwnd).as_bool() {
                let x = ((lparam.0 & 0xFFFF) as i16) as i32;
                let y = (((lparam.0 >> 16) & 0xFFFF) as i16) as i32;
                let grip = (8.0 * window_dpi_scale(hwnd)).round().max(6.0) as i32;
                let on_l = x >= wr.left && x < wr.left + grip;
                let on_r = x <= wr.right && x > wr.right - grip;
                let on_t = y >= wr.top && y < wr.top + grip;
                let on_b = y <= wr.bottom && y > wr.bottom - grip;
                let ht = match (on_l, on_r, on_t, on_b) {
                    (true, _, true, _) => Some(HTTOPLEFT),
                    (_, true, true, _) => Some(HTTOPRIGHT),
                    (true, _, _, true) => Some(HTBOTTOMLEFT),
                    (_, true, _, true) => Some(HTBOTTOMRIGHT),
                    (true, _, _, _) => Some(HTLEFT),
                    (_, true, _, _) => Some(HTRIGHT),
                    (_, _, true, _) => Some(HTTOP),
                    (_, _, _, true) => Some(HTBOTTOM),
                    _ => None,
                };
                if let Some(code) = ht {
                    return LRESULT(code as isize);
                }
            }
            return LRESULT(HTCLIENT as isize);
        }
        WM_OPEN_PANEL => {
            PANEL_TARGET.with(|slot| {
                if let Some(ref rc) = *slot.borrow() {
                    if let Ok(rt) = rc.try_borrow_mut() {
                        if let Ok(mut st) = rt.shared.lock() {
                            st.settings_window_open = true;
                        }
                    }
                }
            });
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
            return LRESULT(0);
        }
        WM_SIZE => {
            let mut rc_rect = Default::default();
            let _ = GetClientRect(hwnd, &mut rc_rect);
            let w = (rc_rect.right - rc_rect.left).max(2) as u32;
            let h = (rc_rect.bottom - rc_rect.top).max(2) as u32;
            PANEL_TARGET.with(|slot| {
                if let Some(ref rc) = *slot.borrow() {
                    if let Ok(mut rt) = rc.try_borrow_mut() {
                        let r_ref = &mut *rt;
                        r_ref.control.surface.resize(&r_ref.d3d, w, h);
                    }
                }
            });
        }
        WM_CLOSE => {
            let mut has_tray = true;
            PANEL_TARGET.with(|slot| {
                if let Some(ref rc) = *slot.borrow() {
                    if let Ok(rt) = rc.try_borrow() {
                        has_tray = rt.tray_added;
                        if let Ok(mut st) = rt.shared.lock() {
                            if has_tray {
                                st.settings_window_open = false;
                            }
                        }
                    }
                }
            });
            if has_tray {
                let _ = ShowWindow(hwnd, SW_HIDE);
            } else {
                PostQuitMessage(0);
            }
            return LRESULT(0);
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        WM_HOTKEY => {
            PANEL_TARGET.with(|slot| {
                if let Some(ref rc) = *slot.borrow() {
                    if let Ok(rt) = rc.try_borrow() {
                        if let Ok(mut st) = rt.shared.lock() {
                            if wparam.0 == HOTKEY_TOGGLE_LYRICS as usize {
                                st.settings.desktop_lyrics_enabled =
                                    !st.settings.desktop_lyrics_enabled;
                                st.save_settings();
                            } else if wparam.0 == HOTKEY_TOGGLE_GLOW as usize {
                                st.settings.beat_glow = !st.settings.beat_glow;
                                st.save_settings();
                            }
                        }
                    }
                }
            });
        }
        WM_WTSSESSION_CHANGE => {
            PANEL_TARGET.with(|slot| {
                if let Some(ref rc) = *slot.borrow() {
                    if let Ok(rt) = rc.try_borrow() {
                        if let Ok(mut st) = rt.shared.lock() {
                            if wparam.0 == WTS_SESSION_LOCK_EVENT {
                                st.is_screen_locked = true;
                                if st.settings.lock_sounds {
                                    let _ = MessageBeep(MB_OK);
                                }
                            } else if wparam.0 == WTS_SESSION_UNLOCK_EVENT {
                                st.is_screen_locked = false;
                                if st.settings.unlock_sound {
                                    let _ = MessageBeep(MB_ICONASTERISK);
                                }
                            }
                        }
                    }
                }
            });
        }
        WM_TRAY_ICON => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_LBUTTONDBLCLK || ev == WM_LBUTTONUP {
                let _ = PostMessageW(hwnd, WM_OPEN_PANEL, WPARAM(0), LPARAM(0));
            } else if ev == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            }
            return LRESULT(0);
        }
        WM_TIMER => {
            // Re-render smoothly even during Win32 modal resize/drag loops
            PANEL_TARGET.with(|slot| {
                if let Some(ref rc) = *slot.borrow() {
                    if let Ok(rt) = rc.try_borrow() {
                        if !rt.last_panel_visible {
                            return;
                        }
                    }
                    tick_and_render_all(rc);
                }
            });
            return LRESULT(0);
        }
        WM_MOUSEMOVE
        | WM_MOUSELEAVE_MSG
        | WM_CAPTURECHANGED_MSG
        | WM_LBUTTONDOWN
        | WM_LBUTTONDBLCLK
        | WM_LBUTTONUP
        | WM_MOUSEWHEEL
        | WM_KEYDOWN
        | WM_KEYUP
        | WM_CHAR => {
            let dpi = window_dpi_scale(hwnd).max(0.5);
            PANEL_TARGET.with(|slot| {
                if let Some(ref rc) = *slot.borrow() {
                    if let Ok(mut rt) = rc.try_borrow_mut() {
                        let mods = current_modifiers();
                        rt.control.set_modifiers(mods);
                        match msg {
                            WM_MOUSEMOVE => {
                                let mut tme = TRACKMOUSEEVENT {
                                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                                    dwFlags: TME_LEAVE,
                                    hwndTrack: hwnd,
                                    dwHoverTime: 0,
                                };
                                let _ = TrackMouseEvent(&mut tme);
                                let (x, y) = unpack_pos(lparam, dpi);
                                rt.control
                                    .push_event(egui::Event::PointerMoved(egui::pos2(x, y)));
                            }
                            WM_MOUSELEAVE_MSG | WM_CAPTURECHANGED_MSG => {
                                rt.control.push_event(egui::Event::PointerGone);
                            }
                            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                                let _ = SetCapture(hwnd);
                                let (x, y) = unpack_pos(lparam, dpi);
                                rt.control.push_event(egui::Event::PointerButton {
                                    pos: egui::pos2(x, y),
                                    button: egui::PointerButton::Primary,
                                    pressed: true,
                                    modifiers: mods,
                                });
                            }
                            WM_LBUTTONUP => {
                                let (x, y) = unpack_pos(lparam, dpi);
                                rt.control.push_event(egui::Event::PointerButton {
                                    pos: egui::pos2(x, y),
                                    button: egui::PointerButton::Primary,
                                    pressed: false,
                                    modifiers: mods,
                                });
                                let _ = ReleaseCapture();
                            }
                            WM_MOUSEWHEEL => {
                                let delta = ((wparam.0 >> 16) as i16) as f32 / 120.0 * 32.0;
                                rt.control.push_event(egui::Event::MouseWheel {
                                    unit: egui::MouseWheelUnit::Point,
                                    delta: egui::vec2(0.0, delta),
                                    modifiers: mods,
                                });
                            }
                            WM_CHAR => {
                                if let Some(ch) = char::from_u32(wparam.0 as u32) {
                                    if !ch.is_control() {
                                        rt.control.push_event(egui::Event::Text(ch.to_string()));
                                    }
                                }
                            }
                            WM_KEYDOWN | WM_KEYUP => {
                                if msg == WM_KEYDOWN && wparam.0 == VK_ESCAPE.0 as usize {
                                    if let Ok(mut st) = rt.shared.lock() {
                                        st.previewing_lock_screen = false;
                                    }
                                }
                                if let Some(k) = vk_to_egui(wparam.0 as u16) {
                                    rt.control.push_event(egui::Event::Key {
                                        key: k,
                                        physical_key: None,
                                        pressed: msg == WM_KEYDOWN,
                                        repeat: false,
                                        modifiers: mods,
                                    });
                                }
                            }
                            _ => {}
                        }
                    }
                }
            });
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let Ok(menu) = CreatePopupMenu() else { return };
    let (desk_on, glow_on, lock_preview) = PANEL_TARGET
        .with(|slot| {
            slot.borrow()
                .as_ref()
                .and_then(|rc| rc.try_borrow().ok())
                .and_then(|rt| {
                    rt.shared.lock().ok().map(|st| {
                        (
                            st.settings.desktop_lyrics_enabled,
                            st.settings.beat_glow,
                            st.previewing_lock_screen,
                        )
                    })
                })
        })
        .unwrap_or((true, true, false));

    let items: &[(usize, &str)] = &[
        (1, "Open Lyricis Control Panel"),
        (
            2,
            if desk_on {
                "Hide Desktop Wallpaper Lyrics"
            } else {
                "Show Desktop Wallpaper Lyrics"
            },
        ),
        (3, "Choose Live Wallpaper Video..."),
        (4, "Choose Custom Album Picture..."),
        (
            5,
            if glow_on {
                "Turn Off Ambient Light"
            } else {
                "Turn On Ambient Light"
            },
        ),
        (
            6,
            if lock_preview {
                "Close Lock Screen Preview"
            } else {
                "Preview Lock Screen"
            },
        ),
        (99, "Quit Lyricis"),
    ];
    for (idx, (id, label)) in items.iter().enumerate() {
        if idx == 1 || idx == 6 {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        }
        let h = HSTRING::from(*label);
        let _ = AppendMenuW(menu, MF_STRING, *id, &h);
    }

    let mut pt = Default::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        menu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
        pt.x,
        pt.y,
        0,
        hwnd,
        None,
    );
    let _ = DestroyMenu(menu);

    match cmd.0 {
        1 => {
            let _ = PostMessageW(hwnd, WM_OPEN_PANEL, WPARAM(0), LPARAM(0));
        }
        2 => PANEL_TARGET.with(|slot| {
            if let Some(ref rc) = *slot.borrow() {
                if let Ok(rt) = rc.try_borrow() {
                    if let Ok(mut st) = rt.shared.lock() {
                        st.settings.desktop_lyrics_enabled = !st.settings.desktop_lyrics_enabled;
                        st.save_settings();
                    }
                }
            }
        }),
        3 => {
            if let Some(p) = crate::win_state::pick_file_dialog(
                "Choose Live Wallpaper Video",
                "Video Files (*.mp4;*.mov;*.mkv;*.m4v)",
                "*.mp4;*.mov;*.mkv;*.m4v",
            ) {
                PANEL_TARGET.with(|slot| {
                    if let Some(ref rc) = *slot.borrow() {
                        if let Ok(rt) = rc.try_borrow() {
                            if let Ok(mut st) = rt.shared.lock() {
                                st.settings.live_wallpaper_path = p;
                                st.settings.live_wallpaper_enabled = true;
                                st.save_settings();
                            }
                        }
                    }
                });
            }
        }
        4 => {
            if let Some(p) = crate::win_state::pick_file_dialog(
                "Choose Picture Instead of Album Cover",
                "Image Files (*.png;*.jpg;*.jpeg;*.webp;*.bmp)",
                "*.png;*.jpg;*.jpeg;*.webp;*.bmp",
            ) {
                PANEL_TARGET.with(|slot| {
                    if let Some(ref rc) = *slot.borrow() {
                        if let Ok(rt) = rc.try_borrow() {
                            if let Ok(mut st) = rt.shared.lock() {
                                st.settings.custom_cover_path = p;
                                st.settings.custom_cover_enabled = true;
                                st.reload_custom_cover_from_disk();
                                st.save_settings();
                            }
                        }
                    }
                });
            }
        }
        5 => PANEL_TARGET.with(|slot| {
            if let Some(ref rc) = *slot.borrow() {
                if let Ok(rt) = rc.try_borrow() {
                    if let Ok(mut st) = rt.shared.lock() {
                        st.settings.beat_glow = !st.settings.beat_glow;
                        st.save_settings();
                    }
                }
            }
        }),
        6 => PANEL_TARGET.with(|slot| {
            if let Some(ref rc) = *slot.borrow() {
                if let Ok(rt) = rc.try_borrow() {
                    if let Ok(mut st) = rt.shared.lock() {
                        st.previewing_lock_screen = !st.previewing_lock_screen;
                    }
                }
            }
        }),
        99 => PostQuitMessage(0),
        _ => {}
    }
}

unsafe fn add_tray_icon(hwnd: HWND) {
    let hinst = GetModuleHandleW(None).unwrap_or_default();
    let icon = LoadIconW(hinst, app_icon_res()).unwrap_or_default();
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY_ICON,
        hIcon: icon,
        ..Default::default()
    };
    let tip: Vec<u16> = "Lyricis - Synced Desktop Lyrics".encode_utf16().collect();
    let n = tip.len().min(nid.szTip.len() - 1);
    nid.szTip[..n].copy_from_slice(&tip[..n]);
    let _ = Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
}

fn unpack_pos(lparam: LPARAM, dpi: f32) -> (f32, f32) {
    let x = ((lparam.0 & 0xFFFF) as i16) as f32 / dpi;
    let y = (((lparam.0 >> 16) & 0xFFFF) as i16) as f32 / dpi;
    (x, y)
}

unsafe fn current_modifiers() -> egui::Modifiers {
    egui::Modifiers {
        alt: GetKeyState(VK_MENU.0 as i32) < 0,
        ctrl: GetKeyState(VK_CONTROL.0 as i32) < 0,
        shift: GetKeyState(VK_SHIFT.0 as i32) < 0,
        mac_cmd: false,
        command: GetKeyState(VK_CONTROL.0 as i32) < 0,
    }
}

fn vk_to_egui(vk: u16) -> Option<egui::Key> {
    if vk == VK_BACK.0 {
        Some(egui::Key::Backspace)
    } else if vk == VK_DELETE.0 {
        Some(egui::Key::Delete)
    } else if vk == VK_RETURN.0 {
        Some(egui::Key::Enter)
    } else if vk == VK_TAB.0 {
        Some(egui::Key::Tab)
    } else if vk == VK_SPACE.0 {
        Some(egui::Key::Space)
    } else if vk == VK_ESCAPE.0 {
        Some(egui::Key::Escape)
    } else if vk == VK_LEFT.0 {
        Some(egui::Key::ArrowLeft)
    } else if vk == VK_RIGHT.0 {
        Some(egui::Key::ArrowRight)
    } else if vk == VK_UP.0 {
        Some(egui::Key::ArrowUp)
    } else if vk == VK_DOWN.0 {
        Some(egui::Key::ArrowDown)
    } else if vk == VK_HOME.0 {
        Some(egui::Key::Home)
    } else if vk == VK_END.0 {
        Some(egui::Key::End)
    } else {
        None
    }
}
