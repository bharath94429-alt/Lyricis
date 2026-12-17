use crate::win_state::SharedState;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator,
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
    WAVEFORMATEX,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED,
};

pub fn start_wasapi_worker(state: SharedState, shutdown: Arc<AtomicBool>) {
    thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);

        while !shutdown.load(Ordering::Relaxed) {
            let needed = state
                .lock()
                .map(|st| {
                    let is_playing = st
                        .current_track
                        .as_ref()
                        .map(|t| t.is_playing)
                        .unwrap_or(false);
                    is_playing
                        && (st.settings.glow_sync_to_music || st.settings.live_reaction > 0.05)
                })
                .unwrap_or(false);

            if !needed {
                thread::sleep(Duration::from_millis(350));
                continue;
            }

            if let Err(()) = run_loopback_session(&state, &shutdown) {
                thread::sleep(Duration::from_millis(800));
            }
        }
    });
}

unsafe fn run_loopback_session(state: &SharedState, shutdown: &Arc<AtomicBool>) -> Result<(), ()> {
    let enumerator: IMMDeviceEnumerator =
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|_| ())?;
    let device = enumerator
        .GetDefaultAudioEndpoint(eRender, eConsole)
        .map_err(|_| ())?;
    let audio_client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(|_| ())?;
    let mix_ptr: *mut WAVEFORMATEX = audio_client.GetMixFormat().map_err(|_| ())?;
    if mix_ptr.is_null() {
        return Err(());
    }

    let mix = *mix_ptr;
    let channels = (mix.nChannels as usize).max(1);
    let sample_rate = (mix.nSamplesPerSec as f32).max(8000.0);
    let bits = mix.wBitsPerSample;

    // 40ms buffer in 100ns units
    let res = audio_client.Initialize(
        AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_LOOPBACK,
        400_000,
        0,
        mix_ptr,
        None,
    );
    CoTaskMemFree(Some(mix_ptr as *const _));
    res.map_err(|_| ())?;

    let capture: IAudioCaptureClient = audio_client.GetService().map_err(|_| ())?;
    audio_client.Start().map_err(|_| ())?;

    let mut mono_buf: Vec<f32> = Vec::with_capacity(2048);

    while !shutdown.load(Ordering::Relaxed) {
        let still_needed = state
            .lock()
            .map(|st| {
                let is_playing = st
                    .current_track
                    .as_ref()
                    .map(|t| t.is_playing)
                    .unwrap_or(false);
                is_playing && (st.settings.glow_sync_to_music || st.settings.live_reaction > 0.05)
            })
            .unwrap_or(false);
        if !still_needed {
            break;
        }

        thread::sleep(Duration::from_millis(18));

        while let Ok(pkt_len) = capture.GetNextPacketSize() {
            if pkt_len == 0 {
                break;
            }
            let mut data_ptr: *mut u8 = std::ptr::null_mut();
            let mut num_frames = 0u32;
            let mut flags = 0u32;
            if capture
                .GetBuffer(&mut data_ptr, &mut num_frames, &mut flags, None, None)
                .is_err()
            {
                break;
            }

            if (flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) == 0 && !data_ptr.is_null() {
                mono_buf.clear();
                let frames = num_frames as usize;
                if bits == 32 {
                    let floats =
                        std::slice::from_raw_parts(data_ptr as *const f32, frames * channels);
                    for ch_slice in floats.chunks_exact(channels) {
                        let sum: f32 = ch_slice.iter().copied().sum();
                        mono_buf.push(sum / channels as f32);
                    }
                } else if bits == 16 {
                    let ints =
                        std::slice::from_raw_parts(data_ptr as *const i16, frames * channels);
                    for ch_slice in ints.chunks_exact(channels) {
                        let sum: f32 = ch_slice.iter().map(|&s| s as f32 / 32768.0).sum();
                        mono_buf.push(sum / channels as f32);
                    }
                }
                if !mono_buf.is_empty() {
                    if let Ok(mut st) = state.lock() {
                        st.push_audio_samples(&mono_buf, sample_rate);
                    }
                }
            }
            let _ = capture.ReleaseBuffer(num_frames);
        }
    }

    let _ = audio_client.Stop();
    Ok(())
}
