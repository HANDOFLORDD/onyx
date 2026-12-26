//! Headless 2x HiDPI Direct2D -> PNG snapshot renderer for visual UI design audits.
//!
//! Renders any Onyx theme, accent, corner style, and tab offscreen with ZERO Win32 windows,
//! including real Direct2D `Saturation(2.15) -> GaussianBlur(15.5)` backdrop vibrancy over a
//! realistic macOS-style desktop wallpaper gradient so `LiquidGlass` refraction is 100% faithful.

use crate::audio::AudioEngine;
use crate::compositor::{
    build_bezel_path_on_factory, DrawCanvas, FontAtlas, GpuSportLogo, CLSID_D2D1_GAUSSIAN_BLUR,
    CLSID_D2D1_SATURATION,
};
use crate::config::{
    bezel_ear_radius, AccentId, CornerStyle, IdleStyle, NotchScale, OnyxConfig, TabId, ThemeId,
};
use crate::focus::FocusEngine;
use crate::media::{MediaSnapshot, SessionSummary};
use crate::sport::SportSnapshot;
use crate::system::SystemSnapshot;
use crate::theme::{Rgba, ThemePalette};
use crate::ui::{compute_tab_rect, render_notch_frame, NotchVisualMode, UiFrameInput};
use crate::vault::VaultEngine;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use windows::core::{Interface, HSTRING};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::GENERIC_WRITE;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Bitmap1, ID2D1BitmapBrush, ID2D1Device,
    ID2D1DeviceContext, ID2D1Factory, ID2D1Factory1, ID2D1Geometry, ID2D1Image,
    ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_BRUSH_PROPERTIES, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES, D2D1_BITMAP_PROPERTIES1, D2D1_CAP_STYLE_ROUND,
    D2D1_DEBUG_LEVEL_NONE, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_OPTIONS, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_GAMMA_2_2, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LAYER_OPTIONS1_NONE,
    D2D1_LAYER_PARAMETERS1, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_LINE_JOIN_ROUND,
    D2D1_MAP_OPTIONS_READ, D2D1_PROPERTY_TYPE_ENUM, D2D1_PROPERTY_TYPE_FLOAT,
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
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED, DWRITE_PIXEL_GEOMETRY_FLAT,
    DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
    IWICImagingFactory, WICBitmapEncoderNoCache,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};

#[derive(Clone, Copy)]
enum SnapshotView {
    Media,
    Focus,
    System,
    Settings,
    PillIdle,
    PillMuted,
}

impl SnapshotView {
    fn slug(self) -> &'static str {
        match self {
            Self::Media => "media",
            Self::Focus => "focus",
            Self::System => "system",
            Self::Settings => "settings",
            Self::PillIdle => "pill_idle",
            Self::PillMuted => "pill_muted",
        }
    }

    fn all() -> &'static [SnapshotView] {
        &[
            Self::Media,
            Self::Focus,
            Self::System,
            Self::Settings,
            Self::PillIdle,
            Self::PillMuted,
        ]
    }
}

struct HeadlessRenderer {
    _d3d_device: ID3D11Device,
    d2d_factory: ID2D1Factory1,
    _d2d_device: ID2D1Device,
    d2d_ctx: ID2D1DeviceContext,
    brush: ID2D1SolidColorBrush,
    round_stroke: Option<ID2D1StrokeStyle>,
    dwrite: IDWriteFactory,
    fonts: FontAtlas,
    wic: IWICImagingFactory,
    art_brush: Option<ID2D1BitmapBrush>,
    art_size_px: (u32, u32),
    art_mini_brush: Option<ID2D1BitmapBrush>,
    art_mini_size_px: (u32, u32),
    logo_bitmaps: HashMap<String, GpuSportLogo>,
    app_icon_bitmaps: HashMap<String, ID2D1Bitmap>,
    dpi: f32,
}

