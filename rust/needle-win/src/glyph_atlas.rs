use crate::fonts::EMBEDDED_FONTS;
use crate::gfx_d3d11::D3dContext;
use needle_core::types::LyricsFontPreset;
use std::collections::{HashMap, VecDeque};
use windows::core::{Interface, HSTRING};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
    D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1DeviceContext, ID2D1Factory1, ID2D1RenderTarget, ID2D1SolidColorBrush,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_FACTORY_TYPE_SINGLE_THREADED,
};
use windows::Win32::Graphics::Direct3D::D3D11_SRV_DIMENSION_TEXTURE2D;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11ShaderResourceView, ID3D11Texture2D, D3D11_BIND_RENDER_TARGET,
    D3D11_BIND_SHADER_RESOURCE, D3D11_BOX, D3D11_RESOURCE_MISC_GENERATE_MIPS,
    D3D11_SHADER_RESOURCE_VIEW_DESC, D3D11_SHADER_RESOURCE_VIEW_DESC_0, D3D11_TEX2D_SRV,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_HEAVY, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};

pub struct AtlasGlyph {
    pub srv: ID3D11ShaderResourceView,
    pub size_pt: [f32; 2],
    pub tex_per_pt: f32,
}

#[derive(Hash, PartialEq, Eq, Clone)]
struct GlyphKey {
    text: String,
    preset: u32,
    variant: u32,
    pt_bucket: u32,
}

pub struct FlyGlyphAtlas {
    d2d_ctx: ID2D1DeviceContext,
    white_brush: ID2D1SolidColorBrush,
    dwrite: IDWriteFactory,
    formats: HashMap<(String, u32), IDWriteTextFormat>,
    stage_tex: Option<ID3D11Texture2D>,
    stage_bmp: Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap1>,
    stage_size: (u32, u32),
    cache: HashMap<GlyphKey, AtlasGlyph>,
    lru: VecDeque<GlyphKey>,
}

impl FlyGlyphAtlas {
    pub fn new(d3d: &D3dContext) -> windows::core::Result<Self> {
        unsafe {
            let d2d_factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dxgi_dev: IDXGIDevice = d3d.device.cast()?;
            let d2d_dev = d2d_factory.CreateDevice(&dxgi_dev)?;
            let d2d_ctx = d2d_dev.CreateDeviceContext(
                windows::Win32::Graphics::Direct2D::D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
            )?;
            let rt: ID2D1RenderTarget = d2d_ctx.cast()?;
            let white_brush = rt.CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 1.0,
                },
                None,
            )?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

