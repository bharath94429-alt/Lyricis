use crate::win_state::{log_diag, RgbaImage};
use needle_core::types::{BeatGlowStyle, ColorPalette, GlowMotion, LiveSceneKind};
use windows::core::{Interface, PCSTR};
use windows::Win32::Foundation::{BOOL, HWND, RECT};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::D3D11_SRV_DIMENSION_TEXTURE2D;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_11_0,
    D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11BlendState, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext,
    ID3D11InputLayout, ID3D11Multithread, ID3D11PixelShader, ID3D11RasterizerState,
    ID3D11RenderTargetView, ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D,
    ID3D11VertexShader, D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_INDEX_BUFFER,
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BIND_VERTEX_BUFFER,
    D3D11_BLEND_BLEND_FACTOR, D3D11_BLEND_DESC, D3D11_BLEND_INV_BLEND_FACTOR,
    D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD, D3D11_COLOR_WRITE_ENABLE_ALL,
    D3D11_COMPARISON_NEVER, D3D11_CPU_ACCESS_WRITE, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_CULL_NONE, D3D11_FILL_SOLID,
    D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_INPUT_ELEMENT_DESC, D3D11_INPUT_PER_VERTEX_DATA,
    D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_WRITE_DISCARD, D3D11_RASTERIZER_DESC,
    D3D11_RENDER_TARGET_BLEND_DESC, D3D11_RESOURCE_MISC_GENERATE_MIPS, D3D11_SAMPLER_DESC,
    D3D11_SDK_VERSION, D3D11_SHADER_RESOURCE_VIEW_DESC, D3D11_SHADER_RESOURCE_VIEW_DESC_0,
    D3D11_SUBRESOURCE_DATA, D3D11_TEX2D_SRV, D3D11_TEXTURE2D_DESC, D3D11_TEXTURE_ADDRESS_BORDER,
    D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R32G32_FLOAT,
    DXGI_FORMAT_R32_UINT, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIFactory2, IDXGISwapChain1, DXGI_PRESENT, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
    DXGI_USAGE_RENDER_TARGET_OUTPUT,
};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LiveUniforms {
    pub resolution: [f32; 2],
    pub time: f32,
    pub speed: f32,
    pub reaction: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub beat_strength: f32,
    pub scene_kind: i32,
    pub glow_style: i32,
    pub glow_motion: i32,
    pub sync_to_music: i32,
    pub glow_multi_color: i32,
    pub glow_thickness: f32,
    pub glow_brightness: f32,
    pub glow_soft_reach: f32,
    pub glow_inset: f32,
    pub glow_corner_radius: f32,
    pub glow_core_sharpness: f32,
    pub glow_master_alpha: f32,
    pub notch_width: f32,
    pub notch_height: f32,
    pub max_glow_dist: f32,
    pub primary_color: [f32; 4],
    pub secondary_color: [f32; 4],
    pub accent_color: [f32; 4],
    pub quaternary_color: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LyricsUniforms {
    pub resolution: [f32; 2],
    pub time: f32,
    pub progress: f32,
    pub bass: f32,
    pub beat_strength: f32,
    pub particle_density: f32,
    pub scatter_amount: f32,
    pub rush_factor: f32,
    pub star_streaks: f32,
    pub warp_travel: f32,
    pub star_flow_speed: f32,
    pub primary_color: [f32; 4],
    pub secondary_color: [f32; 4],
    pub accent_color: [f32; 4],
    pub quaternary_color: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FlyWordUniforms {
    pub center: [f32; 2],
    pub half_size: [f32; 2],
    pub glyph_half_size: [f32; 2],
    pub viewport: [f32; 2],
    pub uv_bounds: [f32; 4],
    pub vel_screen: [f32; 2],
    pub _pad0: [f32; 2],
    pub hero_color: [f32; 4],
    pub muted_color: [f32; 4],
    pub bloom_color: [f32; 4],
    pub angle_rad: f32,
    pub blur_radius: f32,
    pub vel_scale: f32,
    pub alpha: f32,
    pub hero_mix: f32,
    pub glow_halo: f32,
    pub is_bokeh: f32,
    pub tex_per_pt: f32,
    pub sweep_progress: f32,
    pub sweep_intensity: f32,
    pub _pad_sweep0: f32,
    pub _pad_sweep1: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CoverGlassUniforms {
    pub resolution: [f32; 2],
    pub time: f32,
    pub blur_amount: f32,
    pub brightness: f32,
    pub vignette_amount: f32,
    pub refraction_strength: f32,
    pub _pad0: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EguiConstants {
    pub screen_size_points: [f32; 2],
    pub _pad: [f32; 2],
}

pub struct D3dContext {
    pub device: ID3D11Device,
    pub ctx: ID3D11DeviceContext,
    pub dcomp: IDCompositionDevice,
    pub factory2: IDXGIFactory2,

    pub vs_fullscreen: ID3D11VertexShader,
    pub ps_live_scene: ID3D11PixelShader,
    pub ps_glow_rim: ID3D11PixelShader,
    pub ps_panel_glass: ID3D11PixelShader,

    pub vs_lyrics: ID3D11VertexShader,
    pub ps_lyrics_backdrop: ID3D11PixelShader,

    pub vs_fly_word: ID3D11VertexShader,
    pub ps_fly_word: ID3D11PixelShader,

    pub vs_cover: ID3D11VertexShader,
    pub ps_cover_glass: ID3D11PixelShader,
    pub ps_video_wallpaper: ID3D11PixelShader,

    pub vs_egui: ID3D11VertexShader,
    pub ps_egui: ID3D11PixelShader,
    pub egui_layout: ID3D11InputLayout,

    pub blend_premul: ID3D11BlendState,
    pub blend_opaque: ID3D11BlendState,
    pub blend_factor: ID3D11BlendState,
    pub samp_clamp: ID3D11SamplerState,
    pub samp_border_zero: ID3D11SamplerState,
    pub raster_nocull: ID3D11RasterizerState,
    pub raster_scissor: ID3D11RasterizerState,

    pub cb_160: ID3D11Buffer,
    pub cb_16: ID3D11Buffer,

    pub blank_srv: ID3D11ShaderResourceView,
    pub artwork_srv: Option<ID3D11ShaderResourceView>,
    pub artwork_ver: u64,
}

const _: () = {
    assert!(std::mem::size_of::<LiveUniforms>() == 160);
    assert!(std::mem::size_of::<LyricsUniforms>() <= 160);
    assert!(std::mem::size_of::<FlyWordUniforms>() == 160);
    assert!(std::mem::size_of::<CoverGlassUniforms>() == 32);
    assert!(std::mem::size_of::<EguiConstants>() == 16);
};

impl D3dContext {
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let mut device = None;
            let mut ctx = None;
            let levels = [D3D_FEATURE_LEVEL_11_0];
            let mut driver_used = "hardware-video";
            if D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut ctx),
            )
            .is_err()
            {
                driver_used = "hardware";
                if let Err(hw_err) = D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_HARDWARE,
                    None,
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    Some(&levels),
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut ctx),
                ) {
                    log_diag(&format!(
                        "D3D11 hardware device unavailable ({hw_err}), trying WARP fallback"
                    ));
                    driver_used = "warp";
                    D3D11CreateDevice(
                        None,
                        D3D_DRIVER_TYPE_WARP,
                        None,
                        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                        Some(&levels),
                        D3D11_SDK_VERSION,
                        Some(&mut device),
                        None,
                        Some(&mut ctx),
                    )?;
                }
            }
            let device = device.unwrap();
            let ctx = ctx.unwrap();
            let mt_ok = if let Ok(mt) = device.cast::<ID3D11Multithread>() {
                let _ = mt.SetMultithreadProtected(true);
                true
            } else {
                false
            };
            log_diag(&format!(
                "D3D11 initialized ({driver_used}, multithread={mt_ok})"
            ));
            let dxgi_dev: IDXGIDevice = device.cast()?;
            let adapter = dxgi_dev.GetAdapter()?;
            let factory2: IDXGIFactory2 = adapter.GetParent()?;
            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi_dev)?;

            let live_src = include_str!("shaders/live_shaders.hlsl");
            let lyr_src = include_str!("shaders/lyrics_backdrop.hlsl");
            let fly_src = include_str!("shaders/fly_word.hlsl");
            let cov_src = include_str!("shaders/cover_glass.hlsl");
            let egui_src = include_str!("shaders/egui_dx11.hlsl");

            let (vs_fs_bc, _) = compile_hlsl(live_src, "vs_fullscreen", "vs_5_0")?;
            let (ps_live_bc, _) = compile_hlsl(live_src, "ps_live_scene", "ps_5_0")?;
            let (ps_glow_bc, _) = compile_hlsl(live_src, "ps_glow_rim", "ps_5_0")?;
            let (ps_panel_bc, _) = compile_hlsl(live_src, "ps_panel_glass", "ps_5_0")?;

            let (vs_lyr_bc, _) = compile_hlsl(lyr_src, "vs_lyrics", "vs_5_0")?;
            let (ps_lyr_bc, _) = compile_hlsl(lyr_src, "ps_lyrics_backdrop", "ps_5_0")?;

            let (vs_fly_bc, _) = compile_hlsl(fly_src, "vs_fly_word", "vs_5_0")?;
            let (ps_fly_bc, _) = compile_hlsl(fly_src, "ps_fly_word", "ps_5_0")?;

            let (vs_cov_bc, _) = compile_hlsl(cov_src, "vs_cover", "vs_5_0")?;
            let (ps_cov_bc, _) = compile_hlsl(cov_src, "ps_cover_glass", "ps_5_0")?;
            let (ps_vid_bc, _) = compile_hlsl(cov_src, "ps_video_wallpaper", "ps_5_0")?;

            let (vs_eg_bc, _) = compile_hlsl(egui_src, "vs_egui", "vs_5_0")?;
            let (ps_eg_bc, _) = compile_hlsl(egui_src, "ps_egui", "ps_5_0")?;

            let mut vs_fullscreen = None;
            device.CreateVertexShader(&vs_fs_bc, None, Some(&mut vs_fullscreen))?;
            let mut ps_live_scene = None;
            device.CreatePixelShader(&ps_live_bc, None, Some(&mut ps_live_scene))?;
            let mut ps_glow_rim = None;
            device.CreatePixelShader(&ps_glow_bc, None, Some(&mut ps_glow_rim))?;
            let mut ps_panel_glass = None;
            device.CreatePixelShader(&ps_panel_bc, None, Some(&mut ps_panel_glass))?;

            let mut vs_lyrics = None;
            device.CreateVertexShader(&vs_lyr_bc, None, Some(&mut vs_lyrics))?;
            let mut ps_lyrics_backdrop = None;
            device.CreatePixelShader(&ps_lyr_bc, None, Some(&mut ps_lyrics_backdrop))?;

            let mut vs_fly_word = None;
            device.CreateVertexShader(&vs_fly_bc, None, Some(&mut vs_fly_word))?;
            let mut ps_fly_word = None;
            device.CreatePixelShader(&ps_fly_bc, None, Some(&mut ps_fly_word))?;

            let mut vs_cover = None;
            device.CreateVertexShader(&vs_cov_bc, None, Some(&mut vs_cover))?;
            let mut ps_cover_glass = None;
            device.CreatePixelShader(&ps_cov_bc, None, Some(&mut ps_cover_glass))?;
            let mut ps_video_wallpaper = None;
            device.CreatePixelShader(&ps_vid_bc, None, Some(&mut ps_video_wallpaper))?;

            let mut vs_egui = None;
            device.CreateVertexShader(&vs_eg_bc, None, Some(&mut vs_egui))?;
            let mut ps_egui = None;
            device.CreatePixelShader(&ps_eg_bc, None, Some(&mut ps_egui))?;

            let pos_name = b"POSITION\0";
            let uv_name = b"TEXCOORD\0";
            let col_name = b"COLOR\0";
            let elems = [
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: PCSTR(pos_name.as_ptr()),
                    SemanticIndex: 0,
                    Format: DXGI_FORMAT_R32G32_FLOAT,
                    InputSlot: 0,
                    AlignedByteOffset: 0,
                    InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                    InstanceDataStepRate: 0,
                },
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: PCSTR(uv_name.as_ptr()),
                    SemanticIndex: 0,
                    Format: DXGI_FORMAT_R32G32_FLOAT,
                    InputSlot: 0,
                    AlignedByteOffset: 8,
                    InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                    InstanceDataStepRate: 0,
                },
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: PCSTR(col_name.as_ptr()),
                    SemanticIndex: 0,
                    Format: DXGI_FORMAT_R32_UINT,
                    InputSlot: 0,
                    AlignedByteOffset: 16,
                    InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                    InstanceDataStepRate: 0,
                },
            ];
            let mut egui_layout = None;
            device.CreateInputLayout(&elems, &vs_eg_bc, Some(&mut egui_layout))?;

            let blend_premul = create_blend(&device, true)?;
            let blend_opaque = create_blend(&device, false)?;
            let blend_factor = create_factor_blend(&device)?;
            let samp_clamp = create_sampler(&device, D3D11_TEXTURE_ADDRESS_CLAMP)?;
            let samp_border_zero = create_sampler(&device, D3D11_TEXTURE_ADDRESS_BORDER)?;
            let raster_nocull = create_raster(&device, false)?;
            let raster_scissor = create_raster(&device, true)?;

            let cb_160 = create_dyn_cb(&device, 160)?;
            let cb_16 = create_dyn_cb(&device, 16)?;
            let blank_srv = create_rgba_srv(
                &device,
                &ctx,
                &RgbaImage {
                    width: 2,
                    height: 2,
                    pixels: vec![255; 16],
                },
                false,
            )?;

            Ok(Self {
                device,
                ctx,
                dcomp,
                factory2,
                vs_fullscreen: vs_fullscreen.unwrap(),
                ps_live_scene: ps_live_scene.unwrap(),
                ps_glow_rim: ps_glow_rim.unwrap(),
                ps_panel_glass: ps_panel_glass.unwrap(),
                vs_lyrics: vs_lyrics.unwrap(),
                ps_lyrics_backdrop: ps_lyrics_backdrop.unwrap(),
                vs_fly_word: vs_fly_word.unwrap(),
                ps_fly_word: ps_fly_word.unwrap(),
                vs_cover: vs_cover.unwrap(),
                ps_cover_glass: ps_cover_glass.unwrap(),
                ps_video_wallpaper: ps_video_wallpaper.unwrap(),
                vs_egui: vs_egui.unwrap(),
                ps_egui: ps_egui.unwrap(),
                egui_layout: egui_layout.unwrap(),
                blend_premul,
                blend_opaque,
                blend_factor,
                samp_clamp,
                samp_border_zero,
                raster_nocull,
                raster_scissor,
                cb_160,
                cb_16,
                blank_srv,
                artwork_srv: None,
                artwork_ver: 0,
            })
        }
    }

    pub fn sync_artwork(&mut self, img: Option<&RgbaImage>, version: u64) {
        if self.artwork_ver == version {
            return;
        }
        self.artwork_ver = version;
        self.artwork_srv =
            img.and_then(|im| create_rgba_srv(&self.device, &self.ctx, im, true).ok());
    }

    pub fn update_cb<T: Copy>(&self, buf: &ID3D11Buffer, val: &T) {
        unsafe {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if self
                .ctx
                .Map(buf, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))
                .is_ok()
            {
                std::ptr::copy_nonoverlapping(val as *const T, mapped.pData as *mut T, 1);
                self.ctx.Unmap(buf, 0);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_fullscreen_quad(
        &self,
        rtv: &ID3D11RenderTargetView,
        w: u32,
        h: u32,
        vs: &ID3D11VertexShader,
        ps: &ID3D11PixelShader,
        cb: &ID3D11Buffer,
        srv: Option<&ID3D11ShaderResourceView>,
        premultiplied: bool,
        clear_first: bool,
    ) {
        self.draw_fullscreen_quad_blended(
            rtv,
            w,
            h,
            vs,
            ps,
            cb,
            srv,
            None,
            premultiplied,
            clear_first,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_fullscreen_quad_blended(
        &self,
        rtv: &ID3D11RenderTargetView,
        w: u32,
        h: u32,
        vs: &ID3D11VertexShader,
        ps: &ID3D11PixelShader,
        cb: &ID3D11Buffer,
        srv: Option<&ID3D11ShaderResourceView>,
        factor_alpha: Option<f32>,
        premultiplied: bool,
        clear_first: bool,
    ) {
        unsafe {
            let vp = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: w as f32,
                Height: h as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            self.ctx
                .OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            if clear_first {
                self.ctx.ClearRenderTargetView(rtv, &[0.0, 0.0, 0.0, 0.0]);
            }
            self.ctx.RSSetViewports(Some(&[vp]));
            self.ctx.RSSetState(&self.raster_nocull);
            if let Some(a) = factor_alpha {
                let f = a.clamp(0.0, 1.0);
                self.ctx
                    .OMSetBlendState(&self.blend_factor, Some(&[f, f, f, f]), 0xFFFF_FFFF);
            } else {
                self.ctx.OMSetBlendState(
                    if premultiplied {
                        &self.blend_premul
                    } else {
                        &self.blend_opaque
                    },
                    None,
                    0xFFFF_FFFF,
                );
            }
            self.ctx.IASetInputLayout(None);
            self.ctx
                .IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            self.ctx.VSSetShader(vs, None);
            self.ctx.PSSetShader(ps, None);
            self.ctx.PSSetConstantBuffers(0, Some(&[Some(cb.clone())]));
            self.ctx
                .PSSetSamplers(0, Some(&[Some(self.samp_clamp.clone())]));
            if let Some(s) = srv {
                self.ctx.PSSetShaderResources(0, Some(&[Some(s.clone())]));
            }
            self.ctx.Draw(4, 0);
        }
    }
}

pub struct CompWindowSurface {
    pub hwnd: HWND,
    pub swapchain: IDXGISwapChain1,
    pub rtv: Option<ID3D11RenderTargetView>,
    pub width: u32,
    pub height: u32,
    _target: Option<IDCompositionTarget>,
    _visual: Option<IDCompositionVisual>,
}

impl CompWindowSurface {
    pub fn new(
        d3d: &D3dContext,
        hwnd: HWND,
        width: u32,
        height: u32,
    ) -> windows::core::Result<Self> {
        let w = width.max(2);
        let h = height.max(2);
        unsafe {
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w,
                Height: h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: BOOL(0),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };
            let swapchain = d3d
                .factory2
                .CreateSwapChainForComposition(&d3d.device, &desc, None)?;
            let back: ID3D11Texture2D = swapchain.GetBuffer(0)?;
            let mut rtv = None;
            d3d.device
                .CreateRenderTargetView(&back, None, Some(&mut rtv))?;

            let target = d3d.dcomp.CreateTargetForHwnd(hwnd, true)?;
            let visual = d3d.dcomp.CreateVisual()?;
            visual.SetContent(&swapchain)?;
            target.SetRoot(&visual)?;
            d3d.dcomp.Commit()?;

            Ok(Self {
                hwnd,
                swapchain,
                rtv,
                width: w,
                height: h,
                _target: Some(target),
                _visual: Some(visual),
            })
        }
    }

    pub fn new_hwnd(
        d3d: &D3dContext,
        hwnd: HWND,
        width: u32,
        height: u32,
    ) -> windows::core::Result<Self> {
        let w = width.max(2);
        let h = height.max(2);
        unsafe {
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w,
                Height: h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: BOOL(0),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: windows::Win32::Graphics::Dxgi::Common::DXGI_ALPHA_MODE_UNSPECIFIED,
                Flags: 0,
            };
            let swapchain =
                d3d.factory2
                    .CreateSwapChainForHwnd(&d3d.device, hwnd, &desc, None, None)?;
            let back: ID3D11Texture2D = swapchain.GetBuffer(0)?;
            let mut rtv = None;
            d3d.device
                .CreateRenderTargetView(&back, None, Some(&mut rtv))?;
            Ok(Self {
                hwnd,
                swapchain,
                rtv,
                width: w,
                height: h,
                _target: None,
                _visual: None,
            })
        }
    }

    pub fn rtv_ref(&self) -> Option<&ID3D11RenderTargetView> {
        self.rtv.as_ref()
    }

    pub fn resize(&mut self, d3d: &D3dContext, width: u32, height: u32) {
        let w = width.max(2);
        let h = height.max(2);
        if w == self.width && h == self.height {
            return;
        }
        unsafe {
            d3d.ctx.OMSetRenderTargets(None, None);
            self.rtv = None;
            if self
                .swapchain
                .ResizeBuffers(2, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG(0))
                .is_ok()
            {
                if let Ok(back) = self.swapchain.GetBuffer::<ID3D11Texture2D>(0) {
                    let mut rtv = None;
                    if d3d
                        .device
                        .CreateRenderTargetView(&back, None, Some(&mut rtv))
                        .is_ok()
                    {
                        self.rtv = rtv;
                        self.width = w;
                        self.height = h;
                    }
                }
            }
        }
    }

    pub fn present(&self) {
        unsafe {
            let _ = self.swapchain.Present(1, DXGI_PRESENT(0));
        }
    }
}

pub struct OffscreenTarget {
    pub tex: ID3D11Texture2D,
    pub rtv: ID3D11RenderTargetView,
    pub srv: ID3D11ShaderResourceView,
    pub width: u32,
    pub height: u32,
}

impl OffscreenTarget {
    pub fn new(d3d: &D3dContext, width: u32, height: u32) -> windows::core::Result<Self> {
        let w = width.max(8);
        let h = height.max(8);
        unsafe {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
                ..Default::default()
            };
            let mut tex = None;
            d3d.device.CreateTexture2D(&desc, None, Some(&mut tex))?;
            let tex = tex.unwrap();
            let mut rtv = None;
            let mut srv = None;
            d3d.device
                .CreateRenderTargetView(&tex, None, Some(&mut rtv))?;
            d3d.device
                .CreateShaderResourceView(&tex, None, Some(&mut srv))?;
            Ok(Self {
                tex,
                rtv: rtv.unwrap(),
                srv: srv.unwrap(),
                width: w,
                height: h,
            })
        }
    }
}

