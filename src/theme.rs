use crate::config::{AccentId, OnyxConfig, ThemeId};
use std::sync::OnceLock;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

#[derive(Clone, Copy, Debug)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn hex(hex: u32, a: f32) -> Self {
        Self {
            r: ((hex >> 16) & 0xFF) as f32 / 255.0,
            g: ((hex >> 8) & 0xFF) as f32 / 255.0,
            b: (hex & 0xFF) as f32 / 255.0,
            a,
        }
    }

    pub const fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    pub const fn fade(self, factor: f32) -> Self {
        Self {
            a: self.a * factor,
            ..self
        }
    }

    pub fn mix(self, other: Rgba, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }

    pub fn luminance(self) -> f32 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }

    pub fn to_d2d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: self.r,
            g: self.g,
            b: self.b,
            a: self.a,
        }
    }
}

/// Reads the live Windows accent color once via WinRT `UISettings`, adjusted for dark-surface readability.
fn windows_system_accent() -> Option<Rgba> {
    static CACHED: OnceLock<Option<Rgba>> = OnceLock::new();
    *CACHED.get_or_init(|| {
        use windows::UI::ViewManagement::{UIColorType, UISettings};
        let settings = UISettings::new().ok()?;
        let c = settings.GetColorValue(UIColorType::Accent).ok()?;
        let raw = Rgba::new(c.R as f32 / 255.0, c.G as f32 / 255.0, c.B as f32 / 255.0, 1.0);
        // Lift overly dark Windows accents slightly so they stay legible on velvet charcoal
        let lum = 0.2126 * raw.r + 0.7152 * raw.g + 0.0722 * raw.b;
        if lum < 0.34 {
            Some(raw.mix(Rgba::hex(0xFFFFFF, 1.0), 0.35))
        } else {
            Some(raw)
        }
    })
}

/// Unified Onyx V5 Material Palette — ONE signature Velvet Frosted Dark design language
/// with an optional Pure `#000000` OLED Black shell mode for OLED displays.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct ThemePalette {
    pub oled_black: bool,
    pub uses_gpu_glass: bool,
    pub is_chromatic_accent: bool,
    pub border_level: u8,

    // Outer shell
    pub bg_shell: Rgba,
    pub bg_shell_top: Rgba,
    pub bg_shell_bot: Rgba,

    // Plush borderless elevated velvet cards (pure soft elevation, zero wireframe clutter)
    pub bg_card: Rgba,
    pub bg_card_hover: Rgba,
    pub bg_card_pressed: Rgba,
    pub bg_pill_inactive: Rgba,
    pub bg_pill_active: Rgba,
    pub plate_bg: Rgba,

    // Subtle separation & shadows
    pub border_outer: Rgba,
    pub border_card: Rgba,
    pub border_outer_w: f32,
    pub specular_top: Rgba,
    pub shadow_col: Rgba,
    pub toast_bg: Rgba,

    // Typography hierarchy
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,

    // Vibrant Accent + calibrated readable text on accent
    pub accent: Rgba,
    pub accent_soft: Rgba,
    pub accent_ink: Rgba,
    pub accent_border: Rgba,
    pub text_on_accent: Rgba,

    // Semantic telemetry colors
    pub emerald: Rgba,
    pub amber: Rgba,
    pub danger: Rgba,
    pub track_bg: Rgba,
}

impl ThemePalette {
    pub fn calibrated_accent(acc: AccentId) -> Rgba {
        match acc {
            AccentId::Cyan => Rgba::hex(0x1FE6F2, 1.0),
            AccentId::IceBlue => Rgba::hex(0x4CB3FF, 1.0),
            AccentId::Emerald => Rgba::hex(0x28DF95, 1.0),
            AccentId::Amber => Rgba::hex(0xF7AB28, 1.0),
            AccentId::Crimson => Rgba::hex(0xF2475E, 1.0),
            AccentId::Silver => Rgba::hex(0xECEFF5, 1.0),
        }
    }

    pub fn from_config(cfg: &OnyxConfig) -> Self {
        let oled_black = cfg.theme == ThemeId::Oled;
        let bl = cfg.border_level.min(2);
        let effective_accent = if cfg.sync_windows_accent {
            windows_system_accent().unwrap_or_else(|| Self::calibrated_accent(cfg.accent))
        } else {
            Self::calibrated_accent(cfg.accent)
        };
        let is_chromatic = cfg.sync_windows_accent || !matches!(cfg.accent, AccentId::Silver);
        let is_crimson = !cfg.sync_windows_accent && matches!(cfg.accent, AccentId::Crimson);

        let lum = 0.2126 * effective_accent.r
            + 0.7152 * effective_accent.g
            + 0.0722 * effective_accent.b;
        let text_on_accent = if lum > 0.45 {
            Rgba::hex(0x0B0C10, 1.0)
        } else {
            Rgba::hex(0xFFFFFF, 1.0)
        };

        let accent_ink = if !is_chromatic {
            Rgba::hex(0xF5F7FA, 1.0)
        } else if is_crimson {
            Rgba::hex(0xFF7B8E, 1.0)
        } else {
            effective_accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.14)
        };

