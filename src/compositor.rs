use crate::config::NotchScale;
use crate::icons::IconBuffer;
use crate::sport::SportLogoAsset;
use crate::theme::Rgba;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::{implement, Interface, GUID, HSTRING, PCWSTR};
use windows::Foundation::Numerics::{Matrix3x2, Vector2};
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl,
};
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionBorderMode, CompositionBrush, CompositionEffectBrush,
    CompositionEffectSourceParameter, CompositionGeometricClip, CompositionRoundedRectangleGeometry,
    Compositor, ContainerVisual, SpriteVisual,
};
use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT,
    D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Bitmap1, ID2D1BitmapBrush, ID2D1Device,
    ID2D1DeviceContext, ID2D1Factory, ID2D1Factory1, ID2D1RenderTarget, ID2D1SolidColorBrush,
    ID2D1StrokeStyle, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_BRUSH_PROPERTIES,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES, D2D1_BITMAP_PROPERTIES1,
    D2D1_CAP_STYLE_ROUND, D2D1_DEBUG_LEVEL_NONE, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
    D2D1_DRAW_TEXT_OPTIONS_NO_SNAP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_OPTIONS,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
    D2D1_LINE_JOIN_ROUND, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1_UNIT_MODE_DIPS,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_11_0,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteInlineObject, IDWriteTextFormat, IDWriteTextLayout,
    IDWriteTextLayout1, IDWriteTypography, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_FEATURE,
    DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_PIXEL_GEOMETRY_FLAT,
    DWRITE_READING_DIRECTION_LEFT_TO_RIGHT, DWRITE_READING_DIRECTION_RIGHT_TO_LEFT,
    DWRITE_RENDERING_MODE_NATURAL, DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC, DWRITE_TEXT_ALIGNMENT,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1,
    DXGI_CREATE_FACTORY_FLAGS, DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::System::WinRT::Composition::{
    ICompositorDesktopInterop, ICompositorInterop,
};
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl, GRAPHICS_EFFECT_PROPERTY_MAPPING,
    GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT,
};
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
};

// Direct2D GaussianBlur CLSID {1feb6d69-2fe6-4ac9-8c58-1d7f93e7a6a5}
const CLSID_D2D1_GAUSSIAN_BLUR: GUID = GUID::from_u128(0x1feb6d69_2fe6_4ac9_8c58_1d7f93e7a6a5);

/// Minimal pure-Rust WinRT COM GaussianBlurEffect for native Windows.UI.Composition HostBackdropBlur!
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct CompositionGaussianBlurEffect {
    name: RefCell<HSTRING>,
    blur_sigma: f32,
    source: IGraphicsEffectSource,
}

impl IGraphicsEffectSource_Impl for CompositionGaussianBlurEffect_Impl {}