pub struct EguiRendererDx11 {
    textures: std::collections::HashMap<egui::TextureId, ID3D11ShaderResourceView>,
}

impl EguiRendererDx11 {
    pub fn new() -> Self {
        Self {
            textures: std::collections::HashMap::new(),
        }
    }

    pub fn set_user_srv(&mut self, id: u64, srv: ID3D11ShaderResourceView) -> egui::TextureId {
        let tid = egui::TextureId::User(id);
        self.textures.insert(tid, srv);
        tid
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        d3d: &D3dContext,
        rtv: &ID3D11RenderTargetView,
        width_px: u32,
        height_px: u32,
        dpi_scale: f32,
        textures_delta: egui::TexturesDelta,
        primitives: Vec<egui::ClippedPrimitive>,
        clear_color: Option<[f32; 4]>,
    ) {
        for (id, delta) in textures_delta.set {
            self.apply_texture_delta(d3d, id, delta);
        }
        unsafe {
            if let Some(c) = clear_color {
                d3d.ctx.ClearRenderTargetView(rtv, &c);
            }
            let vp = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: width_px as f32,
                Height: height_px as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            d3d.ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            d3d.ctx.RSSetViewports(Some(&[vp]));
            d3d.ctx.RSSetState(&d3d.raster_scissor);
            d3d.ctx
                .OMSetBlendState(&d3d.blend_premul, None, 0xFFFF_FFFF);
            d3d.ctx.IASetInputLayout(&d3d.egui_layout);
            d3d.ctx
                .IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            d3d.ctx.VSSetShader(&d3d.vs_egui, None);
            d3d.ctx.PSSetShader(&d3d.ps_egui, None);
            d3d.ctx
                .PSSetSamplers(0, Some(&[Some(d3d.samp_clamp.clone())]));

            let cb_val = EguiConstants {
                screen_size_points: [
                    width_px as f32 / dpi_scale.max(0.5),
                    height_px as f32 / dpi_scale.max(0.5),
                ],
                _pad: [0.0, 0.0],
            };
            d3d.update_cb(&d3d.cb_16, &cb_val);
            d3d.ctx
                .VSSetConstantBuffers(0, Some(&[Some(d3d.cb_16.clone())]));

            for prim in primitives {
                let egui::epaint::Primitive::Mesh(mesh) = prim.primitive else {
                    continue;
                };
                if mesh.vertices.is_empty() || mesh.indices.is_empty() {
                    continue;
                }
                let Some(srv) = self.textures.get(&mesh.texture_id) else {
                    continue;
                };
                let clip = RECT {
                    left: ((prim.clip_rect.min.x * dpi_scale).floor() as i32).max(0),
                    top: ((prim.clip_rect.min.y * dpi_scale).floor() as i32).max(0),
                    right: ((prim.clip_rect.max.x * dpi_scale).ceil() as i32).min(width_px as i32),
                    bottom: ((prim.clip_rect.max.y * dpi_scale).ceil() as i32)
                        .min(height_px as i32),
                };
                if clip.right <= clip.left || clip.bottom <= clip.top {
                    continue;
                }
                d3d.ctx.RSSetScissorRects(Some(&[clip]));

                if let (Ok(vb), Ok(ib)) = (
                    create_imm_buffer(&d3d.device, &mesh.vertices, D3D11_BIND_VERTEX_BUFFER),
                    create_imm_buffer(&d3d.device, &mesh.indices, D3D11_BIND_INDEX_BUFFER),
                ) {
                    let stride = std::mem::size_of::<egui::epaint::Vertex>() as u32;
                    let offset = 0u32;
                    d3d.ctx
                        .IASetVertexBuffers(0, 1, Some(&Some(vb)), Some(&stride), Some(&offset));
                    d3d.ctx.IASetIndexBuffer(
                        &ib,
                        windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32_UINT,
                        0,
                    );
                    d3d.ctx.PSSetShaderResources(0, Some(&[Some(srv.clone())]));
                    d3d.ctx.DrawIndexed(mesh.indices.len() as u32, 0, 0);
                }
            }
        }
        for id in textures_delta.free {
            self.textures.remove(&id);
        }
    }