impl HeadlessRenderer {
    fn new(dpi: f32) -> windows::core::Result<Self> {
        unsafe {
            let feature_levels = [D3D_FEATURE_LEVEL_11_0];
            let mut d3d_dev: Option<ID3D11Device> = None;
            let warp = D3D11CreateDevice(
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
            if warp.is_err() || d3d_dev.is_none() {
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
            d2d_ctx.SetDpi(dpi, dpi);
            d2d_ctx.SetUnitMode(D2D1_UNIT_MODE_DIPS);

            let brush =
                d2d_ctx.CreateSolidColorBrush(&Rgba::new(1.0, 1.0, 1.0, 1.0).to_d2d(), None)?;
            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                ..Default::default()
            };
            let round_stroke =
                ID2D1Factory::CreateStrokeStyle(&d2d_factory, &stroke_props, None).ok();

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
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;

            let (art_brush, art_size_px) = Self::build_mock_album_art(&d2d_ctx, 160, 160)?;
            let (art_mini_brush, art_mini_size_px) = Self::build_mock_album_art(&d2d_ctx, 48, 48)?;

            Ok(Self {
                _d3d_device: d3d_device,
                d2d_factory,
                _d2d_device: d2d_device,
                d2d_ctx,
                brush,
                round_stroke,
                dwrite,
                fonts,
                wic,
                art_brush: Some(art_brush),
                art_size_px,
                art_mini_brush: Some(art_mini_brush),
                art_mini_size_px,
                logo_bitmaps: HashMap::new(),
                app_icon_bitmaps: HashMap::new(),
                dpi,
            })
        }
    }

    /// Procedural high-contrast studio album artwork (warm dusk horizon + luminous rings)
    /// so Media snapshots display crisp, realistic artwork without external asset downloads.
    unsafe fn build_mock_album_art(
        ctx: &ID2D1DeviceContext,
        w: u32,
        h: u32,
    ) -> windows::core::Result<(ID2D1BitmapBrush, (u32, u32))> {
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let wf = w as f32;
        let hf = h as f32;
        for y in 0..h {
            let v = y as f32 / hf;
            for x in 0..w {
                let u = x as f32 / wf;
                // Rich indigo-twilight to coral-amber studio cover gradient
                let mut r = 0.08 + 0.72 * v.powf(1.35) + 0.14 * (1.0 - u);
                let mut g = 0.10 + 0.34 * (v * (1.0 - v) * 4.0) + 0.18 * u * (1.0 - v);
                let mut b = 0.26 + 0.56 * (1.0 - v).powf(1.1) + 0.12 * u;

                // Crisp luminous solar orb in upper-center
                let dx = u - 0.52;
                let dy = v - 0.44;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist < 0.24 {
                    let glow = ((0.24 - dist) / 0.24).powf(0.55);
                    r = r * (1.0 - glow) + 1.00 * glow;
                    g = g * (1.0 - glow) + 0.74 * glow;
                    b = b * (1.0 - glow) + 0.38 * glow;
                } else if dist < 0.42 {
                    let halo = ((0.42 - dist) / 0.18).powf(2.0) * 0.38;
                    r += 0.95 * halo;
                    g += 0.42 * halo;
                    b += 0.25 * halo;
                }

                // Subtle dark silhouette ridge along bottom quarter
                let ridge = 0.72 + 0.06 * (u * 9.0).sin() + 0.03 * (u * 21.0).cos();
                if v > ridge {
                    let d = ((v - ridge) * 14.0).clamp(0.0, 1.0);
                    r *= 1.0 - 0.82 * d;
                    g *= 1.0 - 0.82 * d;
                    b *= 1.0 - 0.76 * d;
                }

                let idx = ((y * w + x) * 4) as usize;
                pixels[idx] = (b.clamp(0.0, 1.0) * 255.0) as u8;
                pixels[idx + 1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
                pixels[idx + 2] = (r.clamp(0.0, 1.0) * 255.0) as u8;
                pixels[idx + 3] = 255;
            }
        }
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let bmp: ID2D1Bitmap = ID2D1RenderTarget::CreateBitmap(
            ctx,
            D2D_SIZE_U {
                width: w,
                height: h,
            },
            Some(pixels.as_ptr() as *const _),
            w * 4,
            &props,
        )?;
        let brush_props = D2D1_BITMAP_BRUSH_PROPERTIES {
            extendModeX: D2D1_EXTEND_MODE_CLAMP,
            extendModeY: D2D1_EXTEND_MODE_CLAMP,
            interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
        };
        let brush = ID2D1RenderTarget::CreateBitmapBrush(ctx, Some(&bmp), Some(&brush_props), None)?;
        Ok((brush, (w, h)))
    }

    /// Paints either a rich macOS twilight aurora wallpaper or a flat dark Windows app backdrop (`#14161A`)
    /// so LiquidGlass can be verified honestly over BOTH colorful wallpapers AND dark Brave/IDE titlebars.
    unsafe fn paint_desktop_wallpaper(&self, w: f32, h: f32, dark_window: bool) -> windows::core::Result<()> {
        if dark_window {
            self.brush.SetColor(&Rgba::hex(0x13151A, 1.0).to_d2d());
            self.d2d_ctx.FillRectangle(
                &D2D_RECT_F {
                    left: 0.0,
                    top: 0.0,
                    right: w,
                    bottom: h,
                },
                &self.brush,
            );
            // Subtle browser/IDE top titlebar divider so blur refraction has a real edge
            self.brush.SetColor(&Rgba::hex(0x1D2028, 1.0).to_d2d());
            self.d2d_ctx.FillRectangle(
                &D2D_RECT_F {
                    left: 0.0,
                    top: 0.0,
                    right: w,
                    bottom: 38.0,
                },
                &self.brush,
            );
            return Ok(());
        }
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: Rgba::hex(0x0B1020, 1.0).to_d2d(),
            },
            D2D1_GRADIENT_STOP {
                position: 0.42,
                color: Rgba::hex(0x162447, 1.0).to_d2d(),
            },
            D2D1_GRADIENT_STOP {
                position: 0.78,
                color: Rgba::hex(0x1E3A5F, 1.0).to_d2d(),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: Rgba::hex(0x0F172A, 1.0).to_d2d(),
            },
        ];
        let sc = ID2D1RenderTarget::CreateGradientStopCollection(
            &self.d2d_ctx,
            &stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        )?;
        let lb = ID2D1RenderTarget::CreateLinearGradientBrush(
            &self.d2d_ctx,
            &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F { x: 0.0, y: 0.0 },
                endPoint: D2D_POINT_2F { x: w, y: h },
            },
            None,
            &sc,
        )?;
        self.d2d_ctx.FillRectangle(
            &D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: w,
                bottom: h,
            },
            &lb,
        );

        // Luminous aurora color blooms behind the notch so LiquidGlass vibrancy & blur clearly show refraction
        let blooms: [(f32, f32, f32, f32, u32, f32); 3] = [
            (w * 0.24, h * 0.38, w * 0.34, h * 0.56, 0x38BDF8, 0.52), // Sapphire cyan wave
            (w * 0.76, h * 0.32, w * 0.32, h * 0.52, 0xF97316, 0.42), // Warm sunset amber wave
            (w * 0.52, h * 0.78, w * 0.36, h * 0.45, 0x8B5CF6, 0.38), // Deep violet glow
        ];
        for (cx, cy, rx, ry, hex, alpha) in blooms {
            let bstops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: Rgba::hex(hex, alpha).to_d2d(),
                },
                D2D1_GRADIENT_STOP {
                    position: 0.55,
                    color: Rgba::hex(hex, alpha * 0.32).to_d2d(),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: Rgba::hex(hex, 0.0).to_d2d(),
                },
            ];
            let bsc = ID2D1RenderTarget::CreateGradientStopCollection(
                &self.d2d_ctx,
                &bstops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            let rb = ID2D1RenderTarget::CreateRadialGradientBrush(
                &self.d2d_ctx,
                &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                    center: D2D_POINT_2F { x: cx, y: cy },
                    gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                    radiusX: rx,
                    radiusY: ry,
                },
                None,
                &bsc,
            )?;
            self.d2d_ctx.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: rx,
                    radiusY: ry,
                },
                &rb,
            );
        }
        Ok(())
    }

    fn render_to_png(
        &self,
        out_path: &Path,
        canvas_w: f32,
        canvas_h: f32,
        cfg: &OnyxConfig,
        pal: &ThemePalette,
        view: SnapshotView,
        dark_window: bool,
    ) -> windows::core::Result<()> {
        let scale = self.dpi / 96.0;
        let width_px = (canvas_w * scale).round() as u32;
        let height_px = (canvas_h * scale).round() as u32;

        let is_expanded = !matches!(view, SnapshotView::PillIdle | SnapshotView::PillMuted);
        let scale_h_off: f32 = match cfg.scale {
            NotchScale::Compact => -3.0,
            NotchScale::Standard => 0.0,
            NotchScale::Wide => 3.0,
        };
        let bezel_h_add: f32 = if cfg.corner_style.is_bezel_merged() { 2.0 } else { 0.0 };
        let (notch_w, notch_h) = if is_expanded {
            cfg.scale.expanded_size()
        } else {
            let pill_h = (31.0 + scale_h_off + bezel_h_add).max(28.0);
            let f = cfg.scale.idle_width_factor();
            let mic_extra = if matches!(view, SnapshotView::PillMuted) { 28.0 } else { 0.0 };
            let caff_extra = if matches!(view, SnapshotView::PillMuted) { 24.0 } else { 0.0 };
            ((116.0 * f + mic_extra + caff_extra).round(), pill_h)
        };
        let expand_t = if is_expanded { 1.0 } else { 0.0 };
        let nx = ((canvas_w - notch_w) * 0.5).round();
        let ny = if cfg.corner_style.is_bezel_merged() {
            0.0
        } else {
            ((canvas_h - notch_h) * 0.5).round()
        };
        let radius = if is_expanded {
            cfg.corner_style.expanded_radius()
        } else {
            cfg.corner_style.collapsed_radius(notch_h)
        };
        let ear = if cfg.corner_style.is_bezel_merged() {
            bezel_ear_radius(notch_h, expand_t)
        } else {
            0.0
        };

        let active_tab = match view {
            SnapshotView::Media => TabId::Media,
            SnapshotView::Focus => TabId::Focus,
            SnapshotView::System => TabId::System,
            SnapshotView::Settings => TabId::Settings,
            SnapshotView::PillIdle | SnapshotView::PillMuted => TabId::Media,
        };
        let (tab_ind_x, tab_ind_w) = compute_tab_rect(cfg, notch_w, active_tab).unwrap_or((12.0, 52.0));

        let mode = match view {
            SnapshotView::PillIdle => NotchVisualMode::Idle,
            SnapshotView::PillMuted => NotchVisualMode::Idle,
            _ => NotchVisualMode::Expanded,
        };

        let mic_muted = matches!(view, SnapshotView::PillMuted);
        let audio = AudioEngine::mock_for_snapshot(mic_muted);
        let mut focus = FocusEngine::mock_for_snapshot();
        if matches!(view, SnapshotView::PillIdle | SnapshotView::PillMuted) {
            focus.running = false;
            focus.remaining_secs = focus.duration_secs;
        }
        let vault = VaultEngine::mock_for_snapshot();
        let sport = SportSnapshot::default();
        let media = MediaSnapshot {
            has_session: true,
            is_playing: true,
            is_audible: true,
            is_app_muted: false,
            is_video: false,
            is_pinned: false,
            is_fallback: false,
            title: "Midnight City (Remastered)".to_string(),
            artist: "M83 — Hurry Up, We're Dreaming".to_string(),
            album: "Hurry Up, We're Dreaming".to_string(),
            source: "Spotify".to_string(),
            source_key: "spotify.exe".to_string(),
            source_icon: None,
            session_id: "spotify".to_string(),
            session_count: 2,
            session_index: 0,
            sessions: vec![
                SessionSummary {
                    id: "spotify".to_string(),
                    source: "Spotify".to_string(),
                    source_key: "spotify.exe".to_string(),
                    title: "Midnight City (Remastered)".to_string(),
                    is_playing: true,
                    is_audible: true,
                    is_pinned: false,
                    is_fallback: false,
                },
                SessionSummary {
                    id: "brave".to_string(),
                    source: "Brave".to_string(),
                    source_key: "brave.exe".to_string(),
                    title: "Designing Liquid Glass in Rust".to_string(),
                    is_playing: false,
                    is_audible: false,
                    is_pinned: false,
                    is_fallback: false,
                },
            ],
            position_secs: 148.0,
            duration_secs: 243.0,
            playback_rate: 1.0,
            can_play_pause: true,
            can_prev: true,
            can_next: true,
            can_seek: true,
            is_live_stream: false,
            timeline_updated_at: Some(Instant::now()),
            art_bgra: None,
            art_mini_bgra: None,
            art_aspect: 1.0,
            art_version: 1,
            art_tint: Some((0.96, 0.56, 0.30)),
        };
        let system = SystemSnapshot {
            data_version: 1,
            cpu_pct: 14.0,
            cpu_history: [9, 12, 18, 15, 22, 19, 14, 16, 13, 11, 15, 17, 14, 12, 15, 14],
            cpu_history_len: 16,
            uptime_secs: 5 * 3600 + 42 * 60,
            ram_used_gb: 11.4,
            ram_total_gb: 32.0,
            ram_pct: 35.6,
            disk_drive: "C:".to_string(),
            disk_used_pct: 64.0,
            disk_free_gb: 342.0,
            disk_total_gb: 952.0,
            gpu_temp_c: Some(46),
            gpu_util_pct: Some(22),
            gpu_vram_used_gb: Some(2.4),
            gpu_vram_total_gb: Some(8.0),
            caffeine_on: true,
        };

        unsafe {
            let target_props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: self.dpi,
                dpiY: self.dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
                ..Default::default()
            };
            let wallpaper_bmp: ID2D1Bitmap1 = self.d2d_ctx.CreateBitmap(
                D2D_SIZE_U {
                    width: width_px,
                    height: height_px,
                },
                None,
                0,
                &target_props,
            )?;
            let final_bmp: ID2D1Bitmap1 = self.d2d_ctx.CreateBitmap(
                D2D_SIZE_U {
                    width: width_px,
                    height: height_px,
                },
                None,
                0,
                &target_props,
            )?;

            // Pass 1: Render realistic macOS twilight wallpaper into `wallpaper_bmp`
            self.d2d_ctx.SetTarget(&wallpaper_bmp);
            self.d2d_ctx.BeginDraw();
            self.d2d_ctx.SetTransform(&Matrix3x2::identity());
            self.d2d_ctx
                .SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            self.paint_desktop_wallpaper(canvas_w, canvas_h, dark_window)?;
            self.d2d_ctx.EndDraw(None, None)?;

            // Pass 2: Composite wallpaper + real LiquidGlass vibrancy blur (if active) + Onyx UI
            self.d2d_ctx.SetTarget(&final_bmp);
            self.d2d_ctx.BeginDraw();
            self.d2d_ctx.SetTransform(&Matrix3x2::identity());
            self.d2d_ctx
                .SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

            let wp_img: ID2D1Image = wallpaper_bmp.cast()?;
            self.d2d_ctx.DrawImage(
                &wp_img,
                None,
                None,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );

            if pal.uses_gpu_glass {
                let sat = self.d2d_ctx.CreateEffect(&CLSID_D2D1_SATURATION)?;
                sat.SetInput(0, &wp_img, true);
                let _ = sat.SetValue(0, D2D1_PROPERTY_TYPE_FLOAT, &2.15f32.to_le_bytes());

                let blur = self.d2d_ctx.CreateEffect(&CLSID_D2D1_GAUSSIAN_BLUR)?;
                let sat_out = sat.GetOutput()?;
                blur.SetInput(0, &sat_out, true);
                let _ = blur.SetValue(0, D2D1_PROPERTY_TYPE_FLOAT, &15.5f32.to_le_bytes());
                let _ = blur.SetValue(2, D2D1_PROPERTY_TYPE_ENUM, &1u32.to_le_bytes());
                let blur_out = blur.GetOutput()?;

                let base_factory: ID2D1Factory = self.d2d_factory.cast()?;
                let mask_geo: ID2D1Geometry = if cfg.corner_style.is_bezel_merged() {
                    build_bezel_path_on_factory(
                        &base_factory,
                        nx,
                        ny,
                        notch_w,
                        notch_h,
                        radius,
                        ear,
                        0.0,
                        true,
                    )?
                    .into()
                } else {
                    self.d2d_factory
                        .CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: nx,
                                top: ny,
                                right: nx + notch_w,
                                bottom: ny + notch_h,
                            },
                            radiusX: radius,
                            radiusY: radius,
                        })?
                        .into()
                };

                let layer_params = D2D1_LAYER_PARAMETERS1 {
                    contentBounds: D2D_RECT_F {
                        left: 0.0,
                        top: 0.0,
                        right: canvas_w,
                        bottom: canvas_h,
                    },
                    geometricMask: std::mem::ManuallyDrop::new(Some(mask_geo)),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: Matrix3x2::identity(),
                    opacity: 1.0,
                    opacityBrush: std::mem::ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                };
                self.d2d_ctx.PushLayer(&layer_params, None);
                self.d2d_ctx.DrawImage(
                    &blur_out,
                    None,
                    None,
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    D2D1_COMPOSITE_MODE_SOURCE_OVER,
                );
                self.d2d_ctx.PopLayer();
                std::mem::ManuallyDrop::into_inner(layer_params.geometricMask);
                std::mem::ManuallyDrop::into_inner(layer_params.opacityBrush);
            }

            let canvas = DrawCanvas {
                factory: &self.d2d_factory,
                ctx: &self.d2d_ctx,
                brush: &self.brush,
                round_stroke: self.round_stroke.as_ref(),
                dwrite: &self.dwrite,
                fonts: &self.fonts,
                art_brush: self.art_brush.as_ref(),
                art_size_px: self.art_size_px,
                art_mini_brush: self.art_mini_brush.as_ref(),
                art_mini_size_px: self.art_mini_size_px,
                logo_bitmaps: &self.logo_bitmaps,
                app_icon_bitmaps: &self.app_icon_bitmaps,
                media_source_icon_key: "",
                media_source_icon_bmp: None,
                dpi_scale: scale,
                is_morphing: false,
            };

            let inp = UiFrameInput {
                canvas_w,
                notch_x: nx,
                notch_y: ny,
                notch_w,
                notch_h,
                radius,
                expand_t,
                split_wing_rect: None,
                split_vis: 0.0,
                size_morphing: false,
                tab_ind_x,
                tab_ind_w,
                tab_slide_t: 0.0,
                tab_slide_dir: 1.0,
                mode,
                active_tab,
                media_mixer_open: false,
                mixer_scroll: 0,
                settings_page: 0,
                sport_picker_open: false,
                sport_league_filter: 0,
                sport_search_active: false,
                sport_search_query: "",
                pinned: false,
                hover_pos: None,
                dragging_tab: None,
                dragging_vol_active: false,
                dragging_seek_active: false,
                dragging_focus_wheel: false,
                focus_wheel_frac: 0.44,
                focus_pulse: 0.65,
                focus_finish_wave: None,
                focus_selected_day: None,
                dragging_app_vol_key: None,
                cfg,
                pal,
                media: &media,
                audio: &audio,
                shelf_items: &[],
                shelf_scroll: 0,
                focus: &focus,
                sport: &sport,
                system: &system,
                sys_rings: [system.cpu_pct, system.ram_pct, system.disk_used_pct, 22.0],
                vault: &vault,
                clips_scroll: 0,
                notes_scroll: 0,
                toast: None,
            };

            let mut hits = Vec::with_capacity(64);
            render_notch_frame(&canvas, &inp, &mut hits);
            self.d2d_ctx.EndDraw(None, None)?;
            self.d2d_ctx.SetTarget(None);

            // Pass 3: Read back GPU bitmap into CPU staging bitmap and save lossless PNG via WIC
            let read_props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: self.dpi,
                dpiY: self.dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let cpu_bmp: ID2D1Bitmap1 = self.d2d_ctx.CreateBitmap(
                D2D_SIZE_U {
                    width: width_px,
                    height: height_px,
                },
                None,
                0,
                &read_props,
            )?;
            cpu_bmp.CopyFromBitmap(None, &final_bmp, None)?;
            let mapped = cpu_bmp.Map(D2D1_MAP_OPTIONS_READ)?;
            let write_res = self.write_png(out_path, width_px, height_px, mapped.pitch, mapped.bits);
            let _ = cpu_bmp.Unmap();
            write_res
        }
    }

    unsafe fn write_png(
        &self,
        out_path: &Path,
        width: u32,
        height: u32,
        stride: u32,
        bits: *const u8,
    ) -> windows::core::Result<()> {
        let stream = self.wic.CreateStream()?;
        let path_h = HSTRING::from(out_path.as_os_str());
        stream.InitializeFromFilename(&path_h, GENERIC_WRITE.0)?;

        let encoder = self
            .wic
            .CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;

        let mut frame = None;
        let mut bag = None;
        encoder.CreateNewFrame(&mut frame, &mut bag)?;
        let frame = frame.unwrap();
        frame.Initialize(bag.as_ref())?;
        frame.SetSize(width, height)?;
        let mut fmt = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut fmt)?;

        let byte_len = (stride as usize) * (height as usize);
        let slice = std::slice::from_raw_parts(bits, byte_len);
        frame.WritePixels(height, stride, slice)?;
        frame.Commit()?;
        encoder.Commit()?;
        Ok(())
    }
}