impl IGraphicsEffect_Impl for CompositionGaussianBlurEffect_Impl {
    fn Name(&self) -> windows::core::Result<HSTRING> {
        Ok(self.name.borrow().clone())
    }
    fn SetName(&self, name: &HSTRING) -> windows::core::Result<()> {
        *self.name.borrow_mut() = name.clone();
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for CompositionGaussianBlurEffect_Impl {
    fn GetEffectId(&self) -> windows::core::Result<GUID> {
        Ok(CLSID_D2D1_GAUSSIAN_BLUR)
    }

    fn GetNamedPropertyMapping(
        &self,
        name: &PCWSTR,
        index: *mut u32,
        mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> windows::core::Result<()> {
        let s = unsafe { name.to_string().unwrap_or_default() };
        unsafe {
            match s.as_str() {
                "BlurAmount" => {
                    *index = 0;
                    *mapping = GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT;
                    Ok(())
                }
                "Optimization" => {
                    *index = 1;
                    *mapping = GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT;
                    Ok(())
                }
                "BorderMode" => {
                    *index = 2;
                    *mapping = GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT;
                    Ok(())
                }
                _ => Err(windows::core::Error::from(
                    windows::Win32::Foundation::E_INVALIDARG,
                )),
            }
        }
    }

    fn GetPropertyCount(&self) -> windows::core::Result<u32> {
        Ok(3)
    }

    fn GetProperty(&self, index: u32) -> windows::core::Result<IPropertyValue> {
        match index {
            0 => PropertyValue::CreateSingle(self.blur_sigma)?.cast(),
            1 => PropertyValue::CreateUInt32(1)?.cast(),
            2 => PropertyValue::CreateUInt32(1)?.cast(),
            _ => Err(windows::core::Error::from(
                windows::Win32::Foundation::E_INVALIDARG,
            )),
        }
    }

    fn GetSource(&self, index: u32) -> windows::core::Result<IGraphicsEffectSource> {
        if index == 0 {
            Ok(self.source.clone())
        } else {
            Err(windows::core::Error::from(
                windows::Win32::Foundation::E_INVALIDARG,
            ))
        }
    }

    fn GetSourceCount(&self) -> windows::core::Result<u32> {
        Ok(1)
    }
}

/// Editorial High-DPI Optical Font Hierarchy (Integer DIP sizes, >=10.5px floor, Regular 400 -> Bold 700).
#[allow(dead_code)]
pub struct FontSet {
    pub ui_10: IDWriteTextFormat,       // Micro headers / uppercase badges (Medium 500)
    pub ui_11_reg: IDWriteTextFormat,   // Secondary body / artist / inactive metadata (Regular 400!)
    pub ui_11: IDWriteTextFormat,       // Primary labels / chips / controls (Medium 500)
    pub ui_12_reg: IDWriteTextFormat,   // Clean body copy / subtitles (Regular 400!)
    pub ui_12: IDWriteTextFormat,       // Card titles / emphasized text (SemiBold 600)
    pub ui_13_semi: IDWriteTextFormat,  // Section & pill titles (SemiBold 600)
    pub ui_14_bold: IDWriteTextFormat,  // Media / Sport hero headline (Display SemiBold 600)
    pub mono_10: IDWriteTextFormat,     // Micro tabular numerals (Medium 500)
    pub mono_11_semi: IDWriteTextFormat,// Compact tabular counters (SemiBold 600)
    pub mono_12_semi: IDWriteTextFormat,// Idle clock & scores (SemiBold 600)
    pub mono_22_bold: IDWriteTextFormat,// Big focus timer & live score (Display SemiBold 600)
    pub ellipsis_ui_10: Option<IDWriteInlineObject>,
    pub ellipsis_ui_11: Option<IDWriteInlineObject>,
    pub ellipsis_ui_12: Option<IDWriteInlineObject>,
    pub ellipsis_ui_13: Option<IDWriteInlineObject>,
    pub ellipsis_ui_14: Option<IDWriteInlineObject>,
    pub ellipsis_mono_10: Option<IDWriteInlineObject>,
}

impl FontSet {
    fn create_fmt(
        dwrite: &IDWriteFactory,
        family: &str,
        weight: DWRITE_FONT_WEIGHT,
        size: f32,
        align: DWRITE_TEXT_ALIGNMENT,
        wrap: bool,
    ) -> windows::core::Result<IDWriteTextFormat> {
        let fam_h = HSTRING::from(family);
        let loc_h = HSTRING::from("en-US");
        unsafe {
            let fmt = dwrite.CreateTextFormat(
                &fam_h,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                &loc_h,
            )?;
            let _ = fmt.SetTextAlignment(align);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            });
            Ok(fmt)
        }
    }

    /// Integer-snapped optical sizes per scale tier (eliminates blurry 9.4px fractional glyphs at 96 DPI!).
    fn build(dwrite: &IDWriteFactory, tier: u8) -> windows::core::Result<Self> {
        let ui_small = "Segoe UI Variable Small";
        let ui_text = "Segoe UI Variable Text";
        let ui_disp = "Segoe UI Variable Display";

        // (s10, s11, s12, s13, s14, s22) — strictly clean pixel sizes!
        let (s10, s11, s12, s13, s14, s22) = match tier {
            0 => (10.5_f32, 11.0_f32, 12.0_f32, 13.0_f32, 14.0_f32, 21.0_f32), // Compact
            1 => (11.0_f32, 12.0_f32, 13.0_f32, 14.0_f32, 15.0_f32, 24.0_f32), // Standard
            _ => (12.0_f32, 13.0_f32, 14.0_f32, 15.0_f32, 17.0_f32, 27.0_f32), // Spacious
        };

        let ui_10 = Self::create_fmt(dwrite, ui_small, DWRITE_FONT_WEIGHT_SEMI_BOLD, s10, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let ui_11_reg = Self::create_fmt(dwrite, ui_text, DWRITE_FONT_WEIGHT_NORMAL, s11, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let ui_11 = Self::create_fmt(dwrite, ui_text, DWRITE_FONT_WEIGHT_MEDIUM, s11, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let ui_12_reg = Self::create_fmt(dwrite, ui_text, DWRITE_FONT_WEIGHT_NORMAL, s12, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let ui_12 = Self::create_fmt(dwrite, ui_text, DWRITE_FONT_WEIGHT_SEMI_BOLD, s12, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let ui_13_semi = Self::create_fmt(dwrite, ui_text, DWRITE_FONT_WEIGHT_SEMI_BOLD, s13, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let ui_14_bold = Self::create_fmt(dwrite, ui_disp, DWRITE_FONT_WEIGHT_SEMI_BOLD, s14, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;

        let mono_10 = Self::create_fmt(dwrite, ui_small, DWRITE_FONT_WEIGHT_MEDIUM, s10, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let mono_11_semi = Self::create_fmt(dwrite, ui_text, DWRITE_FONT_WEIGHT_SEMI_BOLD, s11, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let mono_12_semi = Self::create_fmt(dwrite, ui_text, DWRITE_FONT_WEIGHT_SEMI_BOLD, s12, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let mono_22_bold = Self::create_fmt(dwrite, ui_disp, DWRITE_FONT_WEIGHT_BOLD, s22, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;

        let ellipsis_ui_10 = unsafe { dwrite.CreateEllipsisTrimmingSign(&ui_10).ok() };
        let ellipsis_ui_11 = unsafe { dwrite.CreateEllipsisTrimmingSign(&ui_11).ok() };
        let ellipsis_ui_12 = unsafe { dwrite.CreateEllipsisTrimmingSign(&ui_12).ok() };
        let ellipsis_ui_13 = unsafe { dwrite.CreateEllipsisTrimmingSign(&ui_13_semi).ok() };
        let ellipsis_ui_14 = unsafe { dwrite.CreateEllipsisTrimmingSign(&ui_14_bold).ok() };
        let ellipsis_mono_10 = unsafe { dwrite.CreateEllipsisTrimmingSign(&mono_10).ok() };

        Ok(Self {
            ui_10,
            ui_11_reg,
            ui_11,
            ui_12_reg,
            ui_12,
            ui_13_semi,
            ui_14_bold,
            mono_10,
            mono_11_semi,
            mono_12_semi,
            mono_22_bold,
            ellipsis_ui_10,
            ellipsis_ui_11,
            ellipsis_ui_12,
            ellipsis_ui_13,
            ellipsis_ui_14,
            ellipsis_mono_10,
        })
    }
}

pub struct FontAtlas {
    pub compact: FontSet,
    pub standard: FontSet,
    pub spacious: FontSet,
    pub tabular_typo: Option<IDWriteTypography>,
}

impl FontAtlas {
    fn new(dwrite: &IDWriteFactory) -> windows::core::Result<Self> {
        let compact = FontSet::build(dwrite, 0)?;
        let standard = FontSet::build(dwrite, 1)?;
        let spacious = FontSet::build(dwrite, 2)?;

        let tabular_typo = unsafe {
            dwrite.CreateTypography().ok().and_then(|t| {
                t.AddFontFeature(DWRITE_FONT_FEATURE {
                    nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                    parameter: 1,
                })
                .ok()?;
                Some(t)
            })
        };

        Ok(Self {
            compact,
            standard,
            spacious,
            tabular_typo,
        })
    }

    pub fn for_scale(&self, scale: NotchScale) -> &FontSet {
        match scale {
            NotchScale::Compact => &self.compact,
            NotchScale::Standard => &self.standard,
            NotchScale::Wide => &self.spacious,
        }
    }
}

pub struct GpuSportLogo {
    pub hero: ID2D1Bitmap,
    pub mini: ID2D1Bitmap,
    pub avg_lum: u8,
}

struct GpuBackend {
    _d3d_device: ID3D11Device,
    d2d_factory: ID2D1Factory1,
    _d2d_device: ID2D1Device,
    d2d_ctx: ID2D1DeviceContext,
    swap_chain: IDXGISwapChain1,
    _target_bitmap: ID2D1Bitmap1,
    brush: ID2D1SolidColorBrush,
    round_stroke: Option<ID2D1StrokeStyle>,
    dwrite: IDWriteFactory,
    fonts: FontAtlas,

    // Windows.UI.Composition tree (real GPU Liquid Glass blur + rounded clip)
    _target: DesktopWindowTarget,
    _root: ContainerVisual,
    glass_visual: SpriteVisual,
    glass_clip_geom: CompositionRoundedRectangleGeometry,
    _glass_clip: CompositionGeometricClip,
    glass_blur_ready: bool,
    glass_backdrop_ready: bool,
    driver_label: &'static str,
    _ui_visual: SpriteVisual,

    // Dual-mip zero-PushLayer album art (`ID2D1BitmapBrush`)
    art_brush: Option<ID2D1BitmapBrush>,
    art_size_px: (u32, u32),
    art_mini_brush: Option<ID2D1BitmapBrush>,
    art_mini_size_px: (u32, u32),
    art_version: u64,

    // Dual-mip club crests (128x128 hero + 24x24 mini + luminance), up to 112 crests cleanly!
    logo_bitmaps: HashMap<String, GpuSportLogo>,
    logos_version: u64,

    app_icon_bitmaps: HashMap<String, ID2D1Bitmap>,
    app_icons_version: u64,
    media_source_icon_key: String,
    media_source_icon_bmp: Option<ID2D1Bitmap>,

    _width_px: u32,
    _height_px: u32,
    dpi: f32,
}

pub struct GpuCompositor {
    hwnd: HWND,
    _dq_controller: Option<DispatcherQueueController>,
    compositor: Option<Compositor>,
    backend: Option<GpuBackend>,
    canvas_w_dip: f32,
    canvas_h_dip: f32,
    dpi: f32,
}

impl GpuCompositor {
    pub fn new(hwnd: HWND, canvas_w_dip: f32, canvas_h_dip: f32, dpi: f32) -> windows::core::Result<Self> {
        let dq_opts = DispatcherQueueOptions {
            dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        };
        let dq = unsafe { CreateDispatcherQueueController(dq_opts).ok() };
        let comp = Compositor::new().ok();

        let mut s = Self {
            hwnd,
            _dq_controller: dq,
            compositor: comp,
            backend: None,
            canvas_w_dip,
            canvas_h_dip,
            dpi,
        };
        s.ensure_gpu()?;
        Ok(s)
    }

    pub fn blur_status(&self) -> (bool, bool, &'static str) {
        self.backend
            .as_ref()
            .map(|b| (b.glass_blur_ready, b.glass_backdrop_ready, b.driver_label))
            .unwrap_or((false, false, "NONE"))
    }

    pub fn suspend_gpu(&mut self) {
        self.backend = None;
    }

    pub fn ensure_gpu(&mut self) -> windows::core::Result<()> {
        if self.backend.is_some() {
            return Ok(());
        }
        let scale = (self.dpi / 96.0).max(1.0);
        let width_px = ((self.canvas_w_dip * scale).round() as u32).max(64);
        let height_px = ((self.canvas_h_dip * scale).round() as u32).max(32);

        let compositor = match &self.compositor {
            Some(c) => c.clone(),
            None => {
                let c = Compositor::new()?;
                self.compositor = Some(c.clone());
                c
            }
        };

        unsafe {
            let feature_levels = [D3D_FEATURE_LEVEL_11_0];
            let mut d3d_dev: Option<ID3D11Device> = None;
            let mut driver_label: &'static str = "WARP";
            let warp_res = D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d_dev),
                None,
                None,
            );
            if warp_res.is_err() || d3d_dev.is_none() {
                driver_label = "HARDWARE";
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_HARDWARE,
                    None,
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    Some(&feature_levels),
                    D3D11_SDK_VERSION,
                    Some(&mut d3d_dev),
                    None,
                    None,
                )?;
            }
            let d3d_device = d3d_dev.unwrap();
            let dxgi_device: IDXGIDevice = d3d_device.cast()?;

            let d2d_opts = D2D1_FACTORY_OPTIONS {
                debugLevel: D2D1_DEBUG_LEVEL_NONE,
            };
            let d2d_factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, Some(&d2d_opts))?;
            let d2d_device = d2d_factory.CreateDevice(&dxgi_device)?;
            let d2d_ctx = d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            d2d_ctx.SetDpi(self.dpi, self.dpi);
            d2d_ctx.SetUnitMode(D2D1_UNIT_MODE_DIPS);

            let dxgi_factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
            let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width_px,
                Height: height_px,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: BOOL(0),
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };
            let swap_chain = dxgi_factory.CreateSwapChainForComposition(&d3d_device, &sc_desc, None)?;
            let surface: IDXGISurface = swap_chain.GetBuffer(0)?;
            let bmp_props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: self.dpi,
                dpiY: self.dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let target_bitmap = d2d_ctx.CreateBitmapFromDxgiSurface(&surface, Some(&bmp_props))?;
            d2d_ctx.SetTarget(&target_bitmap);

            let brush = d2d_ctx.CreateSolidColorBrush(&Rgba::new(1.0, 1.0, 1.0, 1.0).to_d2d(), None)?;
            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                ..Default::default()
            };
            let round_stroke =
                ID2D1Factory::CreateStrokeStyle(&d2d_factory, &stroke_props, None).ok();

            // DirectWrite Razor-Sharp QD-OLED Calibration:
            // At 96–120 DPI (e.g. 1440p @ 100%), DWRITE_RENDERING_MODE_NATURAL snaps horizontal stems cleanly
            // onto physical pixel rows (eliminating the 2px vertical blur from NATURAL_SYMMETRIC!),
            // while gamma=2.05 + enhancedContrast=0.42 delivers crisp white-on-black strokes with ZERO halation!
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            d2d_ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let render_mode = if self.dpi >= 144.0 {
                DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC
            } else {
                DWRITE_RENDERING_MODE_NATURAL
            };
            if let Ok(params) = dwrite.CreateCustomRenderingParams(
                2.05,
                0.42,
                0.0,
                DWRITE_PIXEL_GEOMETRY_FLAT,
                render_mode,
            ) {
                d2d_ctx.SetTextRenderingParams(&params);
            }
            let fonts = FontAtlas::new(&dwrite)?;

            let desktop_interop: ICompositorDesktopInterop = compositor.cast()?;
            let target = desktop_interop.CreateDesktopWindowTarget(self.hwnd, true)?;

            let root = compositor.CreateContainerVisual()?;
            root.SetSize(Vector2 {
                X: width_px as f32,
                Y: height_px as f32,
            })?;
            target.SetRoot(&root)?;

            let glass_visual = compositor.CreateSpriteVisual()?;
            glass_visual.SetSize(Vector2 {
                X: width_px as f32,
                Y: height_px as f32,
            })?;
            glass_visual.SetBorderMode(CompositionBorderMode::Soft)?;
            let glass_clip_geom = compositor.CreateRoundedRectangleGeometry()?;
            let glass_clip = compositor.CreateGeometricClipWithGeometry(&glass_clip_geom)?;
            glass_visual.SetClip(&glass_clip)?;

            let mut glass_blur_ready = false;
            let mut glass_backdrop_ready = false;
            if let Ok(backdrop_brush) = compositor.CreateHostBackdropBrush() {
                glass_backdrop_ready = true;
                if let Ok(blur_brush) = Self::build_gpu_blur_brush(
                    &compositor,
                    &backdrop_brush.cast::<CompositionBrush>()?,
                    26.0,
                ) {
                    let _ = glass_visual.SetBrush(&blur_brush);
                    glass_blur_ready = true;
                } else {
                    let _ = glass_visual.SetBrush(&backdrop_brush);
                }
            }
            glass_visual.SetOpacity(0.0)?;
            root.Children()?.InsertAtBottom(&glass_visual)?;

            let comp_interop: ICompositorInterop = compositor.cast()?;
            let comp_surface = comp_interop.CreateCompositionSurfaceForSwapChain(&swap_chain)?;
            let surface_brush = compositor.CreateSurfaceBrushWithSurface(&comp_surface)?;
            let ui_visual = compositor.CreateSpriteVisual()?;
            ui_visual.SetSize(Vector2 {
                X: width_px as f32,
                Y: height_px as f32,
            })?;
            ui_visual.SetBrush(&surface_brush)?;
            root.Children()?.InsertAtTop(&ui_visual)?;

            self.backend = Some(GpuBackend {
                _d3d_device: d3d_device,
                d2d_factory,
                _d2d_device: d2d_device,
                d2d_ctx,
                swap_chain,
                _target_bitmap: target_bitmap,
                brush,
                round_stroke,
                dwrite,
                fonts,
                _target: target,
                _root: root,
                glass_visual,
                glass_clip_geom,
                _glass_clip: glass_clip,
                glass_blur_ready,
                glass_backdrop_ready,
                driver_label,
                _ui_visual: ui_visual,
                art_brush: None,
                art_size_px: (0, 0),
                art_mini_brush: None,
                art_mini_size_px: (0, 0),
                art_version: 0,
                logo_bitmaps: HashMap::new(),
                logos_version: 0,
                app_icon_bitmaps: HashMap::new(),
                app_icons_version: 0,
                media_source_icon_key: String::new(),
                media_source_icon_bmp: None,
                _width_px: width_px,
                _height_px: height_px,
                dpi: self.dpi,
            });
        }
        Ok(())
    }

    fn build_gpu_blur_brush(
        compositor: &Compositor,
        backdrop: &CompositionBrush,
        sigma: f32,
    ) -> windows::core::Result<CompositionEffectBrush> {
        let param = CompositionEffectSourceParameter::Create(&HSTRING::from("backdrop"))?;
        let source_iface: IGraphicsEffectSource = param.cast()?;
        let effect: IGraphicsEffect = CompositionGaussianBlurEffect {
            name: RefCell::new(HSTRING::from("OnyxLiquidGlassBlur")),
            blur_sigma: sigma,
            source: source_iface,
        }
        .into();
        let factory = compositor.CreateEffectFactory(&effect)?;
        let brush = factory.CreateBrush()?;
        brush.SetSourceParameter(&HSTRING::from("backdrop"), backdrop)?;
        Ok(brush)
    }

    pub fn update_dpi(&mut self, dpi: f32) {
        if (self.dpi - dpi).abs() > 0.5 {
            self.dpi = dpi;
            if self.backend.is_some() {
                self.backend = None;
                let _ = self.ensure_gpu();
            }
        }
    }

    pub fn update_glass_backdrop(
        &mut self,
        enabled: bool,
        x_dip: f32,
        y_dip: f32,
        w_dip: f32,
        h_dip: f32,
        radius_dip: f32,
    ) {
        let Some(ref b) = self.backend else { return };
        let scale = (b.dpi / 96.0).max(1.0);
        if enabled && w_dip > 4.0 && h_dip > 4.0 {
            let inset = 0.5_f32;
            let _ = b.glass_clip_geom.SetOffset(Vector2 {
                X: (x_dip + inset) * scale,
                Y: (y_dip + inset) * scale,
            });
            let _ = b.glass_clip_geom.SetSize(Vector2 {
                X: (w_dip - inset * 2.0).max(1.0) * scale,
                Y: (h_dip - inset * 2.0).max(1.0) * scale,
            });
            let _ = b.glass_clip_geom.SetCornerRadius(Vector2 {
                X: (radius_dip - inset).max(1.0) * scale,
                Y: (radius_dip - inset).max(1.0) * scale,
            });
            let _ = b.glass_visual.SetOpacity(1.0);
        } else {
            let _ = b.glass_visual.SetOpacity(0.0);
        }
    }

    fn upload_bitmap(ctx: &ID2D1DeviceContext, buf: &IconBuffer) -> Option<(ID2D1Bitmap, u32, u32)> {
        let (w, h, bytes) = buf.as_ref();
        if *w == 0 || *h == 0 || bytes.len() < (*w * *h * 4) as usize {
            return None;
        }
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        unsafe {
            ID2D1RenderTarget::CreateBitmap(
                ctx,
                D2D_SIZE_U { width: *w, height: *h },
                Some(bytes.as_ptr() as *const _),
                *w * 4,
                &props,
            )
            .ok()
            .map(|b| (b, *w, *h))
        }
    }

    fn make_bitmap_brush(ctx: &ID2D1DeviceContext, bmp: &ID2D1Bitmap) -> Option<ID2D1BitmapBrush> {
        let props = D2D1_BITMAP_BRUSH_PROPERTIES {
            extendModeX: D2D1_EXTEND_MODE_CLAMP,
            extendModeY: D2D1_EXTEND_MODE_CLAMP,
            interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
        };
        unsafe { ID2D1RenderTarget::CreateBitmapBrush(ctx, Some(bmp), Some(&props), None).ok() }
    }

    /// Upload BOTH hero and WIC-Fant mini album art as `ID2D1BitmapBrush` (zero per-frame PushLayer!).
    pub fn sync_album_art(
        &mut self,
        art_version: u64,
        art_bgra: Option<&IconBuffer>,
        art_mini_bgra: Option<&IconBuffer>,
    ) {
        let Some(ref mut b) = self.backend else { return };
        if b.art_version == art_version {
            return;
        }
        b.art_version = art_version;
        b.art_brush = None;
        b.art_size_px = (0, 0);
        b.art_mini_brush = None;
        b.art_mini_size_px = (0, 0);

        if let Some(buf) = art_bgra {
            if let Some((bmp, w, h)) = Self::upload_bitmap(&b.d2d_ctx, buf) {
                b.art_brush = Self::make_bitmap_brush(&b.d2d_ctx, &bmp);
                b.art_size_px = (w, h);
            }
        }
        if let Some(mini_buf) = art_mini_bgra {
            if let Some((bmp, w, h)) = Self::upload_bitmap(&b.d2d_ctx, mini_buf) {
                b.art_mini_brush = Self::make_bitmap_brush(&b.d2d_ctx, &bmp);
                b.art_mini_size_px = (w, h);
            }
        }
    }

    /// Sync the active media player's directly extracted 48x48 exe icon (always ready even when collapsed!).
    pub fn sync_media_source_icon(&mut self, key: &str, icon: Option<&IconBuffer>) {
        let Some(ref mut b) = self.backend else { return };
        if b.media_source_icon_key == key && (icon.is_none() || b.media_source_icon_bmp.is_some()) {
            return;
        }
        b.media_source_icon_key = key.to_string();
        b.media_source_icon_bmp = icon
            .and_then(|buf| Self::upload_bitmap(&b.d2d_ctx, buf))
            .map(|(bmp, _, _)| bmp);
    }

    /// Upload dual-mip (128x128 hero + 24x24 mini) dark-calibrated club crests cleanly (fixes 56-cap bug!).
    pub fn sync_sport_logos(
        &mut self,
        logos_version: u64,
        logos: &HashMap<String, SportLogoAsset>,
    ) {
        let Some(ref mut b) = self.backend else { return };
        if b.logos_version == logos_version {
            return;
        }
        b.logos_version = logos_version;

        // Evict entries removed from worker map if over cap
        if b.logo_bitmaps.len() > 112 {
            b.logo_bitmaps.retain(|k, _| logos.contains_key(k));
        }

        for (id, asset) in logos {
            if b.logo_bitmaps.contains_key(id) {
                continue;
            }
            if b.logo_bitmaps.len() >= 128 {
                break;
            }
            if let (Some((hero, _, _)), Some((mini, _, _))) = (
                Self::upload_bitmap(&b.d2d_ctx, &asset.hero),
                Self::upload_bitmap(&b.d2d_ctx, &asset.mini),
            ) {
                b.logo_bitmaps.insert(
                    id.clone(),
                    GpuSportLogo {
                        hero,
                        mini,
                        avg_lum: asset.avg_lum,
                    },
                );
            }
        }
    }

    /// Upload extracted native Windows app & shell icons to GPU bitmaps only when `icons_version` advances.
    pub fn sync_app_icons(
        &mut self,
        icons_version: u64,
        icons: &HashMap<String, IconBuffer>,
    ) {
        let Some(ref mut b) = self.backend else { return };
        if b.app_icons_version == icons_version {
            return;
        }
        b.app_icons_version = icons_version;
        if b.app_icon_bitmaps.len() > 96 {
            b.app_icon_bitmaps.retain(|k, _| icons.contains_key(k));
        }
        for (key, buf) in icons {
            if b.app_icon_bitmaps.contains_key(key) {
                continue;
            }
            if b.app_icon_bitmaps.len() >= 112 {
                break;
            }
            if let Some((bmp, _, _)) = Self::upload_bitmap(&b.d2d_ctx, buf) {
                b.app_icon_bitmaps.insert(key.clone(), bmp);
            }
        }
    }

    pub fn draw_frame<F>(&mut self, is_morphing: bool, f: F) -> bool
    where
        F: FnOnce(&mut DrawCanvas<'_>),
    {
        if self.backend.is_none() {
            if self.ensure_gpu().is_err() {
                return false;
            }
        }
        let Some(ref mut b) = self.backend else {
            return false;
        };

        unsafe {
            b.d2d_ctx.BeginDraw();
            b.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));

            let mut canvas = DrawCanvas {
                factory: &b.d2d_factory,
                ctx: &b.d2d_ctx,
                brush: &b.brush,
                round_stroke: b.round_stroke.as_ref(),
                dwrite: &b.dwrite,
                fonts: &b.fonts,
                art_brush: b.art_brush.as_ref(),
                art_size_px: b.art_size_px,
                art_mini_brush: b.art_mini_brush.as_ref(),
                art_mini_size_px: b.art_mini_size_px,
                logo_bitmaps: &b.logo_bitmaps,
                app_icon_bitmaps: &b.app_icon_bitmaps,
                media_source_icon_key: &b.media_source_icon_key,
                media_source_icon_bmp: b.media_source_icon_bmp.as_ref(),
                dpi_scale: (b.dpi / 96.0).max(1.0),
                is_morphing,
            };
            f(&mut canvas);

            let end_res = b.d2d_ctx.EndDraw(None, None);
            let present_res = b.swap_chain.Present(0, DXGI_PRESENT(0));
            if end_res.is_err() || present_res.is_err() {
                self.backend = None;
                return false;
            }
        }
        true
    }
}

/// High-DPI pixel-snapped Direct2D + DirectWrite drawing canvas passed to `ui.rs`.
pub struct DrawCanvas<'a> {
    pub factory: &'a ID2D1Factory1,
    pub ctx: &'a ID2D1DeviceContext,
    pub brush: &'a ID2D1SolidColorBrush,
    pub round_stroke: Option<&'a ID2D1StrokeStyle>,
    pub dwrite: &'a IDWriteFactory,
    pub fonts: &'a FontAtlas,
    pub art_brush: Option<&'a ID2D1BitmapBrush>,
    pub art_size_px: (u32, u32),
    pub art_mini_brush: Option<&'a ID2D1BitmapBrush>,
    pub art_mini_size_px: (u32, u32),
    pub logo_bitmaps: &'a HashMap<String, GpuSportLogo>,
    pub app_icon_bitmaps: &'a HashMap<String, ID2D1Bitmap>,
    pub media_source_icon_key: &'a str,
    pub media_source_icon_bmp: Option<&'a ID2D1Bitmap>,
    pub dpi_scale: f32,
    pub is_morphing: bool,
}

impl<'a> DrawCanvas<'a> {
    #[inline]
    fn snap_px(&self, v: f32) -> f32 {
        if self.is_morphing {
            v
        } else {
            (v * self.dpi_scale).round() / self.dpi_scale
        }
    }

    #[inline]
    fn snap_half_px(&self, v: f32) -> f32 {
        if self.is_morphing {
            v
        } else {
            ((v * self.dpi_scale).floor() + 0.5) / self.dpi_scale
        }
    }

    pub fn fill_rr(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Rgba) {
        if color.a <= 0.001 || w <= 0.0 || h <= 0.0 {
            return;
        }
        let sx = self.snap_px(x);
        let sy = self.snap_px(y);
        let sw = self.snap_px(w).max(1.0);
        let sh = self.snap_px(h).max(1.0);
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: sx,
                top: sy,
                right: sx + sw,
                bottom: sy + sh,
            },
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            self.brush.SetColor(&color.to_d2d());
            self.ctx.FillRoundedRectangle(&rr, self.brush);
        }
    }

    /// Auto half-pixel-aligned rounded border — eliminates blurry 2px double-lines on 1px strokes!
    pub fn stroke_rr(&self, x: f32, y: f32, w: f32, h: f32, r: f32, stroke_w: f32, color: Rgba) {
        if color.a <= 0.001 || w <= 0.0 || h <= 0.0 || stroke_w <= 0.0 {
            return;
        }
        let (left, top, right, bottom) = if stroke_w <= 1.25 && !self.is_morphing {
            let l = self.snap_half_px(x);
            let t = self.snap_half_px(y);
            let r_edge = (self.snap_px(x + w) - 0.5 / self.dpi_scale).max(l + 0.5);
            let b_edge = (self.snap_px(y + h) - 0.5 / self.dpi_scale).max(t + 0.5);
            (l, t, r_edge, b_edge)
        } else {
            (x, y, x + w, y + h)
        };
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left, top, right, bottom },
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            self.brush.SetColor(&color.to_d2d());
            self.ctx.DrawRoundedRectangle(&rr, self.brush, stroke_w, None);
        }
    }