    fn apply_texture_delta(
        &mut self,
        d3d: &D3dContext,
        id: egui::TextureId,
        delta: egui::epaint::ImageDelta,
    ) {
        let [w, h] = delta.image.size();
        if w == 0 || h == 0 {
            return;
        }
        let rgba: Vec<u8> = match delta.image {
            egui::ImageData::Color(c) => c.pixels.iter().flat_map(|p| p.to_array()).collect(),
            egui::ImageData::Font(f) => f.srgba_pixels(None).flat_map(|p| p.to_array()).collect(),
        };
        if let Some([px, py]) = delta.pos {
            if let Some(existing) = self.textures.get(&id) {
                unsafe {
                    if let Ok(res) = existing.GetResource() {
                        let box_r = windows::Win32::Graphics::Direct3D11::D3D11_BOX {
                            left: px as u32,
                            top: py as u32,
                            front: 0,
                            right: (px + w) as u32,
                            bottom: (py + h) as u32,
                            back: 1,
                        };
                        d3d.ctx.UpdateSubresource(
                            &res,
                            0,
                            Some(&box_r),
                            rgba.as_ptr() as *const _,
                            (w * 4) as u32,
                            0,
                        );
                        return;
                    }
                }
            }
        }
        if let Ok(srv) = create_rgba_srv(
            &d3d.device,
            &d3d.ctx,
            &RgbaImage {
                width: w as u32,
                height: h as u32,
                pixels: rgba,
            },
            false,
        ) {
            self.textures.insert(id, srv);
        }
    }
}

