use crate::config::{AccentId, OnyxConfig, ThemeId};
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
        Self { a: self.a * factor, ..self }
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

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct ThemePalette {
    pub uses_gpu_glass: bool,
    pub is_chromatic_accent: bool,
    pub bg_shell: Rgba,
    pub bg_card: Rgba,
    pub bg_card_hover: Rgba,
    pub bg_pill_inactive: Rgba,
    pub bg_pill_active: Rgba,
    pub border_outer: Rgba,
    pub border_card: Rgba,
    pub specular_top: Rgba,
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub text_on_active_pill: Rgba,
    pub accent: Rgba,
    pub accent_soft: Rgba,
    pub accent_border: Rgba,
    pub accent_wash: Rgba,
    pub text_on_accent: Rgba,
    pub emerald: Rgba,
    pub amber: Rgba,
    pub danger: Rgba,
    pub track_bg: Rgba,
}

impl ThemePalette {
    pub fn from_config(cfg: &OnyxConfig) -> Self {
        let (ar, ag, ab) = cfg.accent.rgb();
        let raw_accent = Rgba::new(ar, ag, ab, 1.0);
        let is_chromatic = !matches!(cfg.accent, AccentId::Silver);
        let border_mult = match cfg.border_level {
            0 => 0.0,
            1 => 1.0,
            _ => 1.70,
        };

        let effective_accent = match cfg.theme {
            ThemeId::TitaniumCeramic if !is_chromatic => Rgba::hex(0xF06A35, 1.0),
            ThemeId::GraphiteVelvet if !is_chromatic => Rgba::hex(0xE2C17A, 1.0),
            _ => raw_accent,
        };
        let accent_is_colored = is_chromatic
            || matches!(cfg.theme, ThemeId::TitaniumCeramic | ThemeId::GraphiteVelvet);

        // Compute optimal ink contrast on solid accent pills (pure white on Crimson/IceBlue, deep ink on Silver/Gold/Amber/Emerald)
        let text_on_accent = if effective_accent.luminance() > 0.46 {
            Rgba::hex(0x090A0E, 1.0)
        } else {
            Rgba::hex(0xFFFFFF, 1.0)
        };

        let mut p = match cfg.theme {
            // 1. Obsidian OLED — Pure #000000 void monolith with sharp architectural framing
            ThemeId::ObsidianOled => Self {
                uses_gpu_glass: false,
                is_chromatic_accent: accent_is_colored,
                bg_shell: Rgba::hex(0x000000, 1.0),
                bg_card: Rgba::hex(0x0B0B10, 1.0),
                bg_card_hover: Rgba::hex(0x16161F, 1.0),
                bg_pill_inactive: Rgba::hex(0x111118, 1.0),
                bg_pill_active: effective_accent,
                border_outer: Rgba::hex(0x2B2B38, 0.92),
                border_card: Rgba::hex(0x21212C, 0.96),
                specular_top: Rgba::hex(0xFFFFFF, 0.16),
                text_primary: Rgba::hex(0xFAFBFC, 1.0),
                text_secondary: Rgba::hex(0xB2B9C7, 1.0),
                text_muted: Rgba::hex(0x80899B, 1.0),
                text_on_active_pill: text_on_accent,
                accent: effective_accent,
                accent_soft: effective_accent.with_alpha(0.16),
                accent_border: effective_accent.with_alpha(0.62),
                accent_wash: effective_accent.with_alpha(0.065),
                text_on_accent,
                emerald: Rgba::hex(0x2FD695, 1.0),
                amber: Rgba::hex(0xF6A623, 1.0),
                danger: Rgba::hex(0xF43F5E, 1.0),
                track_bg: Rgba::hex(0x1E1F28, 1.0),
            },

            // 2. Liquid Glass — Translucent cool frost over real 26px GPU HostBackdropBlur + refractive top rim
            ThemeId::LiquidGlass => Self {
                uses_gpu_glass: true,
                is_chromatic_accent: accent_is_colored,
                bg_shell: Rgba::hex(0x09101C, 0.52),
                bg_card: Rgba::hex(0xFFFFFF, 0.115),
                bg_card_hover: Rgba::hex(0xFFFFFF, 0.19),
                bg_pill_inactive: Rgba::hex(0xFFFFFF, 0.12),
                bg_pill_active: effective_accent,
                border_outer: Rgba::hex(0xFFFFFF, 0.36),
                border_card: Rgba::hex(0xFFFFFF, 0.18),
                specular_top: Rgba::hex(0xFFFFFF, 0.58),
                text_primary: Rgba::hex(0xFFFFFF, 1.0),
                text_secondary: Rgba::hex(0xE1E9F4, 0.98),
                text_muted: Rgba::hex(0xB4C0D2, 0.94),
                text_on_active_pill: text_on_accent,
                accent: effective_accent,
                accent_soft: effective_accent.with_alpha(0.24),
                accent_border: effective_accent.with_alpha(0.75),
                accent_wash: effective_accent.with_alpha(0.09),
                text_on_accent,
                emerald: Rgba::hex(0x3EE2A4, 1.0),
                amber: Rgba::hex(0xFBBF24, 1.0),
                danger: Rgba::hex(0xFB7185, 1.0),
                track_bg: Rgba::hex(0xFFFFFF, 0.20),
            },

            // 3. Titanium Ceramic — Visibly lighter anodized gunmetal aluminum (Braun / industrial precision)
            ThemeId::TitaniumCeramic => Self {
                uses_gpu_glass: false,
                is_chromatic_accent: true,
                bg_shell: Rgba::hex(0x1D2129, 0.99),
                bg_card: Rgba::hex(0x262B35, 1.0),
                bg_card_hover: Rgba::hex(0x303644, 1.0),
                bg_pill_inactive: Rgba::hex(0x2B313D, 1.0),
                bg_pill_active: effective_accent,
                border_outer: Rgba::hex(0x4E5768, 0.95),
                border_card: Rgba::hex(0x3B4250, 0.95),
                specular_top: Rgba::hex(0xE8EFF8, 0.32),
                text_primary: Rgba::hex(0xF3F6FA, 1.0),
                text_secondary: Rgba::hex(0xB4BDCB, 1.0),
                text_muted: Rgba::hex(0x7E8796, 1.0),
                text_on_active_pill: text_on_accent,
                accent: effective_accent,
                accent_soft: effective_accent.with_alpha(0.18),
                accent_border: effective_accent.with_alpha(0.68),
                accent_wash: effective_accent.with_alpha(0.06),
                text_on_accent,
                emerald: Rgba::hex(0x4ADE80, 1.0),
                amber: Rgba::hex(0xF59E0B, 1.0),
                danger: Rgba::hex(0xEF4444, 1.0),
                track_bg: Rgba::hex(0x383F4D, 1.0),
            },

            // 4. Graphite Velvet — Warm espresso-plum editorial studio + champagne ivory typography
            ThemeId::GraphiteVelvet => Self {
                uses_gpu_glass: false,
                is_chromatic_accent: true,
                bg_shell: Rgba::hex(0x161114, 0.99),
                bg_card: Rgba::hex(0x221A1F, 1.0),
                bg_card_hover: Rgba::hex(0x2D2229, 1.0),
                bg_pill_inactive: Rgba::hex(0x281F25, 1.0),
                bg_pill_active: effective_accent,
                border_outer: Rgba::hex(0x4B3D45, 0.94),
                border_card: Rgba::hex(0x382C33, 0.95),
                specular_top: Rgba::hex(0xF8E8CC, 0.24),
                text_primary: Rgba::hex(0xFAF3E9, 1.0),
                text_secondary: Rgba::hex(0xC2B4A4, 1.0),
                text_muted: Rgba::hex(0x877A6E, 1.0),
                text_on_active_pill: text_on_accent,
                accent: effective_accent,
                accent_soft: effective_accent.with_alpha(0.18),
                accent_border: effective_accent.with_alpha(0.66),
                accent_wash: effective_accent.with_alpha(0.075),
                text_on_accent,
                emerald: Rgba::hex(0x52D1A0, 1.0),
                amber: Rgba::hex(0xE5A94C, 1.0),
                danger: Rgba::hex(0xE55866, 1.0),
                track_bg: Rgba::hex(0x362B32, 1.0),
            },
        };

        // Infuse outer border and top specular glint with the user's chosen chromatic accent so you truly feel it!
        if is_chromatic {
            let rim_mix = if p.uses_gpu_glass { 0.36 } else { 0.44 };
            p.border_outer = p.border_outer.mix(effective_accent.with_alpha(p.border_outer.a), rim_mix);
            p.specular_top = p.specular_top.mix(effective_accent.with_alpha(p.specular_top.a), 0.38);
            p.border_card = p.border_card.mix(effective_accent.with_alpha(p.border_card.a), 0.16);
        }

        p.border_outer.a = (p.border_outer.a * border_mult).clamp(0.0, 1.0);
        p.border_card.a = (p.border_card.a * border_mult).clamp(0.0, 1.0);
        p
    }
}