fn parse_theme_filter(s: &str) -> Vec<ThemeId> {
    match s.to_ascii_lowercase().as_str() {
        "obsidian" => vec![ThemeId::ObsidianOled],
        "glass" | "liquidglass" | "liquid" => vec![ThemeId::LiquidGlass],
        "graphite" | "console" => vec![ThemeId::GraphiteVelvet],
        _ => ThemeId::ALL.to_vec(),
    }
}

fn parse_view_filter(s: &str) -> Vec<SnapshotView> {
    match s.to_ascii_lowercase().as_str() {
        "media" => vec![SnapshotView::Media],
        "focus" => vec![SnapshotView::Focus],
        "system" => vec![SnapshotView::System],
        "settings" => vec![SnapshotView::Settings],
        "pill" | "idle" => vec![SnapshotView::PillIdle, SnapshotView::PillMuted],
        "pill_idle" => vec![SnapshotView::PillIdle],
        "pill_muted" => vec![SnapshotView::PillMuted],
        _ => SnapshotView::all().to_vec(),
    }
}

fn parse_accent(s: &str) -> AccentId {
    match s.to_ascii_lowercase().as_str() {
        "emerald" => AccentId::Emerald,
        "ice" | "iceblue" | "blue" => AccentId::IceBlue,
        "amber" | "gold" => AccentId::Amber,
        "crimson" | "red" => AccentId::Crimson,
        _ => AccentId::Silver,
    }
}