pub fn create_rgba_srv(
    device: &ID3D11Device,
    ctx: &ID3D11DeviceContext,
    img: &RgbaImage,
    mipmapped: bool,
) -> windows::core::Result<ID3D11ShaderResourceView> {
    unsafe {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: img.width.max(1),
            Height: img.height.max(1),
            MipLevels: if mipmapped { 0 } else { 1 },
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: if mipmapped {
                (D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET).0 as u32
            } else {
                D3D11_BIND_SHADER_RESOURCE.0 as u32
            },
            CPUAccessFlags: 0,
            MiscFlags: if mipmapped {
                D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32
            } else {
                0
            },
        };
        let mut tex = None;
        if mipmapped {
            device.CreateTexture2D(&desc, None, Some(&mut tex))?;
            let tex = tex.unwrap();
            ctx.UpdateSubresource(
                &tex,
                0,
                None,
                img.pixels.as_ptr() as *const _,
                img.width * 4,
                0,
            );
            let srv_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2D: D3D11_TEX2D_SRV {
                        MostDetailedMip: 0,
                        MipLevels: u32::MAX,
                    },
                },
            };
            let mut srv = None;
            device.CreateShaderResourceView(&tex, Some(&srv_desc), Some(&mut srv))?;
            let srv = srv.unwrap();
            ctx.GenerateMips(&srv);
            Ok(srv)
        } else {
            let init = D3D11_SUBRESOURCE_DATA {
                pSysMem: img.pixels.as_ptr() as *const _,
                SysMemPitch: img.width * 4,
                SysMemSlicePitch: 0,
            };
            device.CreateTexture2D(&desc, Some(&init), Some(&mut tex))?;
            let mut srv = None;
            device.CreateShaderResourceView(&tex.unwrap(), None, Some(&mut srv))?;
            Ok(srv.unwrap())
        }
    }
}

