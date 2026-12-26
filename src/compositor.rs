#![allow(clippy::too_many_arguments)]

use crate::config::NotchScale;
use crate::icons::IconBuffer;
use crate::sport::SportLogoAsset;
use crate::svg_icons::SvgIcon;
use crate::theme::Rgba;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::{implement, Interface, GUID, HSTRING, PCWSTR};
use windows::Foundation::Numerics::{Matrix3x2, Vector2};
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl,
};
use windows::Graphics::{IGeometrySource2D, IGeometrySource2D_Impl};
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionBorderMode, CompositionBrush, CompositionEffectBrush,
    CompositionEffectSourceParameter, CompositionGeometricClip, CompositionPath,
    CompositionPathGeometry, CompositionRoundedRectangleGeometry, Compositor, ContainerVisual,
    SpriteVisual,
};
use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_FILL_MODE_WINDING,
    D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Bitmap1, ID2D1BitmapBrush, ID2D1Device,
    ID2D1DeviceContext, ID2D1DeviceContext5, ID2D1Factory, ID2D1Factory1, ID2D1Geometry,
    ID2D1PathGeometry, ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
    ID2D1SvgDocument, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_BRUSH_PROPERTIES, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES,
    D2D1_BITMAP_PROPERTIES1, D2D1_CAP_STYLE_ROUND, D2D1_DEBUG_LEVEL_NONE,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP, D2D1_ELLIPSE,
    D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_OPTIONS, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_GAMMA_2_2, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_LINE_JOIN_ROUND,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1_UNIT_MODE_DIPS,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_11_0,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteFactory6, IDWriteInlineObject, IDWriteTextFormat,
    IDWriteTextLayout, IDWriteTextLayout1, IDWriteTypography, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_AXIS_TAG_OPTICAL_SIZE, DWRITE_FONT_AXIS_TAG_WEIGHT, DWRITE_FONT_AXIS_VALUE,
    DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_CASE_SENSITIVE_FORMS,
    DWRITE_FONT_FEATURE_TAG_KERNING, DWRITE_FONT_FEATURE_TAG_LINING_FIGURES,
    DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_FONT_WEIGHT_SEMI_LIGHT, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_PIXEL_GEOMETRY_FLAT,
    DWRITE_READING_DIRECTION_LEFT_TO_RIGHT, DWRITE_READING_DIRECTION_RIGHT_TO_LEFT,
    DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC, DWRITE_TEXT_ALIGNMENT,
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
    IGeometrySource2DInterop, IGeometrySource2DInterop_Impl, IGraphicsEffectD2D1Interop,
    IGraphicsEffectD2D1Interop_Impl, GRAPHICS_EFFECT_PROPERTY_MAPPING,
    GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT,
};
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
};
use windows::Win32::UI::Shell::SHCreateMemStream;

// Direct2D GaussianBlur CLSID {1feb6d69-2fe6-4ac9-8c58-1d7f93e7a6a5}
pub(crate) const CLSID_D2D1_GAUSSIAN_BLUR: GUID = GUID::from_u128(0x1feb6d69_2fe6_4ac9_8c58_1d7f93e7a6a5);
// Direct2D Saturation CLSID {5cb2d9cf-327d-459f-a0ce-40c0b2086bf7} (Apple-style vibrancy boost!)
pub(crate) const CLSID_D2D1_SATURATION: GUID = GUID::from_u128(0x5cb2d9cf_327d_459f_a0ce_40c0b2086bf7);

/// Pure-Rust WinRT COM SaturationEffect for macOS Tahoe vibrancy boost before Gaussian backdrop blur.
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct CompositionSaturationEffect {
    name: RefCell<HSTRING>,
    saturation: f32,
    source: IGraphicsEffectSource,
}

impl IGraphicsEffectSource_Impl for CompositionSaturationEffect_Impl {}

impl IGraphicsEffect_Impl for CompositionSaturationEffect_Impl {
    fn Name(&self) -> windows::core::Result<HSTRING> {
        Ok(self.name.borrow().clone())
    }
    fn SetName(&self, name: &HSTRING) -> windows::core::Result<()> {
        *self.name.borrow_mut() = name.clone();
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for CompositionSaturationEffect_Impl {
    fn GetEffectId(&self) -> windows::core::Result<GUID> {
        Ok(CLSID_D2D1_SATURATION)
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
                "Saturation" => {
                    *index = 0;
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
        Ok(1)
    }

    fn GetProperty(&self, index: u32) -> windows::core::Result<IPropertyValue> {
        match index {
            0 => PropertyValue::CreateSingle(self.saturation)?.cast(),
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

/// Pure-Rust WinRT COM IGeometrySource2D bridge so WinRT HostBackdropBrush clips cleanly
/// to exact Bezel Notch concave ears AND Split Island dual-wing capsules in a single GPU pass!
#[derive(Clone, Copy)]
enum ClipShapeSpec {
    BezelNotch {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        bottom_r: f32,
        ear: f32,
    },
    DualPill {
        x1: f32,
        y1: f32,
        w1: f32,
        h1: f32,
        r1: f32,
        x2: f32,
        y2: f32,
        w2: f32,
        h2: f32,
        r2: f32,
    },
}

pub(crate) fn build_bezel_path_on_factory(
    factory: &ID2D1Factory,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    bottom_r: f32,
    ear: f32,
    inset: f32,
    closed: bool,
) -> windows::core::Result<ID2D1PathGeometry> {
    let lx = x + inset;
    let rx = (x + w - inset).max(lx + 2.0);
    let ty = y + if closed { 0.0 } else { inset };
    let by = (y + h - inset).max(ty + 2.0);
    let eff_w = rx - lx;
    let eff_h = by - ty;
    let r = (bottom_r - inset).max(1.0).min(eff_h * 0.85).min(eff_w * 0.45);
    let e = ear.max(0.0).min(eff_h * 0.44);
    let k_ear = 0.60_f32;
    let k_bot = 0.58_f32;
    unsafe {
        let geo = factory.CreatePathGeometry()?;
        let sink = geo.Open()?;
        let begin = if closed {
            D2D1_FIGURE_BEGIN_FILLED
        } else {
            D2D1_FIGURE_BEGIN_HOLLOW
        };
        sink.BeginFigure(D2D_POINT_2F { x: lx - e, y: ty }, begin);
        if e > 0.5 {
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: D2D_POINT_2F {
                    x: lx - e * (1.0 - k_ear),
                    y: ty,
                },
                point2: D2D_POINT_2F {
                    x: lx,
                    y: ty + e * (1.0 - k_ear),
                },
                point3: D2D_POINT_2F { x: lx, y: ty + e },
            });
        }
        sink.AddLine(D2D_POINT_2F { x: lx, y: by - r });
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: D2D_POINT_2F {
                x: lx,
                y: by - r * (1.0 - k_bot),
            },
            point2: D2D_POINT_2F {
                x: lx + r * (1.0 - k_bot),
                y: by,
            },
            point3: D2D_POINT_2F { x: lx + r, y: by },
        });
        sink.AddLine(D2D_POINT_2F { x: rx - r, y: by });
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: D2D_POINT_2F {
                x: rx - r * (1.0 - k_bot),
                y: by,
            },
            point2: D2D_POINT_2F {
                x: rx,
                y: by - r * (1.0 - k_bot),
            },
            point3: D2D_POINT_2F { x: rx, y: by - r },
        });
        sink.AddLine(D2D_POINT_2F { x: rx, y: ty + e });
        if e > 0.5 {
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: D2D_POINT_2F {
                    x: rx,
                    y: ty + e * (1.0 - k_ear),
                },
                point2: D2D_POINT_2F {
                    x: rx + e * (1.0 - k_ear),
                    y: ty,
                },
                point3: D2D_POINT_2F { x: rx + e, y: ty },
            });
        }
        sink.EndFigure(if closed {
            D2D1_FIGURE_END_CLOSED
        } else {
            D2D1_FIGURE_END_OPEN
        });
        sink.Close()?;
        Ok(geo)
    }
}