            Ok(Self {
                d2d_ctx,
                white_brush,
                dwrite,
                formats: HashMap::new(),
                stage_tex: None,
                stage_bmp: None,
                stage_size: (0, 0),
                cache: HashMap::new(),
                lru: VecDeque::new(),
            })
        }
    }

    pub fn trim_for_track_change(&mut self) {
        while self.lru.len() > 16 {
            if let Some(old) = self.lru.pop_front() {
                self.cache.remove(&old);
            }
        }
    }

    pub fn trim_idle(&mut self) {
        self.stage_bmp = None;
        self.stage_tex = None;
        self.stage_size = (0, 0);
        while self.lru.len() > 12 {
            if let Some(old) = self.lru.pop_front() {
                self.cache.remove(&old);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare_glyph(
        &mut self,
        d3d: &D3dContext,
        text: &str,
        between: &str,
        trailing: &str,
        preset: LyricsFontPreset,
        variant: u32,
        raster_pt: f32,
    ) {
        let _ = self.glyph(d3d, text, between, trailing, preset, variant, raster_pt);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn glyph(
        &mut self,
        d3d: &D3dContext,
        text: &str,
        between: &str,
        trailing: &str,
        preset: LyricsFontPreset,
        variant: u32,
        raster_pt: f32,
    ) -> Option<&AtlasGlyph> {
        let composed = compose_chunk_text(text, between, trailing);
        if composed.is_empty() {
            return None;
        }
        let key = GlyphKey {
            text: composed.clone(),
            preset: preset_index(preset),
            variant,
            pt_bucket: (raster_pt.round() as u32).clamp(24, 96),
        };
        if !self.cache.contains_key(&key) {
            let built = self.rasterize_glyph(d3d, &composed, preset, variant, raster_pt)?;
            if self.cache.len() >= 64 {
                if let Some(oldest) = self.lru.pop_front() {
                    self.cache.remove(&oldest);
                }
            }
            self.lru.push_back(key.clone());
            self.cache.insert(key.clone(), built);
        }
        self.cache.get(&key)
    }

    fn ensure_stage(
        &mut self,
        d3d: &D3dContext,
        need_w: u32,
        need_h: u32,
    ) -> Option<(
        ID3D11Texture2D,
        windows::Win32::Graphics::Direct2D::ID2D1Bitmap1,
    )> {
        if self.stage_size.0 >= need_w && self.stage_size.1 >= need_h {
            if let (Some(t), Some(b)) = (&self.stage_tex, &self.stage_bmp) {
                return Some((t.clone(), b.clone()));
            }
        }
        let w = need_w
            .max(self.stage_size.0)
            .next_power_of_two()
            .clamp(256, 2048);
        let h = need_h
            .max(self.stage_size.1)
            .next_power_of_two()
            .clamp(128, 512);
        unsafe {
            // Single-mip (MipLevels = 1) is REQUIRED by DXGI so IDXGISurface QueryInterface succeeds!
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
                CPUAccessFlags: 0,
                MiscFlags: 0,
            };
            let mut tex = None;
            d3d.device
                .CreateTexture2D(&desc, None, Some(&mut tex))
                .ok()?;
            let tex = tex?;
            let dxgi_surf: IDXGISurface = tex.cast().ok()?;
            let bp = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            let bmp = self
                .d2d_ctx
                .CreateBitmapFromDxgiSurface(&dxgi_surf, Some(&bp))
                .ok()?;
            self.stage_tex = Some(tex.clone());
            self.stage_bmp = Some(bmp.clone());
            self.stage_size = (w, h);
            Some((tex, bmp))
        }
    }

    fn rasterize_glyph(
        &mut self,
        d3d: &D3dContext,
        text: &str,
        preset: LyricsFontPreset,
        variant: u32,
        raster_pt: f32,
    ) -> Option<AtlasGlyph> {
        let pt = raster_pt.clamp(24.0, 96.0);
        let family = resolve_font_family(text, preset, variant);
        let px_size = (pt * 2.0).round() as u32; // crisp 2x supersampled glyphs
        let fmt_key = (family.to_string(), px_size);
        let fmt = if let Some(f) = self.formats.get(&fmt_key) {
            f.clone()
        } else {
            let weight = if matches!(
                preset,
                LyricsFontPreset::BorderWall | LyricsFontPreset::Phosphate
            ) {
                DWRITE_FONT_WEIGHT_HEAVY
            } else {
                DWRITE_FONT_WEIGHT_BOLD
            };
            let created = unsafe {
                let fam_h = HSTRING::from(family);
                let loc = HSTRING::from("en-US");
                let f = self
                    .dwrite
                    .CreateTextFormat(
                        &fam_h,
                        None,
                        weight,
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        pt * 2.0,
                        &loc,
                    )
                    .ok()?;
                let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                f
            };
            self.formats.insert(fmt_key, created.clone());
            created
        };

        unsafe {
            let wide: Vec<u16> = text.encode_utf16().collect();
            let layout = self
                .dwrite
                .CreateTextLayout(&wide, &fmt, 3600.0, 600.0)
                .ok()?;
            let mut metrics = Default::default();
            layout.GetMetrics(&mut metrics).ok()?;
            let overhang = layout.GetOverhangMetrics().unwrap_or_default();

            let extra_w = overhang.left.max(0.0) + overhang.right.max(0.0);
            let extra_h = overhang.top.max(0.0) + overhang.bottom.max(0.0);
            let pad_px = 40u32;
            let tex_w = ((metrics.widthIncludingTrailingWhitespace.max(metrics.width) + extra_w)
                .ceil() as u32
                + pad_px * 2)
                .clamp(64, 2048);
            let tex_h = ((metrics.height + extra_h).ceil() as u32 + pad_px * 2).clamp(48, 512);

            let (stage_tex, target_bmp) = self.ensure_stage(d3d, tex_w, tex_h)?;

            let mip_desc = D3D11_TEXTURE2D_DESC {
                Width: tex_w,
                Height: tex_h,
                MipLevels: 0,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
            };
            let mut mip_tex = None;
            d3d.device
                .CreateTexture2D(&mip_desc, None, Some(&mut mip_tex))
                .ok()?;
            let mip_tex = mip_tex?;

            // Ensure D3D11 doesn't still hold the swapchain RTV bound while D2D renders to stage_tex
            d3d.ctx.OMSetRenderTargets(None, None);
            self.d2d_ctx.SetTarget(&target_bmp);
            self.d2d_ctx.BeginDraw();
            self.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
            self.d2d_ctx.DrawTextLayout(
                D2D_POINT_2F {
                    x: (tex_w as f32 - 3600.0) * 0.5,
                    y: (tex_h as f32 - 600.0) * 0.5,
                },
                &layout,
                &self.white_brush,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
            let end_res = self.d2d_ctx.EndDraw(None, None);
            self.d2d_ctx.SetTarget(None);
            if end_res.is_err() {
                return None;
            }

            let src_box = D3D11_BOX {
                left: 0,
                top: 0,
                front: 0,
                right: tex_w,
                bottom: tex_h,
                back: 1,
            };
            d3d.ctx
                .CopySubresourceRegion(&mip_tex, 0, 0, 0, 0, &stage_tex, 0, Some(&src_box));

            let srv_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2D: D3D11_TEX2D_SRV {
                        MostDetailedMip: 0,
                        MipLevels: u32::MAX,
                    },
                },
            };
            let mut srv = None;
            d3d.device
                .CreateShaderResourceView(&mip_tex, Some(&srv_desc), Some(&mut srv))
                .ok()?;
            let srv = srv?;
            d3d.ctx.GenerateMips(&srv);

            Some(AtlasGlyph {
                srv,
                size_pt: [tex_w as f32 * 0.5, tex_h as f32 * 0.5],
                tex_per_pt: 2.0,
            })
        }
    }
}

fn compose_chunk_text(text: &str, between: &str, trailing: &str) -> String {
    let mut s = text.trim().to_string();
    if !between.is_empty() {
        if let Some((a, b)) = s.split_once(' ') {
            s = format!("{a} {between} {b}");
        }
    }
    if !trailing.is_empty() {
        if !s.is_empty() {
            s.push(' ');
        }
        s.push_str(trailing);
    }
    s
}

fn has_non_latin(text: &str) -> bool {
    text.chars()
        .any(|c| ('\u{0B80}'..='\u{0BFF}').contains(&c) || c as u32 > 0x2FFF)
}

fn resolve_font_family(text: &str, preset: LyricsFontPreset, variant: u32) -> &'static str {
    if has_non_latin(text) {
        // Native Windows Tamil / Unicode font fallback
        return "Latha";
    }
    match preset {
        LyricsFontPreset::RandomMix => {
            let pool = [
                EMBEDDED_FONTS[0].family,
                EMBEDDED_FONTS[1].family,
                EMBEDDED_FONTS[2].family,
                EMBEDDED_FONTS[3].family,
                EMBEDDED_FONTS[4].family,
                EMBEDDED_FONTS[5].family,
                EMBEDDED_FONTS[6].family,
                "Georgia",
                "Segoe Script",
                "Segoe UI Variable Display",
            ];
            pool[(variant as usize) % pool.len()]
        }
        LyricsFontPreset::Amsterdam => EMBEDDED_FONTS[0].family,
        LyricsFontPreset::BeautifulPeople => EMBEDDED_FONTS[1].family,
        LyricsFontPreset::BeautyMountains => EMBEDDED_FONTS[2].family,
        LyricsFontPreset::BiteChocolate => EMBEDDED_FONTS[3].family,
        LyricsFontPreset::BlackberryJam => EMBEDDED_FONTS[4].family,
        LyricsFontPreset::BorderWall => EMBEDDED_FONTS[5].family,
        LyricsFontPreset::DontClickMe => EMBEDDED_FONTS[6].family,
        LyricsFontPreset::SignPainter => "Segoe Script",
        LyricsFontPreset::SnellRoundhand => "Gabriola",
        LyricsFontPreset::Zapfino => "Segoe Script",
        LyricsFontPreset::DidotBold => "Georgia",
        LyricsFontPreset::MarkerFelt => "Comic Sans MS",
        LyricsFontPreset::Phosphate => "Impact",
        LyricsFontPreset::SystemRounded => "Segoe UI Variable Display",
    }
}

fn preset_index(p: LyricsFontPreset) -> u32 {
    match p {
        LyricsFontPreset::RandomMix => 0,
        LyricsFontPreset::Amsterdam => 1,
        LyricsFontPreset::BeautifulPeople => 2,
        LyricsFontPreset::BeautyMountains => 3,
        LyricsFontPreset::BiteChocolate => 4,
        LyricsFontPreset::BlackberryJam => 5,
        LyricsFontPreset::BorderWall => 6,
        LyricsFontPreset::DontClickMe => 7,
        LyricsFontPreset::SignPainter => 8,
        LyricsFontPreset::SnellRoundhand => 9,
        LyricsFontPreset::Zapfino => 10,
        LyricsFontPreset::DidotBold => 11,
        LyricsFontPreset::MarkerFelt => 12,
        LyricsFontPreset::Phosphate => 13,
        LyricsFontPreset::SystemRounded => 14,
    }
}

#[allow(dead_code)]
fn _unused_markers(_: D2D_RECT_F, _: D2D_SIZE_F) {}