fn compile_hlsl(src: &str, entry: &str, target: &str) -> windows::core::Result<(Vec<u8>, String)> {
    unsafe {
        let mut blob = None;
        let mut err = None;
        let c_entry = format!("{entry}\0");
        let c_target = format!("{target}\0");
        let res = D3DCompile(
            src.as_ptr() as *const _,
            src.len(),
            None,
            None,
            None,
            PCSTR(c_entry.as_ptr()),
            PCSTR(c_target.as_ptr()),
            1 << 15, // optimization level 3
            0,
            &mut blob,
            Some(&mut err),
        );
        if let Err(e) = res {
            let msg = err
                .map(|b| {
                    std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize())
                })
                .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
                .unwrap_or_default();
            log_diag(&format!("HLSL compile error ({entry}): {msg}"));
            eprintln!("HLSL compile error ({entry}): {msg}");
            return Err(e);
        }
        let b = blob.unwrap();
        let slice =
            std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize());
        Ok((slice.to_vec(), String::new()))
    }
}

unsafe fn create_blend(
    device: &ID3D11Device,
    premul: bool,
) -> windows::core::Result<ID3D11BlendState> {
    let mut desc = D3D11_BLEND_DESC::default();
    desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
        BlendEnable: BOOL(if premul { 1 } else { 0 }),
        SrcBlend: D3D11_BLEND_ONE,
        DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
        BlendOp: D3D11_BLEND_OP_ADD,
        SrcBlendAlpha: D3D11_BLEND_ONE,
        DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
        BlendOpAlpha: D3D11_BLEND_OP_ADD,
        RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
    };
    let mut out = None;
    device.CreateBlendState(&desc, Some(&mut out))?;
    Ok(out.unwrap())
}