fn build_clip_geometry(
    factory: &ID2D1Factory,
    spec: ClipShapeSpec,
) -> windows::core::Result<ID2D1Geometry> {
    match spec {
        ClipShapeSpec::BezelNotch {
            x,
            y,
            w,
            h,
            bottom_r,
            ear,
        } => {
            let path = build_bezel_path_on_factory(factory, x, y, w, h, bottom_r, ear, 0.0, true)?;
            Ok(path.into())
        }
        ClipShapeSpec::DualPill {
            x1,
            y1,
            w1,
            h1,
            r1,
            x2,
            y2,
            w2,
            h2,
            r2,
        } => unsafe {
            let g1 = factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x1,
                    top: y1,
                    right: x1 + w1,
                    bottom: y1 + h1,
                },
                radiusX: r1,
                radiusY: r1,
            })?;
            let g2 = factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x2,
                    top: y2,
                    right: x2 + w2,
                    bottom: y2 + h2,
                },
                radiusX: r2,
                radiusY: r2,
            })?;
            let group = factory.CreateGeometryGroup(
                D2D1_FILL_MODE_WINDING,
                &[Some(g1.into()), Some(g2.into())],
            )?;
            Ok(group.into())
        },
    }
}

#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct D2dGeometrySource {
    spec: ClipShapeSpec,
    fallback_geo: ID2D1Geometry,
}

impl IGeometrySource2D_Impl for D2dGeometrySource_Impl {}

impl IGeometrySource2DInterop_Impl for D2dGeometrySource_Impl {
    fn GetGeometry(&self) -> windows::core::Result<ID2D1Geometry> {
        Ok(self.fallback_geo.clone())
    }

    fn TryGetGeometryUsingFactory(
        &self,
        factory: Option<&ID2D1Factory>,
    ) -> windows::core::Result<ID2D1Geometry> {
        if let Some(f) = factory {
            if let Ok(geo) = build_clip_geometry(f, self.spec) {
                return Ok(geo);
            }
        }
        Ok(self.fallback_geo.clone())
    }
}

/// Helper converting up to 8 gradient stops into a stack-allocated array (ZERO heap Vec per draw!).
#[inline]
fn to_stack_stops(stops: &[(f32, Rgba)]) -> ([D2D1_GRADIENT_STOP; 8], usize) {
    let mut arr = [D2D1_GRADIENT_STOP::default(); 8];
    let n = stops.len().min(8);
    for i in 0..n {
        arr[i] = D2D1_GRADIENT_STOP {
            position: stops[i].0,
            color: stops[i].1.to_d2d(),
        };
    }
    (arr, n)
}

/// Editorial High-DPI Optical Font Hierarchy (True Segoe UI Variable `[wght, opsz]` axes via IDWriteFactory6).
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
    pub mono_17_bold: IDWriteTextFormat,// H:MM:SS focus chronograph (Display Bold 700)
    pub mono_22_bold: IDWriteTextFormat,// Big focus timer & live score (Display Bold 700)
    pub focus_hero: IDWriteTextFormat,  // Monumental geometric DIN clock (Bahnschrift Light)
    pub focus_hero_hms: IDWriteTextFormat, // Graceful H:MM:SS DIN clock (Bahnschrift Light)
    pub focus_metric: IDWriteTextFormat,// Editorial DIN stat numeral (Bahnschrift SemiLight)
    pub focus_label: IDWriteTextFormat, // Crisp restrained DIN micro-label (Bahnschrift Regular)
    pub ellipsis_ui_10: Option<IDWriteInlineObject>,
    pub ellipsis_ui_11: Option<IDWriteInlineObject>,
    pub ellipsis_ui_12: Option<IDWriteInlineObject>,
    pub ellipsis_ui_13: Option<IDWriteInlineObject>,
    pub ellipsis_ui_14: Option<IDWriteInlineObject>,
    pub ellipsis_mono_10: Option<IDWriteInlineObject>,
}

