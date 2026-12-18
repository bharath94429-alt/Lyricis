use crate::gfx_d3d11::D3dContext;
use crate::win_state::log_diag;
use windows::core::{implement, BSTR};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11ShaderResourceView, ID3D11Texture2D, D3D11_BIND_RENDER_TARGET,
    D3D11_BIND_SHADER_RESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Media::MediaFoundation::{
    CLSID_MFMediaEngineClassFactory, IMFMediaEngine, IMFMediaEngineClassFactory,
    IMFMediaEngineNotify, IMFMediaEngineNotify_Impl, MFCreateAttributes, MFCreateDXGIDeviceManager,
    MFStartup, MFVideoNormalizedRect, MFSTARTUP_NOSOCKET, MF_API_VERSION,
    MF_MEDIA_ENGINE_AUDIO_CATEGORY, MF_MEDIA_ENGINE_DXGI_MANAGER,
    MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

#[implement(IMFMediaEngineNotify)]
struct EngineNotify;

impl IMFMediaEngineNotify_Impl for EngineNotify_Impl {
    fn EventNotify(&self, _event: u32, _param1: usize, _param2: u32) -> windows::core::Result<()> {
        Ok(())
    }
}

pub struct LiveVideoPlayer {
    engine: Option<IMFMediaEngine>,
    current_path: String,
    pub is_paused: bool,
    last_speed: f64,
    tex: Option<ID3D11Texture2D>,
    pub srv: Option<ID3D11ShaderResourceView>,
    width: u32,
    height: u32,
    logged_first_frame: bool,
}

impl LiveVideoPlayer {
    pub fn new() -> Self {
        unsafe {
            let _ = MFStartup(MF_API_VERSION, MFSTARTUP_NOSOCKET);
        }
        Self {
            engine: None,
            current_path: String::new(),
            is_paused: false,
            last_speed: 1.0,
            tex: None,
            srv: None,
            width: 0,
            height: 0,
            logged_first_frame: false,
        }
    }

    pub fn sync(&mut self, d3d: &D3dContext, video_path: &str, paused: bool, speed: f64) {
        if video_path.is_empty() {
            if self.engine.is_some() {
                unsafe {
                    if let Some(ref e) = self.engine {
                        let _ = e.Shutdown();
                    }
                }
                self.engine = None;
                self.current_path.clear();
                self.srv = None;
                self.tex = None;
                self.logged_first_frame = false;
            }
            return;
        }

        if video_path != self.current_path {
            self.open_video(d3d, video_path);
            self.current_path = video_path.to_string();
            self.is_paused = false;
            self.last_speed = 1.0;
        }

        if let Some(ref e) = self.engine {
            unsafe {
                if paused != self.is_paused {
                    if paused {
                        let _ = e.Pause();
                    } else {
                        let _ = e.Play();
                    }
                    self.is_paused = paused;
                }
                if (speed - self.last_speed).abs() > 0.02 {
                    let _ = e.SetPlaybackRate(speed.clamp(0.25, 2.0));
                    self.last_speed = speed;
                }
            }
        }
    }

    pub fn update_frame(&mut self, d3d: &D3dContext) -> Option<&ID3D11ShaderResourceView> {
        let engine = self.engine.as_ref()?;
        unsafe {
            if let Ok(pts) = engine.OnVideoStreamTick() {
                if pts >= 0 {
                    let mut vw = 0u32;
                    let mut vh = 0u32;
                    let _ = engine.GetNativeVideoSize(Some(&mut vw), Some(&mut vh));
                    if vw > 0 && vh > 0 {
                        let target_w = vw.min(1920);
                        let target_h = ((vh as f64 * target_w as f64) / vw as f64).round() as u32;
                        let tw = target_w.max(2);
                        let th = target_h.max(2);
                        if tw != self.width || th != self.height || self.tex.is_none() {
                            let desc = D3D11_TEXTURE2D_DESC {
                                Width: tw,
                                Height: th,
                                MipLevels: 1,
                                ArraySize: 1,
                                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                                SampleDesc: DXGI_SAMPLE_DESC {
                                    Count: 1,
                                    Quality: 0,
                                },
                                Usage: D3D11_USAGE_DEFAULT,
                                BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0
                                    as u32,
                                ..Default::default()
                            };
                            let mut tex = None;
                            if d3d
                                .device
                                .CreateTexture2D(&desc, None, Some(&mut tex))
                                .is_ok()
                            {
                                let t = tex.unwrap();
                                let mut srv = None;
                                if d3d
                                    .device
                                    .CreateShaderResourceView(&t, None, Some(&mut srv))
                                    .is_ok()
                                {
                                    self.tex = Some(t);
                                    self.srv = srv;
                                    self.width = tw;
                                    self.height = th;
                                }
                            }
                        }
                        if let Some(ref tex) = self.tex {
                            let src_norm = MFVideoNormalizedRect {
                                left: 0.0,
                                top: 0.0,
                                right: 1.0,
                                bottom: 1.0,
                            };
                            let dst = RECT {
                                left: 0,
                                top: 0,
                                right: self.width as i32,
                                bottom: self.height as i32,
                            };
                            let bg = windows::Win32::Media::MediaFoundation::MFARGB {
                                rgbBlue: 0,
                                rgbGreen: 0,
                                rgbRed: 0,
                                rgbAlpha: 255,
                            };
                            if let Err(e) =
                                engine.TransferVideoFrame(tex, Some(&src_norm), &dst, Some(&bg))
                            {
                                if !self.logged_first_frame {
                                    self.logged_first_frame = true;
                                    log_diag(&format!("LiveVideo TransferVideoFrame failed: {e}"));
                                }
                            } else if !self.logged_first_frame {
                                self.logged_first_frame = true;
                                log_diag(&format!(
                                    "LiveVideo first frame rendered: {}x{}",
                                    self.width, self.height
                                ));
                            }
                        }
                    }
                }
            }
        }
        self.srv.as_ref()
    }

    fn open_video(&mut self, d3d: &D3dContext, path: &str) {
        unsafe {
            if let Some(ref prev) = self.engine {
                let _ = prev.Shutdown();
            }
            self.engine = None;
            self.logged_first_frame = false;

            let mut reset_token = 0u32;
            let mut dxgi_mgr = None;
            if let Err(e) = MFCreateDXGIDeviceManager(&mut reset_token, &mut dxgi_mgr) {
                log_diag(&format!("MFCreateDXGIDeviceManager failed: {e}"));
                return;
            }
            let Some(mgr) = dxgi_mgr else { return };
            if let Err(e) = mgr.ResetDevice(&d3d.device, reset_token) {
                log_diag(&format!("IMFDXGIDeviceManager::ResetDevice failed: {e}"));
                return;
            }

            let mut attrs = None;
            if MFCreateAttributes(&mut attrs, 4).is_err() {
                return;
            }
            let Some(attrs) = attrs else { return };
            let notify: IMFMediaEngineNotify = EngineNotify.into();
            let _ = attrs.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &mgr);
            let _ = attrs.SetUnknown(
                &windows::Win32::Media::MediaFoundation::MF_MEDIA_ENGINE_CALLBACK,
                &notify,
            );
            let _ = attrs.SetUINT32(
                &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
            );
            let _ = attrs.SetUINT32(&MF_MEDIA_ENGINE_AUDIO_CATEGORY, 11);

            let Ok(factory) = CoCreateInstance::<_, IMFMediaEngineClassFactory>(
                &CLSID_MFMediaEngineClassFactory,
                None,
                CLSCTX_INPROC_SERVER,
            ) else {
                log_diag("IMFMediaEngineClassFactory CoCreateInstance failed");
                return;
            };
            let engine = match factory.CreateInstance(0, &attrs) {
                Ok(e) => e,
                Err(err) => {
                    log_diag(&format!("MFMediaEngine CreateInstance failed: {err}"));
                    return;
                }
            };
            let _ = engine.SetLoop(true);
            let _ = engine.SetMuted(true);
            let _ = engine.SetAutoPlay(true);
            let uri_str = path_to_file_uri(path);
            let uri = BSTR::from(uri_str.clone());
            if let Err(e) = engine.SetSource(&uri) {
                log_diag(&format!("MFMediaEngine SetSource({uri_str}) failed: {e}"));
            } else {
                log_diag(&format!("MFMediaEngine opened {uri_str}"));
            }
            let _ = engine.Play();
            self.engine = Some(engine);
        }
    }
}

fn path_to_file_uri(path: &str) -> String {
    let norm = path.replace('\\', "/");
    let stripped = norm.strip_prefix('/').unwrap_or(&norm);
    let mut encoded = String::with_capacity(stripped.len() + 16);
    for b in stripped.as_bytes() {
        let ch = *b as char;
        if b.is_ascii_alphanumeric() || matches!(ch, '/' | ':' | '-' | '_' | '.' | '~') {
            encoded.push(ch);
        } else {
            encoded.push_str(&format!("%{:02X}", b));
        }
    }
    format!("file:///{encoded}")
}