unsafe fn create_factor_blend(device: &ID3D11Device) -> windows::core::Result<ID3D11BlendState> {
    let mut desc = D3D11_BLEND_DESC::default();
    desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
        BlendEnable: BOOL(1),
        SrcBlend: D3D11_BLEND_BLEND_FACTOR,
        DestBlend: D3D11_BLEND_INV_BLEND_FACTOR,
        BlendOp: D3D11_BLEND_OP_ADD,
        SrcBlendAlpha: D3D11_BLEND_ONE,
        DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
        BlendOpAlpha: D3D11_BLEND_OP_ADD,
        RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
    };
    let mut out = None;
    device.CreateBlendState(&desc, Some(&mut out))?;
    Ok(out.unwrap())
}

unsafe fn create_sampler(
    device: &ID3D11Device,
    addr: windows::Win32::Graphics::Direct3D11::D3D11_TEXTURE_ADDRESS_MODE,
) -> windows::core::Result<ID3D11SamplerState> {
    let desc = D3D11_SAMPLER_DESC {
        Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: addr,
        AddressV: addr,
        AddressW: addr,
        MipLODBias: 0.0,
        MaxAnisotropy: 1,
        ComparisonFunc: D3D11_COMPARISON_NEVER,
        BorderColor: [0.0, 0.0, 0.0, 0.0],
        MinLOD: 0.0,
        MaxLOD: f32::MAX,
    };
    let mut out = None;
    device.CreateSamplerState(&desc, Some(&mut out))?;
    Ok(out.unwrap())
}