fn parse_corner(s: &str) -> CornerStyle {
    match s.to_ascii_lowercase().as_str() {
        "rounded" | "soft" => CornerStyle::Rounded,
        "arch" | "sharp" | "architectural" => CornerStyle::Architectural,
        "bezel" | "bezelmerge" => CornerStyle::BezelMerge,
        "split" | "splitdual" => CornerStyle::SplitDual,
        _ => CornerStyle::Pill,
    }
}

pub fn run_snapshot_cli(args: &[String]) -> Result<(), String> {
    let start = Instant::now();
    let mut out_dir: Option<PathBuf> = None;
    let mut theme_arg = "all".to_string();
    let mut tab_arg = "all".to_string();
    let mut accent_arg = "ice".to_string();
    let mut corner_arg = "pill".to_string();
    let mut scale_arg = "standard".to_string();
    let mut border_arg: u8 = 1;
    let mut dark_window = false;
    let mut dpi = 192.0_f32; // Crisp 2x HiDPI by default!

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--theme" if i + 1 < args.len() => {
                theme_arg = args[i + 1].clone();
                i += 2;
            }
            "--tab" | "--view" if i + 1 < args.len() => {
                tab_arg = args[i + 1].clone();
                i += 2;
            }
            "--accent" if i + 1 < args.len() => {
                accent_arg = args[i + 1].clone();
                i += 2;
            }
            "--corner" if i + 1 < args.len() => {
                corner_arg = args[i + 1].clone();
                i += 2;
            }
            "--scale" if i + 1 < args.len() => {
                scale_arg = args[i + 1].clone();
                i += 2;
            }
            "--border" if i + 1 < args.len() => {
                if let Ok(v) = args[i + 1].parse::<u8>() {
                    border_arg = v.min(2);
                }
                i += 2;
            }
            "--backdrop" if i + 1 < args.len() => {
                dark_window = args[i + 1].eq_ignore_ascii_case("dark");
                i += 2;
            }
            "--dpi" if i + 1 < args.len() => {
                if let Ok(v) = args[i + 1].parse::<f32>() {
                    dpi = v.clamp(96.0, 288.0);
                }
                i += 2;
            }
            s if !s.starts_with("--") && out_dir.is_none() => {
                out_dir = Some(PathBuf::from(s));
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }

    let out_dir = out_dir.unwrap_or_else(|| PathBuf::from("snapshots"));
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("create_dir_all failed: {e}"))?;

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let res = (|| -> Result<usize, String> {
        let renderer =
            HeadlessRenderer::new(dpi).map_err(|e| format!("HeadlessRenderer::new failed: {e}"))?;
        let themes = parse_theme_filter(&theme_arg);
        let views = parse_view_filter(&tab_arg);
        let accent = parse_accent(&accent_arg);
        let corner = parse_corner(&corner_arg);
        let scale_mode = match scale_arg.to_ascii_lowercase().as_str() {
            "compact" | "cmp" => NotchScale::Compact,
            "wide" | "spacious" => NotchScale::Wide,
            _ => NotchScale::Standard,
        };

        let mut count = 0usize;
        for theme in themes {
            let t_slug = match theme {
                ThemeId::ObsidianOled => "obsidian",
                ThemeId::LiquidGlass => "glass",
                ThemeId::GraphiteVelvet => "graphite",
            };
            let mut cfg = OnyxConfig::default();
            cfg.theme = theme;
            cfg.accent = accent;
            cfg.corner_style = corner;
            cfg.scale = scale_mode;
            cfg.idle_style = IdleStyle::ClockOnly;
            cfg.border_level = border_arg;
            let pal = ThemePalette::from_config(&cfg);

            let (ew, eh) = cfg.scale.expanded_size();
            for &view in &views {
                let (cw, ch) = match view {
                    SnapshotView::PillIdle | SnapshotView::PillMuted => (320.0, 84.0),
                    _ => (ew + 64.0, eh + 64.0),
                };
                let filename = format!("{}_{}.png", t_slug, view.slug());
                let path = out_dir.join(&filename);
                renderer
                    .render_to_png(&path, cw, ch, &cfg, &pal, view, dark_window)
                    .map_err(|e| format!("render {filename} failed: {e}"))?;
                println!("wrote {}", path.display());
                count += 1;
            }
        }
        Ok(count)
    })();
    unsafe {
        CoUninitialize();
    }

    let count = res?;
    println!(
        "Rendered {} snapshot(s) at {:.0} DPI in {:.0} ms",
        count,
        dpi,
        start.elapsed().as_secs_f64() * 1000.0
    );
    Ok(())
}