impl FontSet {
    fn create_var_fmt(
        dwrite: &IDWriteFactory,
        dwrite6: Option<&IDWriteFactory6>,
        fallback_family: &str,
        fallback_weight: DWRITE_FONT_WEIGHT,
        wght: f32,
        opsz: f32,
        size: f32,
        align: DWRITE_TEXT_ALIGNMENT,
        wrap: bool,
    ) -> windows::core::Result<IDWriteTextFormat> {
        let loc_h = HSTRING::from("en-US");
        let fmt: IDWriteTextFormat = if let Some(dw6) = dwrite6 {
            let var_fam = HSTRING::from("Segoe UI Variable");
            let axes = [
                DWRITE_FONT_AXIS_VALUE {
                    axisTag: DWRITE_FONT_AXIS_TAG_WEIGHT,
                    value: wght,
                },
                DWRITE_FONT_AXIS_VALUE {
                    axisTag: DWRITE_FONT_AXIS_TAG_OPTICAL_SIZE,
                    value: opsz,
                },
            ];
            unsafe {
                if let Ok(f3) = dw6.CreateTextFormat(&var_fam, None, &axes, size, &loc_h) {
                    f3.cast()?
                } else {
                    let fam_h = HSTRING::from(fallback_family);
                    dwrite.CreateTextFormat(
                        &fam_h,
                        None,
                        fallback_weight,
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        size,
                        &loc_h,
                    )?
                }
            }
        } else {
            let fam_h = HSTRING::from(fallback_family);
            unsafe {
                dwrite.CreateTextFormat(
                    &fam_h,
                    None,
                    fallback_weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    &loc_h,
                )?
            }
        };
        unsafe {
            let _ = fmt.SetTextAlignment(align);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            });
        }
        Ok(fmt)
    }

    /// Clamped desktop optical font tiers (Compact / Standard / Spacious).
    /// Spacious holds crisp desktop body sizes instead of lazily zooming text 115%,
    /// freeing +36% real workspace for richer adaptive content!
    fn build(dwrite: &IDWriteFactory, tier: u8) -> windows::core::Result<Self> {
        let dw6: Option<IDWriteFactory6> = dwrite.cast().ok();
        let ui_small = "Segoe UI Variable Small";
        let ui_text = "Segoe UI Variable Text";
        let ui_disp = "Segoe UI Variable Display";

        // (s10, s11, s12, s13, s14, s17, s22) — crisp optical hierarchy with real separation!
        let (s10, s11, s12, s13, s14, s17, s22) = match tier {
            0 => (9.5_f32, 11.0_f32, 11.5_f32, 12.5_f32, 13.5_f32, 16.0_f32, 20.0_f32), // Compact
            1 => (10.0_f32, 11.5_f32, 12.5_f32, 13.5_f32, 14.5_f32, 18.0_f32, 23.0_f32), // Standard
            _ => (10.5_f32, 12.0_f32, 13.0_f32, 14.0_f32, 15.5_f32, 19.0_f32, 24.5_f32), // Spacious
        };
        // Unified Segoe UI Variable Display Focus & Telemetry metrics (kills Bahnschrift clash & 10px clipping!)
        let (f_hero, f_hms, f_metric, f_lbl) = match tier {
            0 => (34.0_f32, 27.0_f32, 18.0_f32, 9.5_f32),  // Compact
            1 => (39.0_f32, 31.0_f32, 20.5_f32, 10.0_f32), // Standard
            _ => (44.0_f32, 35.0_f32, 23.0_f32, 10.5_f32), // Spacious
        };

        let ui_10 = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_small, DWRITE_FONT_WEIGHT_SEMI_BOLD, 560.0, 9.0, s10, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let ui_11_reg = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_text, DWRITE_FONT_WEIGHT_NORMAL, 410.0, 11.0, s11, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let ui_11 = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_text, DWRITE_FONT_WEIGHT_MEDIUM, 525.0, 11.5, s11, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let ui_12_reg = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_text, DWRITE_FONT_WEIGHT_NORMAL, 410.0, 12.0, s12, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let ui_12 = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_text, DWRITE_FONT_WEIGHT_SEMI_BOLD, 590.0, 13.5, s12, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let ui_13_semi = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_text, DWRITE_FONT_WEIGHT_SEMI_BOLD, 600.0, 15.0, s13, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let ui_14_bold = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_disp, DWRITE_FONT_WEIGHT_SEMI_BOLD, 620.0, 26.0, s14, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;

        let mono_10 = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_small, DWRITE_FONT_WEIGHT_MEDIUM, 520.0, 9.5, s10, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let mono_11_semi = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_text, DWRITE_FONT_WEIGHT_SEMI_BOLD, 585.0, 12.0, s11, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let mono_12_semi = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_text, DWRITE_FONT_WEIGHT_SEMI_BOLD, 595.0, 14.0, s12, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let mono_17_bold = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_disp, DWRITE_FONT_WEIGHT_BOLD, 650.0, 28.0, s17, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let mono_22_bold = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_disp, DWRITE_FONT_WEIGHT_BOLD, 660.0, 34.0, s22, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let focus_hero = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_disp, DWRITE_FONT_WEIGHT_SEMI_LIGHT, 340.0, 36.0, f_hero, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let focus_hero_hms = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_disp, DWRITE_FONT_WEIGHT_SEMI_LIGHT, 350.0, 32.0, f_hms, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let focus_metric = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_disp, DWRITE_FONT_WEIGHT_SEMI_BOLD, 590.0, 26.0, f_metric, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;
        let focus_label = Self::create_var_fmt(dwrite, dw6.as_ref(), ui_small, DWRITE_FONT_WEIGHT_SEMI_BOLD, 575.0, 9.0, f_lbl, DWRITE_TEXT_ALIGNMENT_LEADING, false)?;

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
            mono_17_bold,
            mono_22_bold,
            focus_hero,
            focus_hero_hms,
            focus_metric,
            focus_label,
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
    pub(crate) fn new(dwrite: &IDWriteFactory) -> windows::core::Result<Self> {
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
                let _ = t.AddFontFeature(DWRITE_FONT_FEATURE {
                    nameTag: DWRITE_FONT_FEATURE_TAG_LINING_FIGURES,
                    parameter: 1,
                });
                let _ = t.AddFontFeature(DWRITE_FONT_FEATURE {
                    nameTag: DWRITE_FONT_FEATURE_TAG_CASE_SENSITIVE_FORMS,
                    parameter: 1,
                });
                let _ = t.AddFontFeature(DWRITE_FONT_FEATURE {
                    nameTag: DWRITE_FONT_FEATURE_TAG_KERNING,
                    parameter: 1,
                });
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

#[allow(dead_code)]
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

    // Windows.UI.Composition tree (real GPU Liquid Glass blur + rounded/concave/dual-wing clip)
    _target: DesktopWindowTarget,
    _root: ContainerVisual,
    glass_visual: SpriteVisual,
    glass_clip_geom: CompositionRoundedRectangleGeometry,
    glass_path_geom: CompositionPathGeometry,
    glass_clip: CompositionGeometricClip,
    glass_using_path: bool,
    last_glass_clip: (bool, u8, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32),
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

    // Dual-mip club crests (128x128 hero + 24x24 mini + luminance), up to 128 crests cleanly!
    logo_bitmaps: HashMap<String, GpuSportLogo>,
    logos_version: u64,

    app_icon_bitmaps: HashMap<String, ID2D1Bitmap>,
    app_icon_revs: HashMap<String, u64>,
    app_icons_version: u64,
    media_source_icon_key: String,
    media_source_icon_bmp: Option<ID2D1Bitmap>,
    svg_cache: RefCell<HashMap<(u8, u32), ID2D1SvgDocument>>,

    _width_px: u32,
    _height_px: u32,
    dpi: f32,
}

/// Exact shared DIP-to-physical-pixel rounding used identically by the Win32 HWND,
/// DirectComposition visuals, and DXGI swapchain so every monitor (100%-250% DPI) renders 1:1 native sharp.
pub fn dip_to_phys_px(dip: f32, dpi: f32) -> u32 {
    let scale = (dpi / 96.0).max(1.0);
    (dip * scale).round().max(1.0) as u32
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
        let width_px = dip_to_phys_px(self.canvas_w_dip, self.dpi).max(64);
        let height_px = dip_to_phys_px(self.canvas_h_dip, self.dpi).max(32);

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

            // Dark-Mode High-DPI Symmetric Grayscale DirectWrite Calibration:
            // gamma=2.05 + enhancedContrast=0.48 produces crisp, dense white-on-dark stems on OLED & Glass!
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            d2d_ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            if let Ok(params) = dwrite.CreateCustomRenderingParams(
                2.05,
                0.48,
                0.0,
                DWRITE_PIXEL_GEOMETRY_FLAT,
                DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC,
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
            let glass_path_geom = compositor.CreatePathGeometry()?;
            let glass_clip = compositor.CreateGeometricClipWithGeometry(&glass_clip_geom)?;
            glass_visual.SetClip(&glass_clip)?;

            let mut glass_blur_ready = false;
            let mut glass_backdrop_ready = false;
            if let Ok(backdrop_brush) = compositor.CreateHostBackdropBrush() {
                glass_backdrop_ready = true;
                let base_brush: CompositionBrush = backdrop_brush.cast()?;
                // Sapphire HUD Satin macOS Dock glass: vivid 2.15x vibrancy -> silky 15.5px Gaussian blur
                // (keeps unmistakable live macOS glass radiance even on neutral Silver/White accent!)
                if let Ok(vib_brush) = Self::build_gpu_vibrancy_blur_brush(&compositor, &base_brush, 2.15, 15.5) {
                    let _ = glass_visual.SetBrush(&vib_brush);
                    glass_blur_ready = true;
                } else if let Ok(blur_brush) = Self::build_gpu_blur_brush(&compositor, &base_brush, 15.5) {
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
                glass_path_geom,
                glass_clip,
                glass_using_path: false,
                last_glass_clip: (false, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0),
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
                app_icon_revs: HashMap::new(),
                app_icons_version: 0,
                media_source_icon_key: String::new(),
                media_source_icon_bmp: None,
                svg_cache: RefCell::new(HashMap::new()),
                _width_px: width_px,
                _height_px: height_px,
                dpi: self.dpi,
            });
        }
        Ok(())
    }

    fn build_gpu_vibrancy_blur_brush(
        compositor: &Compositor,
        backdrop: &CompositionBrush,
        saturation: f32,
        sigma: f32,
    ) -> windows::core::Result<CompositionEffectBrush> {
        let param = CompositionEffectSourceParameter::Create(&HSTRING::from("backdrop"))?;
        let sat_effect: IGraphicsEffectSource = CompositionSaturationEffect {
            name: RefCell::new(HSTRING::from("OnyxLiquidGlassVibrancy")),
            saturation,
            source: param.cast()?,
        }
        .into();
        let blur_effect: IGraphicsEffect = CompositionGaussianBlurEffect {
            name: RefCell::new(HSTRING::from("OnyxLiquidGlassBlur")),
            blur_sigma: sigma,
            source: sat_effect,
        }
        .into();
        let factory = compositor.CreateEffectFactory(&blur_effect)?;
        let brush = factory.CreateBrush()?;
        brush.SetSourceParameter(&HSTRING::from("backdrop"), backdrop)?;
        Ok(brush)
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
        is_bezel: bool,
        ear_dip: f32,
        x_dip: f32,
        y_dip: f32,
        w_dip: f32,
        h_dip: f32,
        radius_dip: f32,
        split_wing: Option<(f32, f32, f32, f32, f32)>,
    ) {
        let Some(ref mut b) = self.backend else { return };
        let scale = (b.dpi / 96.0).max(1.0);
        let active = enabled && w_dip > 4.0 && h_dip > 4.0;
        let mode: u8 = if !active {
            0
        } else if is_bezel {
            2
        } else if split_wing.is_some() {
            3
        } else {
            1
        };
        let (wx, wy, ww, wh, wr) = split_wing.unwrap_or((0.0, 0.0, 0.0, 0.0, 0.0));
        let key = if active {
            (
                true,
                mode,
                (x_dip * 2.0).round() as i32,
                (y_dip * 2.0).round() as i32,
                (w_dip * 2.0).round() as i32,
                (h_dip * 2.0).round() as i32,
                (radius_dip * 2.0).round() as i32,
                (ear_dip * 2.0).round() as i32,
                (wx * 2.0).round() as i32,
                (wy * 2.0).round() as i32,
                (ww * 2.0).round() as i32,
                (wh * 2.0).round() as i32,
            )
        } else {
            (false, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
        };
        if b.last_glass_clip == key {
            return;
        }
        b.last_glass_clip = key;
        if active {
            let mut applied_path = false;
            if mode == 2 || mode == 3 {
                let spec = if mode == 2 {
                    ClipShapeSpec::BezelNotch {
                        x: x_dip * scale,
                        y: y_dip * scale,
                        w: w_dip * scale,
                        h: h_dip * scale,
                        bottom_r: radius_dip * scale,
                        ear: ear_dip * scale,
                    }
                } else {
                    let inset = 0.5_f32;
                    ClipShapeSpec::DualPill {
                        x1: (x_dip + inset) * scale,
                        y1: (y_dip + inset) * scale,
                        w1: (w_dip - inset * 2.0).max(1.0) * scale,
                        h1: (h_dip - inset * 2.0).max(1.0) * scale,
                        r1: (radius_dip - inset).max(1.0) * scale,
                        x2: (wx + inset) * scale,
                        y2: (wy + inset) * scale,
                        w2: (ww - inset * 2.0).max(1.0) * scale,
                        h2: (wh - inset * 2.0).max(1.0) * scale,
                        r2: (wr - inset).max(1.0) * scale,
                    }
                };
                let d2d_base: ID2D1Factory = b.d2d_factory.clone().into();
                if let Ok(fallback_geo) = build_clip_geometry(&d2d_base, spec) {
                    let src: IGeometrySource2D = D2dGeometrySource { spec, fallback_geo }.into();
                    if let Ok(cpath) = CompositionPath::Create(&src) {
                        if b.glass_path_geom.SetPath(&cpath).is_ok() {
                            if !b.glass_using_path {
                                let _ = b.glass_clip.SetGeometry(&b.glass_path_geom);
                                b.glass_using_path = true;
                            }
                            applied_path = true;
                        }
                    }
                }
            }
            if !applied_path {
                let inset = 0.5_f32;
                let top_ext = if is_bezel { radius_dip } else { 0.0 };
                let _ = b.glass_clip_geom.SetOffset(Vector2 {
                    X: (x_dip + inset) * scale,
                    Y: (y_dip - top_ext + if is_bezel { 0.0 } else { inset }) * scale,
                });
                let _ = b.glass_clip_geom.SetSize(Vector2 {
                    X: (w_dip - inset * 2.0).max(1.0) * scale,
                    Y: (h_dip + top_ext - if is_bezel { inset } else { inset * 2.0 }).max(1.0) * scale,
                });
                let _ = b.glass_clip_geom.SetCornerRadius(Vector2 {
                    X: (radius_dip - inset).max(1.0) * scale,
                    Y: (radius_dip - inset).max(1.0) * scale,
                });
                if b.glass_using_path {
                    let _ = b.glass_clip.SetGeometry(&b.glass_clip_geom);
                    b.glass_using_path = false;
                }
            }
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
    /// Priority icons (`dock_slot_*`, `shelf:*`, audio mixer apps) ALWAYS upload & update first with ZERO cap,
    /// so large installed-app picker lists can never crowd out pinned quick-launch shortcuts.
    pub fn sync_app_icons(
        &mut self,
        icons_version: u64,
        icons: &HashMap<String, IconBuffer>,
        icon_revs: &HashMap<String, u64>,
    ) {
        let Some(ref mut b) = self.backend else { return };
        if b.app_icons_version == icons_version {
            return;
        }
        b.app_icons_version = icons_version;

        // Drop cleared or removed keys immediately
        b.app_icon_bitmaps.retain(|k, _| icons.contains_key(k));
        b.app_icon_revs.retain(|k, _| icons.contains_key(k));

        // Pass 1: Priority icons (pinned dock shortcuts, shelf files, audio mixer apps) — NEVER capped!
        for (key, buf) in icons {
            if key.starts_with("picker_app_") {
                continue;
            }
            let want_rev = icon_revs.get(key).copied().unwrap_or(1);
            let have_rev = b.app_icon_revs.get(key).copied().unwrap_or(0);
            if b.app_icon_bitmaps.contains_key(key) && have_rev == want_rev {
                continue;
            }
            if let Some((bmp, _, _)) = Self::upload_bitmap(&b.d2d_ctx, buf) {
                b.app_icon_bitmaps.insert(key.clone(), bmp);
                b.app_icon_revs.insert(key.clone(), want_rev);
            }
        }

        // Pass 2: Installed-app picker catalog icons (up to 320 cached 48x48 bitmaps)
        for (key, buf) in icons {
            if !key.starts_with("picker_app_") {
                continue;
            }
            let want_rev = icon_revs.get(key).copied().unwrap_or(1);
            let have_rev = b.app_icon_revs.get(key).copied().unwrap_or(0);
            if b.app_icon_bitmaps.contains_key(key) && have_rev == want_rev {
                continue;
            }
            if b.app_icon_bitmaps.len() >= 320 {
                break;
            }
            if let Some((bmp, _, _)) = Self::upload_bitmap(&b.d2d_ctx, buf) {
                b.app_icon_bitmaps.insert(key.clone(), bmp);
                b.app_icon_revs.insert(key.clone(), want_rev);
            }
        }
    }

    pub fn draw_frame<F>(&mut self, is_morphing: bool, f: F) -> bool
    where
        F: FnOnce(&mut DrawCanvas<'_>),
    {
        if self.backend.is_none()
            && self.ensure_gpu().is_err() {
                return false;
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
                svg_cache: &b.svg_cache,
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
    pub svg_cache: &'a RefCell<HashMap<(u8, u32), ID2D1SvgDocument>>,
    pub dpi_scale: f32,
    pub is_morphing: bool,
}

#[allow(dead_code)]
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

    /// Pixel-snapped rounded border — aligns edges to physical pixels & insets radius by `stroke_w * 0.5` so strokes stay razor-sharp at 96 DPI!
    pub fn stroke_rr(&self, x: f32, y: f32, w: f32, h: f32, r: f32, stroke_w: f32, color: Rgba) {
        if color.a <= 0.001 || w <= 0.0 || h <= 0.0 || stroke_w <= 0.0 {
            return;
        }
        let half = stroke_w * 0.5;
        let (left, top, right, bottom, rad) = if !self.is_morphing {
            let px_l = self.snap_px(x);
            let px_t = self.snap_px(y);
            let px_r = self.snap_px(x + w);
            let px_b = self.snap_px(y + h);
            (
                px_l + half,
                px_t + half,
                (px_r - half).max(px_l + half + 0.5),
                (px_b - half).max(px_t + half + 0.5),
                (r - half).max(0.5),
            )
        } else {
            (
                x + half,
                y + half,
                (x + w - half).max(x + half + 0.5),
                (y + h - half).max(y + half + 0.5),
                (r - half).max(0.5),
            )
        };
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left, top, right, bottom },
            radiusX: rad,
            radiusY: rad,
        };
        unsafe {
            self.brush.SetColor(&color.to_d2d());
            self.ctx.DrawRoundedRectangle(&rr, self.brush, stroke_w, None);
        }
    }

    /// Zero-RAM horizontal linear gradient rounded fill (brushed aluminum sheen, fading optical glass strips).
    pub fn fill_linear_rr_horiz(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        stops: &[(f32, Rgba)],
    ) {
        if w <= 0.0 || h <= 0.0 || stops.len() < 2 {
            return;
        }
        let sx = self.snap_px(x);
        let sy = self.snap_px(y);
        let sw = self.snap_px(w).max(1.0);
        let sh = self.snap_px(h).max(1.0);
        let (stop_buf, stop_n) = to_stack_stops(stops);
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: D2D_POINT_2F { x: sx, y: sy },
            endPoint: D2D_POINT_2F { x: sx + sw, y: sy },
        };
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
            if let Ok(sc) = ID2D1RenderTarget::CreateGradientStopCollection(
                self.ctx,
                &stop_buf[..stop_n],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                if let Ok(lb) = ID2D1RenderTarget::CreateLinearGradientBrush(
                    self.ctx,
                    &props,
                    None,
                    &sc,
                ) {
                    self.ctx.FillRoundedRectangle(&rr, &lb);
                }
            }
        }
    }

    /// Zero-RAM fading horizontal hairline (0% alpha at ends -> peak color in middle — macOS Liquid Glass divider).
    pub fn draw_fading_hline(&self, x: f32, y: f32, w: f32, stroke_w: f32, color: Rgba) {
        if w <= 4.0 || color.a <= 0.002 || stroke_w <= 0.0 {
            return;
        }
        let sy = if stroke_w <= 1.25 && !self.is_morphing {
            self.snap_half_px(y)
        } else {
            y
        };
        let sx = self.snap_px(x);
        let sw = self.snap_px(w).max(1.0);
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: color.with_alpha(0.0).to_d2d(),
            },
            D2D1_GRADIENT_STOP {
                position: 0.16,
                color: color.to_d2d(),
            },
            D2D1_GRADIENT_STOP {
                position: 0.84,
                color: color.to_d2d(),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: color.with_alpha(0.0).to_d2d(),
            },
        ];
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: D2D_POINT_2F { x: sx, y: sy },
            endPoint: D2D_POINT_2F { x: sx + sw, y: sy },
        };
        unsafe {
            if let Ok(sc) = ID2D1RenderTarget::CreateGradientStopCollection(
                self.ctx,
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                if let Ok(lb) = ID2D1RenderTarget::CreateLinearGradientBrush(
                    self.ctx,
                    &props,
                    None,
                    &sc,
                ) {
                    self.ctx.DrawLine(
                        D2D_POINT_2F { x: sx, y: sy },
                        D2D_POINT_2F { x: sx + sw, y: sy },
                        &lb,
                        stroke_w,
                        None,
                    );
                }
            }
        }
    }

    /// Zero-RAM precision corner registration brackets (`⌜ ⌝ ⌞ ⌟`) for CNC / Synth Console cards & deck.
    #[allow(dead_code)]
    pub fn draw_corner_brackets(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        arm: f32,
        inset: f32,
        stroke_w: f32,
        color: Rgba,
    ) {
        if color.a <= 0.002 || w <= arm * 2.5 || h <= arm * 2.5 {
            return;
        }
        let l = x + inset;
        let t = y + inset;
        let r = x + w - inset;
        let b = y + h - inset;
        // Top-left
        self.draw_line(l, t, l + arm, t, stroke_w, color);
        self.draw_line(l, t, l, t + arm, stroke_w, color);
        // Top-right
        self.draw_line(r - arm, t, r, t, stroke_w, color);
        self.draw_line(r, t, r, t + arm, stroke_w, color);
        // Bottom-left
        self.draw_line(l, b, l + arm, b, stroke_w, color);
        self.draw_line(l, b - arm, l, b, stroke_w, color);
        // Bottom-right
        self.draw_line(r - arm, b, r, b, stroke_w, color);
        self.draw_line(r, b - arm, r, b, stroke_w, color);
    }

    /// Zero-RAM 24-segment tactical radial LED ring (Graphite Synth Console telemetry gauges).
    pub fn draw_segmented_ring(
        &self,
        cx: f32,
        cy: f32,
        r: f32,
        segments: usize,
        pct: f32,
        stroke_w: f32,
        lit_col: Rgba,
        unlit_col: Rgba,
        glow_col: Rgba,
    ) {
        if segments == 0 || r <= 2.0 {
            return;
        }
        let step = std::f32::consts::TAU / segments as f32;
        let gap = step * 0.34;
        let seg_sweep = (step - gap).max(0.04);
        let start0 = -std::f32::consts::FRAC_PI_2;
        let frac = (pct / 100.0).clamp(0.0, 1.0);
        let lit_f = frac * segments as f32;
        let lit_full = lit_f.floor() as usize;
        let lit_part = lit_f - lit_full as f32;

        for i in 0..segments {
            let a0 = start0 + i as f32 * step + gap * 0.5;
            let a1 = a0 + seg_sweep;
            let x0 = cx + r * a0.cos();
            let y0 = cy + r * a0.sin();
            let x1 = cx + r * a1.cos();
            let y1 = cy + r * a1.sin();
            if i < lit_full {
                if glow_col.a > 0.004 {
                    self.draw_line(x0, y0, x1, y1, stroke_w + 2.2, glow_col);
                }
                self.draw_line(x0, y0, x1, y1, stroke_w, lit_col);
            } else if i == lit_full && lit_part > 0.12 {
                let col = unlit_col.mix(lit_col, lit_part.clamp(0.25, 1.0));
                self.draw_line(x0, y0, x1, y1, stroke_w, col);
            } else {
                self.draw_line(x0, y0, x1, y1, stroke_w, unlit_col);
            }
        }
    }

    /// Zero-RAM Teenage Engineering / Braun machined studio faceplate micro-dot matrix (Graphite Console).
    #[allow(dead_code)]
    pub fn draw_dot_matrix(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        step: f32,
        dot_r: f32,
        dark_col: Rgba,
        hi_col: Rgba,
    ) {
        if step < 4.0 || w <= step || h <= step {
            return;
        }
        let cols = ((w - step) / step).floor() as i32;
        let rows = ((h - step) / step).floor() as i32;
        if cols <= 0 || rows <= 0 {
            return;
        }
        let x0 = x + (w - cols as f32 * step) * 0.5;
        let y0 = y + (h - rows as f32 * step) * 0.5;
        unsafe {
            if hi_col.a > 0.002 {
                self.brush.SetColor(&hi_col.to_d2d());
                for r_i in 0..=rows {
                    let py = y0 + r_i as f32 * step + 0.8;
                    for c_i in 0..=cols {
                        let px = x0 + c_i as f32 * step;
                        let el = D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: px, y: py },
                            radiusX: dot_r,
                            radiusY: dot_r,
                        };
                        self.ctx.FillEllipse(&el, self.brush);
                    }
                }
            }
            if dark_col.a > 0.002 {
                self.brush.SetColor(&dark_col.to_d2d());
                for r_i in 0..=rows {
                    let py = y0 + r_i as f32 * step;
                    for c_i in 0..=cols {
                        let px = x0 + c_i as f32 * step;
                        let el = D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: px, y: py },
                            radiusX: dot_r,
                            radiusY: dot_r,
                        };
                        self.ctx.FillEllipse(&el, self.brush);
                    }
                }
            }
        }
    }

    /// Zero-RAM transient Direct2D linear gradient rounded fill (optical glass, brushed metal, recessed bays).
    pub fn fill_linear_rr(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        diagonal: bool,
        stops: &[(f32, Rgba)],
    ) {
        if w <= 0.0 || h <= 0.0 || stops.len() < 2 {
            return;
        }
        let sx = self.snap_px(x);
        let sy = self.snap_px(y);
        let sw = self.snap_px(w).max(1.0);
        let sh = self.snap_px(h).max(1.0);
        let (stop_buf, stop_n) = to_stack_stops(stops);
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: D2D_POINT_2F { x: sx, y: sy },
            endPoint: if diagonal {
                D2D_POINT_2F { x: sx + sw, y: sy + sh }
            } else {
                D2D_POINT_2F { x: sx, y: sy + sh }
            },
        };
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
            if let Ok(sc) = ID2D1RenderTarget::CreateGradientStopCollection(
                self.ctx,
                &stop_buf[..stop_n],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                if let Ok(lb) = ID2D1RenderTarget::CreateLinearGradientBrush(
                    self.ctx,
                    &props,
                    None,
                    &sc,
                ) {
                    self.ctx.FillRoundedRectangle(&rr, &lb);
                }
            }
        }
    }

    /// Zero-RAM pixel-snapped linear gradient rounded border (macOS 3-stop Fresnel lens rim & machined metallic chamfers).
    pub fn stroke_linear_rr(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        stroke_w: f32,
        diagonal: bool,
        stops: &[(f32, Rgba)],
    ) {
        if w <= 0.0 || h <= 0.0 || stroke_w <= 0.0 || stops.len() < 2 {
            return;
        }
        let half = stroke_w * 0.5;
        let (left, top, right, bottom, rad) = if !self.is_morphing {
            let px_l = self.snap_px(x);
            let px_t = self.snap_px(y);
            let px_r = self.snap_px(x + w);
            let px_b = self.snap_px(y + h);
            (
                px_l + half,
                px_t + half,
                (px_r - half).max(px_l + half + 0.5),
                (px_b - half).max(px_t + half + 0.5),
                (r - half).max(0.5),
            )
        } else {
            (
                x + half,
                y + half,
                (x + w - half).max(x + half + 0.5),
                (y + h - half).max(y + half + 0.5),
                (r - half).max(0.5),
            )
        };
        let (stop_buf, stop_n) = to_stack_stops(stops);
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: D2D_POINT_2F { x: left, y: top },
            endPoint: if diagonal {
                D2D_POINT_2F { x: right, y: bottom }
            } else {
                D2D_POINT_2F { x: left, y: bottom }
            },
        };
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left, top, right, bottom },
            radiusX: rad,
            radiusY: rad,
        };
        unsafe {
            if let Ok(sc) = ID2D1RenderTarget::CreateGradientStopCollection(
                self.ctx,
                &stop_buf[..stop_n],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                if let Ok(lb) = ID2D1RenderTarget::CreateLinearGradientBrush(
                    self.ctx,
                    &props,
                    None,
                    &sc,
                ) {
                    self.ctx.DrawRoundedRectangle(&rr, &lb, stroke_w, None);
                }
            }
        }
    }

    /// Vertical/diagonal linear-gradient fill for hardware Bezel Notch silhouette (squircle concave shoulders).
    pub fn fill_linear_bezel_notch(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        bottom_r: f32,
        ear: f32,
        diagonal: bool,
        stops: &[(f32, Rgba)],
    ) {
        if w <= 4.0 || h <= 4.0 || stops.len() < 2 {
            return;
        }
        let d2d_base: ID2D1Factory = self.factory.clone().into();
        let Ok(geo) = build_bezel_path_on_factory(&d2d_base, x, y, w, h, bottom_r, ear, 0.0, true)
        else {
            return;
        };
        let e = ear.max(0.0).min(h * 0.44);
        let (stop_buf, stop_n) = to_stack_stops(stops);
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: D2D_POINT_2F { x: x - e, y },
            endPoint: if diagonal {
                D2D_POINT_2F { x: x + w + e, y: y + h }
            } else {
                D2D_POINT_2F { x: x - e, y: y + h }
            },
        };
        unsafe {
            if let Ok(sc) = ID2D1RenderTarget::CreateGradientStopCollection(
                self.ctx,
                &stop_buf[..stop_n],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                if let Ok(lb) = ID2D1RenderTarget::CreateLinearGradientBrush(
                    self.ctx,
                    &props,
                    None,
                    &sc,
                ) {
                    self.ctx.FillGeometry(&geo, &lb, None);
                }
            }
        }
    }

    /// Horizontal linear-gradient fill for Bezel Notch (lets Graphite brushed titanium light-sweep flow uninterrupted through concave ears!).
    pub fn fill_linear_bezel_notch_horiz(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        bottom_r: f32,
        ear: f32,
        stops: &[(f32, Rgba)],
    ) {
        if w <= 4.0 || h <= 4.0 || stops.len() < 2 {
            return;
        }
        let d2d_base: ID2D1Factory = self.factory.clone().into();
        let Ok(geo) = build_bezel_path_on_factory(&d2d_base, x, y, w, h, bottom_r, ear, 0.0, true)
        else {
            return;
        };
        let e = ear.max(0.0).min(h * 0.44);
        let (stop_buf, stop_n) = to_stack_stops(stops);
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: D2D_POINT_2F { x: x - e, y },
            endPoint: D2D_POINT_2F { x: x + w + e, y },
        };
        unsafe {
            if let Ok(sc) = ID2D1RenderTarget::CreateGradientStopCollection(
                self.ctx,
                &stop_buf[..stop_n],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                if let Ok(lb) = ID2D1RenderTarget::CreateLinearGradientBrush(
                    self.ctx,
                    &props,
                    None,
                    &sc,
                ) {
                    self.ctx.FillGeometry(&geo, &lb, None);
                }
            }
        }
    }

    /// Hardware-notch silhouette flush to top bezel (`y = 0`) with smooth squircle concave top shoulders & rounded bottom corners!
    pub fn fill_bezel_notch(&self, x: f32, y: f32, w: f32, h: f32, bottom_r: f32, ear: f32, color: Rgba) {
        if color.a <= 0.001 || w <= 4.0 || h <= 4.0 {
            return;
        }
        let d2d_base: ID2D1Factory = self.factory.clone().into();
        let Ok(geo) = build_bezel_path_on_factory(&d2d_base, x, y, w, h, bottom_r, ear, 0.0, true)
        else {
            return;
        };
        unsafe {
            self.brush.SetColor(&color.to_d2d());
            self.ctx.FillGeometry(&geo, self.brush, None);
        }
    }

    #[allow(dead_code)]
    pub fn stroke_bezel_notch(&self, x: f32, y: f32, w: f32, h: f32, bottom_r: f32, ear: f32, stroke_w: f32, color: Rgba) {
        if color.a <= 0.001 || w <= 4.0 || h <= 4.0 || stroke_w <= 0.0 {
            return;
        }
        let d2d_base: ID2D1Factory = self.factory.clone().into();
        let Ok(geo) = build_bezel_path_on_factory(
            &d2d_base,
            x,
            y,
            w,
            h,
            bottom_r,
            ear,
            stroke_w * 0.5,
            false,
        ) else {
            return;
        };
        unsafe {
            self.brush.SetColor(&color.to_d2d());
            self.ctx.DrawGeometry(&geo, self.brush, stroke_w, self.round_stroke);
        }
    }

    /// Inset gradient-lit open U-shaped rim for Bezel Notch (never clips at `y=0` or `y+h` even at 2.0px Crisp!).
    pub fn stroke_linear_bezel_notch(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        bottom_r: f32,
        ear: f32,
        stroke_w: f32,
        diagonal: bool,
        stops: &[(f32, Rgba)],
    ) {
        if w <= 4.0 || h <= 4.0 || stroke_w <= 0.0 || stops.len() < 2 {
            return;
        }
        let d2d_base: ID2D1Factory = self.factory.clone().into();
        let Ok(geo) = build_bezel_path_on_factory(
            &d2d_base,
            x,
            y,
            w,
            h,
            bottom_r,
            ear,
            stroke_w * 0.5,
            false,
        ) else {
            return;
        };
        let e = ear.max(0.0).min(h * 0.44);
        let (stop_buf, stop_n) = to_stack_stops(stops);
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: D2D_POINT_2F { x: x - e, y },
            endPoint: if diagonal {
                D2D_POINT_2F { x: x + w + e, y: y + h }
            } else {
                D2D_POINT_2F { x: x - e, y: y + h }
            },
        };
        unsafe {
            if let Ok(sc) = ID2D1RenderTarget::CreateGradientStopCollection(
                self.ctx,
                &stop_buf[..stop_n],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                if let Ok(lb) = self.ctx.CreateLinearGradientBrush(&props, None, &sc) {
                    self.ctx.DrawGeometry(&geo, &lb, stroke_w, self.round_stroke);
                }
            }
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

    /// Zero-RAM-footprint transient Direct2D radial gradient disc (recessed watch face & ambient glow).
    pub fn fill_radial_circle(&self, cx: f32, cy: f32, r: f32, center_col: Rgba, edge_col: Rgba) {
        if (center_col.a <= 0.001 && edge_col.a <= 0.001) || r <= 0.5 {
            return;
        }
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: center_col.to_d2d(),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: edge_col.to_d2d(),
            },
        ];
        let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: D2D_POINT_2F { x: cx, y: cy },
            gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
            radiusX: r,
            radiusY: r,
        };
        let el = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            if let Ok(sc) = ID2D1RenderTarget::CreateGradientStopCollection(
                self.ctx,
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                if let Ok(rb) = self.ctx.CreateRadialGradientBrush(&props, None, &sc) {
                    self.ctx.FillEllipse(&el, &rb);
                }
            }
        }
    }

    /// Zero-PushLayer radial glow strictly clipped by GPU to a rounded rectangle (ZERO square corner bleed!).
    pub fn fill_radial_rr(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        corner_r: f32,
        cx: f32,
        cy: f32,
        glow_r: f32,
        center_col: Rgba,
        edge_col: Rgba,
    ) {
        if (center_col.a <= 0.001 && edge_col.a <= 0.001) || w <= 1.0 || h <= 1.0 || glow_r <= 0.5 {
            return;
        }
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: center_col.to_d2d(),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: edge_col.to_d2d(),
            },
        ];
        let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: D2D_POINT_2F { x: cx, y: cy },
            gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
            radiusX: glow_r,
            radiusY: glow_r,
        };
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
            radiusX: corner_r,
            radiusY: corner_r,
        };
        unsafe {
            if let Ok(sc) = ID2D1RenderTarget::CreateGradientStopCollection(
                self.ctx,
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                if let Ok(rb) = self.ctx.CreateRadialGradientBrush(&props, None, &sc) {
                    self.ctx.FillRoundedRectangle(&rr, &rb);
                }
            }
        }
    }

    pub fn draw_dashed_line(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        dash: f32,
        gap: f32,
        stroke_w: f32,
        color: Rgba,
    ) {
        if color.a <= 0.001 || dash <= 0.5 {
            return;
        }
        let dx = x1 - x0;
        let dy = y1 - y0;
        let dist = dx.hypot(dy);
        if dist < 0.5 {
            return;
        }
        let ux = dx / dist;
        let uy = dy / dist;
        let step = (dash + gap.max(0.5)).max(1.0);
        let mut t = 0.0_f32;
        while t < dist {
            let t_end = (t + dash).min(dist);
            self.draw_line(
                x0 + ux * t,
                y0 + uy * t,
                x0 + ux * t_end,
                y0 + uy * t_end,
                stroke_w,
                color,
            );
            t += step;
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
        let segments = 96;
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
        let segments = ((sweep_rad.abs() / std::f32::consts::TAU) * 64.0)
            .ceil()
            .clamp(8.0, 64.0) as usize;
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
            if gpu.avg_lum < 56 {
                // Soft luminous halo behind very dark crests (e.g., Juventus, Spurs, Newcastle) on OLED/Velvet
                let cx = sx + ss * 0.5;
                let cy = sy + ss * 0.5;
                self.fill_circle(cx, cy, ss * 0.54, Rgba::hex(0xFFFFFF, 0.14 * alpha));
            }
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

    /// Editorial tracked text (positive tracking for eyebrows, negative tracking for Display hero clocks!)
    /// Applies BiDi, tabular/case/kerning typography, and symmetric leading/trailing spacing so centered labels stay dead-center!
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
            let _ = layout.SetReadingDirection(if Self::is_rtl_text(text) {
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
            if tracking_px.abs() > 0.01 && wide.len() > 1 {
                if let Ok(layout1) = layout.cast::<IDWriteTextLayout1>() {
                    let half = tracking_px * 0.5;
                    let _ = layout1.SetCharacterSpacing(
                        half,
                        half,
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

    /// Clean multi-line wrapped text with clip, tabular/kerning typography & optional ellipsis.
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

    pub fn set_scale_about(&self, pivot_x: f32, pivot_y: f32, sx: f32, sy: f32) {
        let m = Matrix3x2 {
            M11: sx,
            M12: 0.0,
            M21: 0.0,
            M22: sy,
            M31: pivot_x - pivot_x * sx,
            M32: pivot_y - pivot_y * sy,
        };
        unsafe {
            self.ctx.SetTransform(&m);
        }
    }

    pub fn reset_transform(&self) {
        let id = Matrix3x2 {
            M11: 1.0,
            M12: 0.0,
            M21: 0.0,
            M22: 1.0,
            M31: 0.0,
            M32: 0.0,
        };
        unsafe {
            self.ctx.SetTransform(&id);
        }
    }

    #[allow(dead_code)]
    pub fn size_dip(&self) -> D2D_SIZE_F {
        unsafe { self.ctx.GetSize() }
    }

    /// Renders a crisp GPU-cached 24x24 Lucide-style SVG icon centered at `(cx, cy)` with size `size` DIPs.
    pub fn draw_svg_icon(&self, icon: SvgIcon, cx: f32, cy: f32, size: f32, color: Rgba) {
        if color.a <= 0.004 || size <= 1.0 {
            return;
        }
        let Ok(ctx5) = self.ctx.cast::<ID2D1DeviceContext5>() else {
            return;
        };
        let r = (color.r.clamp(0.0, 1.0) * 255.0).round() as u32;
        let g = (color.g.clamp(0.0, 1.0) * 255.0).round() as u32;
        let b = (color.b.clamp(0.0, 1.0) * 255.0).round() as u32;
        let a_q = (color.a.clamp(0.0, 1.0) * 32.0).round() as u32;
        let col_key = (r << 24) | (g << 16) | (b << 8) | a_q;
        let key = (icon as u8, col_key);

        let doc = {
            let mut cache = self.svg_cache.borrow_mut();
            if let Some(d) = cache.get(&key) {
                Some(d.clone())
            } else {
                if cache.len() > 512 {
                    cache.clear();
                }
                let hex = format!("#{r:02X}{g:02X}{b:02X}");
                let svg_str = icon.build_svg(&hex, a_q as f32 / 32.0);
                let bytes = svg_str.as_bytes();
                let created = unsafe {
                    SHCreateMemStream(Some(bytes)).and_then(|stream| {
                        ctx5.CreateSvgDocument(
                            &stream,
                            D2D_SIZE_F {
                                width: 24.0,
                                height: 24.0,
                            },
                        )
                        .ok()
                    })
                };
                if let Some(ref d) = created {
                    cache.insert(key, d.clone());
                }
                created
            }
        };

        let Some(doc) = doc else {
            return;
        };

        let x = self.snap_px(cx - size * 0.5);
        let y = self.snap_px(cy - size * 0.5);
        let sc = size / 24.0;
        unsafe {
            let mut prev = Matrix3x2::default();
            self.ctx.GetTransform(&mut prev);
            let local = Matrix3x2 {
                M11: sc,
                M12: 0.0,
                M21: 0.0,
                M22: sc,
                M31: x,
                M32: y,
            };
            // Combine local * prev (column-vector row-major Direct2D order: local first, then prev)
            let combined = Matrix3x2 {
                M11: local.M11 * prev.M11 + local.M12 * prev.M21,
                M12: local.M11 * prev.M12 + local.M12 * prev.M22,
                M21: local.M21 * prev.M11 + local.M22 * prev.M21,
                M22: local.M21 * prev.M12 + local.M22 * prev.M22,
                M31: local.M31 * prev.M11 + local.M32 * prev.M21 + prev.M31,
                M32: local.M31 * prev.M12 + local.M32 * prev.M22 + prev.M32,
            };
            self.ctx.SetTransform(&combined);
            ctx5.DrawSvgDocument(&doc);
            self.ctx.SetTransform(&prev);
        }
    }

    /// PixelPerch-inspired plush horizontal slider: crisp rounded track + vibrant accent fill + pure-white circular thumb.
    pub fn draw_velvet_slider(
        &self,
        x: f32,
        cy: f32,
        w: f32,
        frac: f32,
        accent: Rgba,
        track: Rgba,
        hovered: bool,
        alpha: f32,
    ) {
        if w <= 8.0 || alpha <= 0.005 {
            return;
        }
        let f = frac.clamp(0.0, 1.0);
        let th = 4.5_f32;
        let ty = cy - th * 0.5;
        let tr = th * 0.5;
        self.fill_rr(x, ty, w, th, tr, track.fade(alpha));

        let fill_w = (w * f).max(0.0);
        if fill_w > 1.0 {
            self.fill_rr(x, ty, fill_w.max(th), th, tr, accent.fade(alpha));
        }

        let kr = if hovered { 7.6 } else { 6.8 };
        let kx = (x + fill_w).clamp(x + kr * 0.65, x + w - kr * 0.65);
        // Soft drop shadow behind crisp pure-white circular thumb
        self.fill_circle(kx, cy + 1.1, kr + 0.6, Rgba::hex(0x000000, 0.28 * alpha));
        self.fill_circle(kx, cy, kr, Rgba::hex(0xFFFFFF, 0.98 * alpha));
    }

    /// Signature animated squiggly/wavy media seekbar (Material 3 / PixelPerch style):
    /// animated sine wave for played region, crisp vertical white thumb pill, clean straight track for unplayed region.
    pub fn draw_wavy_seekbar(
        &self,
        x: f32,
        cy: f32,
        w: f32,
        frac: f32,
        phase: f32,
        wave_amp: f32,
        accent: Rgba,
        track: Rgba,
        hovered: bool,
        alpha: f32,
    ) {
        if w <= 16.0 || alpha <= 0.005 {
            return;
        }
        let f = frac.clamp(0.0, 1.0);
        let thumb_x = x + w * f;
        let gap = 5.5_f32;

        // 1. Unplayed straight track (right of thumb)
        let right_x0 = (thumb_x + gap).min(x + w);
        let right_w = (x + w - right_x0).max(0.0);
        if right_w > 2.0 {
            self.fill_rr(right_x0, cy - 1.4, right_w, 2.8, 1.4, track.fade(alpha));
        }

        // 2. Played region: smooth sine wave when playing (or flat bar when paused)
        let left_end = (thumb_x - gap).max(x);
        let left_w = (left_end - x).max(0.0);
        if left_w > 2.0 {
            let amp = wave_amp.clamp(0.0, 3.6);
            if amp <= 0.15 {
                self.fill_rr(x, cy - 1.4, left_w, 2.8, 1.4, accent.fade(alpha));
            } else {
                unsafe {
                    if let Ok(path) = self.factory.CreatePathGeometry() {
                        if let Ok(sink) = path.Open() {
                            let step = 2.0_f32;
                            let steps = ((left_w / step).ceil() as usize).clamp(2, 320);
                            let wavelength = 17.5_f32;
                            let k = std::f32::consts::TAU / wavelength;
                            for i in 0..=steps {
                                let t = i as f32 / steps as f32;
                                let px = x + t * left_w;
                                // Gentle taper at the exact endpoints so caps meet cleanly
                                let edge_fade = ((px - x) / 6.0).min((left_end - px) / 6.0).clamp(0.0, 1.0);
                                let py = cy + (px * k - phase).sin() * amp * edge_fade;
                                let pt = D2D_POINT_2F { x: px, y: py };
                                if i == 0 {
                                    sink.BeginFigure(pt, D2D1_FIGURE_BEGIN_HOLLOW);
                                } else {
                                    sink.AddLine(pt);
                                }
                            }
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                            if sink.Close().is_ok() {
                                self.brush.SetColor(&accent.fade(alpha).to_d2d());
                                self.ctx.DrawGeometry(
                                    &path,
                                    self.brush,
                                    2.7,
                                    self.round_stroke,
                                );
                            }
                        }
                    }
                }
            }
        }

        // 3. Crisp vertical pure-white thumb pill
        let tw = if hovered { 4.2 } else { 3.4 };
        let th = if hovered { 16.5 } else { 14.5 };
        self.fill_rr(
            thumb_x - tw * 0.5,
            cy - th * 0.5 + 0.8,
            tw,
            th,
            tw * 0.5,
            Rgba::hex(0x000000, 0.28 * alpha),
        );
        self.fill_rr(
            thumb_x - tw * 0.5,
            cy - th * 0.5,
            tw,
            th,
            tw * 0.5,
            Rgba::hex(0xFFFFFF, 0.98 * alpha),
        );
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