unsafe fn create_raster(
    device: &ID3D11Device,
    scissor: bool,
) -> windows::core::Result<ID3D11RasterizerState> {
    let desc = D3D11_RASTERIZER_DESC {
        FillMode: D3D11_FILL_SOLID,
        CullMode: D3D11_CULL_NONE,
        ScissorEnable: BOOL(if scissor { 1 } else { 0 }),
        DepthClipEnable: BOOL(1),
        ..Default::default()
    };
    let mut out = None;
    device.CreateRasterizerState(&desc, Some(&mut out))?;
    Ok(out.unwrap())
}

unsafe fn create_dyn_cb(device: &ID3D11Device, bytes: u32) -> windows::core::Result<ID3D11Buffer> {
    let desc = windows::Win32::Graphics::Direct3D11::D3D11_BUFFER_DESC {
        ByteWidth: bytes,
        Usage: D3D11_USAGE_DYNAMIC,
        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
        ..Default::default()
    };
    let mut out = None;
    device.CreateBuffer(&desc, None, Some(&mut out))?;
    Ok(out.unwrap())
}

unsafe fn create_imm_buffer<T>(
    device: &ID3D11Device,
    data: &[T],
    bind: windows::Win32::Graphics::Direct3D11::D3D11_BIND_FLAG,
) -> windows::core::Result<ID3D11Buffer> {
    let desc = windows::Win32::Graphics::Direct3D11::D3D11_BUFFER_DESC {
        ByteWidth: std::mem::size_of_val(data) as u32,
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: bind.0 as u32,
        ..Default::default()
    };
    let sub = D3D11_SUBRESOURCE_DATA {
        pSysMem: data.as_ptr() as *const _,
        SysMemPitch: 0,
        SysMemSlicePitch: 0,
    };
    let mut out = None;
    device.CreateBuffer(&desc, Some(&sub), Some(&mut out))?;
    Ok(out.unwrap())
}