        let danger = if is_crimson {
            Rgba::hex(0xFF5A36, 1.0)
        } else {
            Rgba::hex(0xF4435E, 1.0)
        };

        if oled_black {
            // Pure #000000 OLED shell with plush borderless dark-velvet cards
            Self {
                oled_black: true,
                uses_gpu_glass: false,
                is_chromatic_accent: is_chromatic,
                border_level: bl,

                bg_shell: Rgba::hex(0x000000, 1.0),
                bg_shell_top: Rgba::hex(0x000000, 1.0),
                bg_shell_bot: Rgba::hex(0x000000, 1.0),

                bg_card: Rgba::hex(0x16161B, 1.0),
                bg_card_hover: Rgba::hex(0x202027, 1.0),
                bg_card_pressed: Rgba::hex(0x121216, 1.0),
                bg_pill_inactive: Rgba::hex(0x1C1C22, 1.0),
                bg_pill_active: effective_accent,
                plate_bg: Rgba::hex(0xFFFFFF, 0.08),

                border_outer: Rgba::hex(0xFFFFFF, if bl == 2 { 0.28 } else { 0.12 }),
                border_card: Rgba::hex(0xFFFFFF, if bl == 2 { 0.14 } else { 0.0 }),
                border_outer_w: if bl == 2 { 1.5 } else { 1.0 },
                specular_top: Rgba::hex(0xFFFFFF, 0.08),
                shadow_col: Rgba::hex(0x000000, 1.0),
                toast_bg: Rgba::hex(0x141419, 0.96),

                text_primary: Rgba::hex(0xF6F7FA, 1.0),
                text_secondary: Rgba::hex(0xB2B7C2, 1.0),
                text_muted: Rgba::hex(0x787E8B, 1.0),

                accent: effective_accent,
                accent_soft: effective_accent.with_alpha(if is_chromatic { 0.18 } else { 0.14 }),
                accent_ink,
                accent_border: effective_accent.with_alpha(0.45),
                text_on_accent,

                emerald: Rgba::hex(0x30DE96, 1.0),
                amber: Rgba::hex(0xF7AB28, 1.0),
                danger,
                track_bg: Rgba::hex(0xFFFFFF, 0.13),
            }
        } else {
            // Default Unified Velvet Frosted Dark (real GPU acrylic blur behind rich matte-charcoal tint!)
            Self {
                oled_black: false,
                uses_gpu_glass: true,
                is_chromatic_accent: is_chromatic,
                border_level: bl,

                bg_shell: Rgba::hex(0x141419, 0.80),
                bg_shell_top: Rgba::hex(0x191920, 0.78),
                bg_shell_bot: Rgba::hex(0x101015, 0.84),

                bg_card: Rgba::hex(0xFFFFFF, 0.068),
                bg_card_hover: Rgba::hex(0xFFFFFF, 0.115),
                bg_card_pressed: Rgba::hex(0xFFFFFF, 0.045),
                bg_pill_inactive: Rgba::hex(0xFFFFFF, 0.085),
                bg_pill_active: effective_accent,
                plate_bg: Rgba::hex(0xFFFFFF, 0.095),

                border_outer: Rgba::hex(0xFFFFFF, if bl == 2 { 0.30 } else { 0.11 }),
                border_card: Rgba::hex(0xFFFFFF, if bl == 2 { 0.15 } else { 0.0 }),
                border_outer_w: if bl == 2 { 1.5 } else { 1.0 },
                specular_top: Rgba::hex(0xFFFFFF, 0.10),
                shadow_col: Rgba::hex(0x000000, 1.0),
                toast_bg: Rgba::hex(0x18181F, 0.94),

                text_primary: Rgba::hex(0xF7F8FB, 1.0),
                text_secondary: Rgba::hex(0xB8BDC9, 1.0),
                text_muted: Rgba::hex(0x808694, 1.0),

                accent: effective_accent,
                accent_soft: effective_accent.with_alpha(if is_chromatic { 0.19 } else { 0.15 }),
                accent_ink,
                accent_border: effective_accent.with_alpha(0.48),
                text_on_accent,

                emerald: Rgba::hex(0x32E098, 1.0),
                amber: Rgba::hex(0xF7B030, 1.0),
                danger,
                track_bg: Rgba::hex(0xFFFFFF, 0.15),
            }
        }
    }
}