    /// Hardware-notch silhouette flush to top bezel (`y = 0`) with smooth concave top shoulders & rounded bottom corners!
    pub fn fill_bezel_notch(&self, x: f32, y: f32, w: f32, h: f32, bottom_r: f32, ear: f32, color: Rgba) {
        if color.a <= 0.001 || w <= 4.0 || h <= 4.0 {
            return;
        }
        let r = bottom_r.min(h * 0.85).min(w * 0.45);
        let e = ear.min(10.0).min(h * 0.35);
        let k = 0.5522848_f32;
        unsafe {
            let Ok(geo) = self.factory.CreatePathGeometry() else { return };
            let Ok(sink) = geo.Open() else { return };
            // Start at left outer ear along top bezel (y)
            sink.BeginFigure(D2D_POINT_2F { x: x - e, y }, D2D1_FIGURE_BEGIN_FILLED);
            // Concave left shoulder curving down to left vertical wall (x, y + e)
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: D2D_POINT_2F { x: x - e * (1.0 - k), y },
                point2: D2D_POINT_2F { x, y: y + e * (1.0 - k) },
                point3: D2D_POINT_2F { x, y: y + e },
            });
            // Left vertical wall down to bottom-left curve
            sink.AddLine(D2D_POINT_2F { x, y: y + h - r });
            // Bottom-left convex corner
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: D2D_POINT_2F { x, y: y + h - r * (1.0 - k) },
                point2: D2D_POINT_2F { x: x + r * (1.0 - k), y: y + h },
                point3: D2D_POINT_2F { x: x + r, y: y + h },
            });
            // Bottom edge
            sink.AddLine(D2D_POINT_2F { x: x + w - r, y: y + h });
            // Bottom-right convex corner
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: D2D_POINT_2F { x: x + w - r * (1.0 - k), y: y + h },
                point2: D2D_POINT_2F { x: x + w, y: y + h - r * (1.0 - k) },
                point3: D2D_POINT_2F { x: x + w, y: y + h - r },
            });
            // Right vertical wall up to right ear
            sink.AddLine(D2D_POINT_2F { x: x + w, y: y + e });
            // Concave right shoulder curving out to top bezel (x + w + e, y)
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: D2D_POINT_2F { x: x + w, y: y + e * (1.0 - k) },
                point2: D2D_POINT_2F { x: x + w + e * (1.0 - k), y },
                point3: D2D_POINT_2F { x: x + w + e, y },
            });
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            let _ = sink.Close();
            self.brush.SetColor(&color.to_d2d());
            self.ctx.FillGeometry(&geo, self.brush, None);
        }
    }

    pub fn stroke_bezel_notch(&self, x: f32, y: f32, w: f32, h: f32, bottom_r: f32, ear: f32, stroke_w: f32, color: Rgba) {
        if color.a <= 0.001 || w <= 4.0 || h <= 4.0 || stroke_w <= 0.0 {
            return;
        }
        let r = bottom_r.min(h * 0.85).min(w * 0.45);
        let e = ear.min(10.0).min(h * 0.35);
        let k = 0.5522848_f32;
        unsafe {
            let Ok(geo) = self.factory.CreatePathGeometry() else { return };
            let Ok(sink) = geo.Open() else { return };
            // Open U-shaped rim (no top edge line since it merges into top bezel!)
            sink.BeginFigure(D2D_POINT_2F { x: x - e, y }, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: D2D_POINT_2F { x: x - e * (1.0 - k), y },
                point2: D2D_POINT_2F { x, y: y + e * (1.0 - k) },
                point3: D2D_POINT_2F { x, y: y + e },
            });
            sink.AddLine(D2D_POINT_2F { x, y: y + h - r });
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: D2D_POINT_2F { x, y: y + h - r * (1.0 - k) },
                point2: D2D_POINT_2F { x: x + r * (1.0 - k), y: y + h },
                point3: D2D_POINT_2F { x: x + r, y: y + h },
            });
            sink.AddLine(D2D_POINT_2F { x: x + w - r, y: y + h });
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: D2D_POINT_2F { x: x + w - r * (1.0 - k), y: y + h },
                point2: D2D_POINT_2F { x: x + w, y: y + h - r * (1.0 - k) },
                point3: D2D_POINT_2F { x: x + w, y: y + h - r },
            });
            sink.AddLine(D2D_POINT_2F { x: x + w, y: y + e });
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: D2D_POINT_2F { x: x + w, y: y + e * (1.0 - k) },
                point2: D2D_POINT_2F { x: x + w + e * (1.0 - k), y },
                point3: D2D_POINT_2F { x: x + w + e, y },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = sink.Close();
            self.brush.SetColor(&color.to_d2d());
            self.ctx.DrawGeometry(&geo, self.brush, stroke_w, self.round_stroke);
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, color: Rgba) {
        if color.a <= 0.001 || r <= 0.0 {
            return;
        }
        let el = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            self.brush.SetColor(&color.to_d2d());
            self.ctx.FillEllipse(&el, self.brush);
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, r: f32, stroke_w: f32, color: Rgba) {
        if color.a <= 0.001 || r <= 0.0 {
            return;
        }
        let el = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            self.brush.SetColor(&color.to_d2d());
            self.ctx.DrawEllipse(&el, self.brush, stroke_w, None);
        }
    }

    pub fn draw_line(&self, x0: f32, y0: f32, x1: f32, y1: f32, stroke_w: f32, color: Rgba) {
        if color.a <= 0.001 {
            return;
        }
        let (ax0, ay0, ax1, ay1) = if stroke_w <= 1.25 && !self.is_morphing {
            if (y0 - y1).abs() < 0.01 {
                let sy = self.snap_half_px(y0);
                (self.snap_px(x0), sy, self.snap_px(x1), sy)
            } else if (x0 - x1).abs() < 0.01 {
                let sx = self.snap_half_px(x0);
                (sx, self.snap_px(y0), sx, self.snap_px(y1))
            } else {
                (x0, y0, x1, y1)
            }
        } else {
            (x0, y0, x1, y1)
        };
        unsafe {
            self.brush.SetColor(&color.to_d2d());
            self.ctx.DrawLine(
                D2D_POINT_2F { x: ax0, y: ay0 },
                D2D_POINT_2F { x: ax1, y: ay1 },
                self.brush,
                stroke_w,
                self.round_stroke,
            );
        }
    }

    pub fn draw_arc_progress(&self, cx: f32, cy: f32, r: f32, progress: f32, stroke_w: f32, color: Rgba) {
        let p = progress.clamp(0.0, 1.0);
        if p <= 0.002 || color.a <= 0.001 {
            return;
        }
        if p >= 0.998 {
            self.stroke_circle(cx, cy, r, stroke_w, color);
            return;
        }
        let segments = 48;
        let max_angle = p * std::f32::consts::TAU;
        let start = -std::f32::consts::FRAC_PI_2;
        unsafe {
            let Ok(geo) = self.factory.CreatePathGeometry() else { return };
            let Ok(sink) = geo.Open() else { return };
            sink.BeginFigure(
                D2D_POINT_2F {
                    x: cx + r * start.cos(),
                    y: cy + r * start.sin(),
                },
                D2D1_FIGURE_BEGIN_HOLLOW,
            );
            for i in 1..=segments {
                let a = start + max_angle * (i as f32 / segments as f32);
                sink.AddLine(D2D_POINT_2F {
                    x: cx + r * a.cos(),
                    y: cy + r * a.sin(),
                });
            }
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = sink.Close();
            self.brush.SetColor(&color.to_d2d());
            self.ctx.DrawGeometry(&geo, self.brush, stroke_w, self.round_stroke);
        }
    }

    pub fn draw_arc_span(
        &self,
        cx: f32,
        cy: f32,
        r: f32,
        start_rad: f32,
        sweep_rad: f32,
        stroke_w: f32,
        color: Rgba,
    ) {
        if color.a <= 0.001 || r <= 0.5 || sweep_rad.abs() < 0.01 {
            return;
        }
        let segments = ((sweep_rad.abs() / std::f32::consts::TAU) * 40.0)
            .ceil()
            .clamp(6.0, 36.0) as usize;
        unsafe {
            let Ok(geo) = self.factory.CreatePathGeometry() else { return };
            let Ok(sink) = geo.Open() else { return };
            sink.BeginFigure(
                D2D_POINT_2F {
                    x: cx + r * start_rad.cos(),
                    y: cy + r * start_rad.sin(),
                },
                D2D1_FIGURE_BEGIN_HOLLOW,
            );
            for i in 1..=segments {
                let a = start_rad + sweep_rad * (i as f32 / segments as f32);
                sink.AddLine(D2D_POINT_2F {
                    x: cx + r * a.cos(),
                    y: cy + r * a.sin(),
                });
            }
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = sink.Close();
            self.brush.SetColor(&color.to_d2d());
            self.ctx.DrawGeometry(&geo, self.brush, stroke_w, self.round_stroke);
        }
    }

    pub fn fill_poly(&self, pts: &[(f32, f32)], color: Rgba) {
        if pts.len() < 3 || color.a <= 0.001 {
            return;
        }
        unsafe {
            let Ok(geo) = self.factory.CreatePathGeometry() else { return };
            let Ok(sink) = geo.Open() else { return };
            sink.BeginFigure(
                D2D_POINT_2F { x: pts[0].0, y: pts[0].1 },
                D2D1_FIGURE_BEGIN_FILLED,
            );
            for &(px, py) in &pts[1..] {
                sink.AddLine(D2D_POINT_2F { x: px, y: py });
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            let _ = sink.Close();
            self.brush.SetColor(&color.to_d2d());
            self.ctx.FillGeometry(&geo, self.brush, None);
        }
    }

    /// Zero-PushLayer rounded album/video art via `ID2D1BitmapBrush` + dual-mip selection!
    /// Uses pre-scaled 44px WIC Fant mini-mip on compact pills (zero 12:1 bicubic aliasing!) and
    /// full crisp hero art on the expanded Media deck — with cover-fit math and zero distortion.
    pub fn draw_rounded_art_rect(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, alpha: f32) -> bool {
        if alpha <= 0.01 || w <= 1.0 || h <= 1.0 {
            return false;
        }
        let use_mini = h <= 38.0 && self.art_mini_brush.is_some();
        let (brush_opt, (bw, bh)) = if use_mini {
            (self.art_mini_brush, self.art_mini_size_px)
        } else {
            (self.art_brush, self.art_size_px)
        };
        let Some(bmp_brush) = brush_opt else {
            return false;
        };
        if bw == 0 || bh == 0 {
            return false;
        }

        let sx = self.snap_px(x);
        let sy = self.snap_px(y);
        let sw = self.snap_px(w).max(1.0);
        let sh = self.snap_px(h).max(1.0);

        let src_w = bw as f32;
        let src_h = bh as f32;
        // Cover-fit transform mapping bitmap space (0..src_w, 0..src_h) onto destination rect (sx..sx+sw, sy..sy+sh)
        let scale = (sw / src_w).max(sh / src_h);
        let draw_w = src_w * scale;
        let draw_h = src_h * scale;
        let tx = sx + (sw - draw_w) * 0.5;
        let ty = sy + (sh - draw_h) * 0.5;

        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: sx,
                top: sy,
                right: sx + sw,
                bottom: sy + sh,
            },
            radiusX: radius,
            radiusY: radius,
        };

        unsafe {
            bmp_brush.SetOpacity(alpha.clamp(0.0, 1.0));
            bmp_brush.SetTransform(&Matrix3x2 {
                M11: scale,
                M12: 0.0,
                M21: 0.0,
                M22: scale,
                M31: tx,
                M32: ty,
            });
            self.ctx.FillRoundedRectangle(&rr, bmp_brush);
        }
        true
    }

    pub fn sport_logo_avg_lum(&self, team_id: &str) -> Option<u8> {
        self.logo_bitmaps.get(team_id).map(|g| g.avg_lum)
    }

    /// Draw dual-mip club crest (`24x24` Fant mini-mip for <=24 DIP pills/rows; `128x128` hero for larger cards!).
    pub fn draw_sport_logo(&self, team_id: &str, x: f32, y: f32, size: f32, alpha: f32) -> bool {
        if alpha <= 0.01 || size <= 1.0 || team_id.is_empty() {
            return false;
        }
        let Some(gpu) = self.logo_bitmaps.get(team_id) else {
            return false;
        };
        let bmp = if size * self.dpi_scale <= 28.0 {
            &gpu.mini
        } else {
            &gpu.hero
        };
        unsafe {
            let sx = self.snap_px(x);
            let sy = self.snap_px(y);
            let ss = self.snap_px(size).max(1.0);
            let dst = D2D_RECT_F {
                left: sx,
                top: sy,
                right: sx + ss,
                bottom: sy + ss,
            };
            self.ctx.DrawBitmap(
                bmp,
                Some(&dst),
                alpha.clamp(0.0, 1.0),
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                None,
                None,
            );
            true
        }
    }

    /// Draw a cached native Windows app or shell file icon (checking direct media icon cache first!).
    pub fn draw_app_icon(&self, key: &str, x: f32, y: f32, size: f32, alpha: f32) -> bool {
        if alpha <= 0.01 || size <= 1.0 || key.is_empty() {
            return false;
        }
        let bmp = if key == self.media_source_icon_key {
            self.media_source_icon_bmp
                .or_else(|| self.app_icon_bitmaps.get(key))
        } else {
            self.app_icon_bitmaps.get(key)
        };
        let Some(bmp) = bmp else {
            return false;
        };
        unsafe {
            let sx = self.snap_px(x);
            let sy = self.snap_px(y);
            let ss = self.snap_px(size).max(1.0);
            let dst = D2D_RECT_F {
                left: sx,
                top: sy,
                right: sx + ss,
                bottom: sy + ss,
            };
            self.ctx.DrawBitmap(
                bmp,
                Some(&dst),
                alpha.clamp(0.0, 1.0),
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                None,
                None,
            );
            true
        }
    }

    /// Accurate mixed-BiDi RTL detector: handles mixed titles like `"GTA 6 | مراجعة..."` and `"[4K] ملخص..."`!
    pub fn is_rtl_text(s: &str) -> bool {
        let mut rtl_cnt = 0usize;
        let mut ltr_cnt = 0usize;
        for ch in s.chars() {
            let u = ch as u32;
            if (0x0590..=0x08FF).contains(&u)
                || (0xFB50..=0xFDFF).contains(&u)
                || (0xFE70..=0xFEFF).contains(&u)
            {
                rtl_cnt += 1;
            } else if ch.is_ascii_alphabetic() {
                ltr_cnt += 1;
            }
        }
        rtl_cnt > 0 && (rtl_cnt * 10 >= (rtl_cnt + ltr_cnt) * 4)
    }

    /// Pixel-snapped DirectWrite text layout with true BiDi shaping, tabular numerals, and crisp vertical centering.
    pub fn draw_text(
        &self,
        text: &str,
        fmt: &IDWriteTextFormat,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Rgba,
        align: DWRITE_TEXT_ALIGNMENT,
        ellipsis: Option<&IDWriteInlineObject>,
    ) {
        if text.is_empty() || w <= 1.0 || h <= 1.0 || color.a <= 0.001 {
            return;
        }
        let sx = self.snap_px(x);
        let sy = self.snap_px(y);
        let sw = self.snap_px(w).max(1.0);
        let sh = self.snap_px(h).max(1.0);
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let Ok(layout): windows::core::Result<IDWriteTextLayout> =
                self.dwrite.CreateTextLayout(&wide, fmt, sw, sh)
            else {
                return;
            };
            let is_rtl = Self::is_rtl_text(text);
            let _ = layout.SetReadingDirection(if is_rtl {
                DWRITE_READING_DIRECTION_RIGHT_TO_LEFT
            } else {
                DWRITE_READING_DIRECTION_LEFT_TO_RIGHT
            });
            let _ = layout.SetTextAlignment(align);
            let _ = layout.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            if let Some(ref typo) = self.fonts.tabular_typo {
                let _ = layout.SetTypography(
                    typo,
                    DWRITE_TEXT_RANGE {
                        startPosition: 0,
                        length: wide.len() as u32,
                    },
                );
            }
            if let Some(sign) = ellipsis {
                let trim = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = layout.SetTrimming(&trim, sign);
            }
            let opts = if self.is_morphing {
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT
                    | D2D1_DRAW_TEXT_OPTIONS_CLIP
                    | D2D1_DRAW_TEXT_OPTIONS_NO_SNAP
            } else {
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP
            };
            self.brush.SetColor(&color.to_d2d());
            self.ctx.DrawTextLayout(D2D_POINT_2F { x: sx, y: sy }, &layout, self.brush, opts);
        }
    }

    /// Editorial uppercase micro-label with subtle `+0.45px` letter-spacing (Linear / Apple HIG polish!).
    pub fn draw_tracked_label(
        &self,
        text: &str,
        fmt: &IDWriteTextFormat,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Rgba,
        align: DWRITE_TEXT_ALIGNMENT,
        tracking_px: f32,
        ellipsis: Option<&IDWriteInlineObject>,
    ) {
        if text.is_empty() || w <= 1.0 || h <= 1.0 || color.a <= 0.001 {
            return;
        }
        let sx = self.snap_px(x);
        let sy = self.snap_px(y);
        let sw = self.snap_px(w).max(1.0);
        let sh = self.snap_px(h).max(1.0);
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let Ok(layout) = self.dwrite.CreateTextLayout(&wide, fmt, sw, sh) else {
                return;
            };
            let _ = layout.SetTextAlignment(align);
            let _ = layout.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            if tracking_px.abs() > 0.01 {
                if let Ok(layout1) = layout.cast::<IDWriteTextLayout1>() {
                    let _ = layout1.SetCharacterSpacing(
                        0.0,
                        tracking_px,
                        0.0,
                        DWRITE_TEXT_RANGE {
                            startPosition: 0,
                            length: wide.len() as u32,
                        },
                    );
                }
            }
            if let Some(sign) = ellipsis {
                let trim = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = layout.SetTrimming(&trim, sign);
            }
            let opts = if self.is_morphing {
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT
                    | D2D1_DRAW_TEXT_OPTIONS_CLIP
                    | D2D1_DRAW_TEXT_OPTIONS_NO_SNAP
            } else {
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP
            };
            self.brush.SetColor(&color.to_d2d());
            self.ctx.DrawTextLayout(D2D_POINT_2F { x: sx, y: sy }, &layout, self.brush, opts);
        }
    }

    /// Clean multi-line wrapped text with clip & optional ellipsis (fixes clipped empty states & 2-line video titles!).
    pub fn draw_text_wrapped(
        &self,
        text: &str,
        fmt: &IDWriteTextFormat,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Rgba,
        align: DWRITE_TEXT_ALIGNMENT,
        vert_center: bool,
        ellipsis: Option<&IDWriteInlineObject>,
    ) {
        if text.is_empty() || w <= 1.0 || h <= 1.0 || color.a <= 0.001 {
            return;
        }
        let sx = self.snap_px(x);
        let sy = self.snap_px(y);
        let sw = self.snap_px(w).max(1.0);
        let sh = self.snap_px(h).max(1.0);
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let Ok(layout) = self.dwrite.CreateTextLayout(&wide, fmt, sw, sh) else {
                return;
            };
            let _ = layout.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            let _ = layout.SetTextAlignment(align);
            let _ = layout.SetParagraphAlignment(if vert_center {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            });
            let _ = layout.SetReadingDirection(if Self::is_rtl_text(text) {
                DWRITE_READING_DIRECTION_RIGHT_TO_LEFT
            } else {
                DWRITE_READING_DIRECTION_LEFT_TO_RIGHT
            });
            if let Some(sign) = ellipsis {
                let trim = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = layout.SetTrimming(&trim, sign);
            }
            let opts = if self.is_morphing {
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT
                    | D2D1_DRAW_TEXT_OPTIONS_CLIP
                    | D2D1_DRAW_TEXT_OPTIONS_NO_SNAP
            } else {
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP
            };
            self.brush.SetColor(&color.to_d2d());
            self.ctx.DrawTextLayout(D2D_POINT_2F { x: sx, y: sy }, &layout, self.brush, opts);
        }
    }

    pub fn measure_text_width(&self, text: &str, fmt: &IDWriteTextFormat) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let Ok(layout) = self.dwrite.CreateTextLayout(&wide, fmt, 2000.0, 40.0) else {
                return 0.0;
            };
            let mut m = DWRITE_TEXT_METRICS::default();
            if layout.GetMetrics(&mut m).is_ok() {
                m.widthIncludingTrailingWhitespace
            } else {
                0.0
            }
        }
    }

    pub fn push_clip(&self, x: f32, y: f32, w: f32, h: f32) {
        unsafe {
            self.ctx.PushAxisAlignedClip(
                &D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );
        }
    }

    pub fn pop_clip(&self) {
        unsafe {
            self.ctx.PopAxisAlignedClip();
        }
    }

    #[allow(dead_code)]
    pub fn size_dip(&self) -> D2D_SIZE_F {
        unsafe { self.ctx.GetSize() }
    }
}

pub fn align_left() -> DWRITE_TEXT_ALIGNMENT {
    DWRITE_TEXT_ALIGNMENT_LEADING
}
pub fn align_center() -> DWRITE_TEXT_ALIGNMENT {
    DWRITE_TEXT_ALIGNMENT_CENTER
}
pub fn align_right() -> DWRITE_TEXT_ALIGNMENT {
    DWRITE_TEXT_ALIGNMENT_TRAILING
}