pub fn live_scene_index(k: LiveSceneKind) -> i32 {
    match k {
        LiveSceneKind::Aurora => 0,
        LiveSceneKind::Silk => 1,
        LiveSceneKind::Tide => 2,
        LiveSceneKind::InkBloom => 3,
        LiveSceneKind::Kaleidoscope => 4,
        LiveSceneKind::Marble => 5,
        LiveSceneKind::Meadow => 6,
        LiveSceneKind::MoonSea => 7,
        LiveSceneKind::Rain => 8,
        LiveSceneKind::Snow => 9,
    }
}

pub fn glow_style_index(s: BeatGlowStyle) -> i32 {
    match s {
        BeatGlowStyle::NeonRing => 0,
        BeatGlowStyle::SoftRim => 1,
        BeatGlowStyle::EdgeAura => 2,
        BeatGlowStyle::PulseBars => 3,
        BeatGlowStyle::CornerBloom => 4,
        BeatGlowStyle::PrismRim => 5,
        BeatGlowStyle::CalmAmbient => 6,
    }
}

pub fn glow_motion_index(m: GlowMotion) -> i32 {
    match m {
        GlowMotion::CalmFlow => 0,
        GlowMotion::Steady => 1,
        GlowMotion::Orbit => 2,
        GlowMotion::Wave => 3,
        GlowMotion::Breathe => 4,
        GlowMotion::Heartbeat => 5,
        GlowMotion::Reactive => 6,
    }
}

pub fn palette_floats(p: &ColorPalette) -> ([f32; 4], [f32; 4], [f32; 4], [f32; 4]) {
    (
        [p.primary.r, p.primary.g, p.primary.b, 1.0],
        [p.secondary.r, p.secondary.g, p.secondary.b, 1.0],
        [p.accent.r, p.accent.g, p.accent.b, 1.0],
        [p.quaternary.r, p.quaternary.g, p.quaternary.b, 1.0],
    )
}
