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

/// Three genuinely distinct physical design worlds (never mere color swaps):
/// - ObsidianBento: Pure #000000 OLED stealth + quiet elevated dark carbon tiles + minimalist Apple capsules
/// - LiquidGlass: Native macOS 26 Tahoe optical glass — crystal-clear live vibrancy blur, luminous skylight
///   refraction, elevated pillowy glass lenses, glossy segmented dock, cursor optical lens ring & live edge glints
/// - GraphiteConsole: Machined Teenage Engineering / Braun studio hardware deck — brushed anodized gunmetal
///   with fine micro-dot faceplate texture, deep jet-black sunken OLED instrument cavities, DIN uppercase chrome,
///   tactile LED-lit physical keys, console mixing faders & 24-segment radial LED telemetry gauges
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeMaterial {
    ObsidianBento,
    LiquidGlass,
    GraphiteConsole,
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct ThemePalette {
    pub material: ThemeMaterial,
    pub is_light: bool,
    pub uses_gpu_glass: bool,
    pub is_chromatic_accent: bool,
    pub border_level: u8, // 0 = Off (truly borderless), 1 = Subtle (1.0px hairline), 2 = Crisp (2.0px bold luminous rim)

    // Outer shell gradients & base
    pub bg_shell: Rgba,
    pub bg_shell_top: Rgba,
    pub bg_shell_bot: Rgba,

    // Card surface gradients (elevated dark on Obsidian, crystal frosted on Glass, DEEP RECESSED OLED on Graphite!)
    pub bg_card: Rgba,
    pub bg_card_top: Rgba,
    pub bg_card_bot: Rgba,
    pub bg_card_hover: Rgba,
    pub bg_card_hover_top: Rgba,
    pub bg_card_hover_bot: Rgba,

    pub bg_pill_inactive: Rgba,
    pub bg_pill_active: Rgba,

    // Borders, speculars & physical depth cues
    pub border_outer: Rgba,
    pub border_card: Rgba,
    pub border_outer_w: f32,
    pub border_card_w: f32,
    pub specular_top: Rgba,
    pub sheen_col: Rgba,
    pub shadow_col: Rgba,
    pub toast_bg: Rgba,
    pub plate_bg: Rgba,

    // Typography hierarchy
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub text_on_active_pill: Rgba,

    // Native theme-calibrated Accent derivatives (all 5 accents apply natively across all 3 worlds!)
    pub accent: Rgba,
    pub accent_soft: Rgba,
    pub accent_ink: Rgba,
    pub accent_border: Rgba,
    pub accent_wash: Rgba,
    pub text_on_accent: Rgba,

    // Semantic telemetry colors
    pub emerald: Rgba,
    pub amber: Rgba,
    pub danger: Rgba,
    pub track_bg: Rgba,
}

impl ThemePalette {
    /// Theme-calibrated RGB for all 5 AccentIds (Silver, Emerald, Ice, Amber, Crimson).
    pub fn calibrated_accent(acc: AccentId, theme: ThemeId) -> Rgba {
        match (theme, acc) {
            (ThemeId::ObsidianOled, AccentId::Silver) => Rgba::hex(0xE8ECF2, 1.0),
            (ThemeId::ObsidianOled, AccentId::Emerald) => Rgba::hex(0x22D38C, 1.0),
            (ThemeId::ObsidianOled, AccentId::IceBlue) => Rgba::hex(0x3FA2FF, 1.0),
            (ThemeId::ObsidianOled, AccentId::Amber) => Rgba::hex(0xF5A623, 1.0),
            (ThemeId::ObsidianOled, AccentId::Crimson) => Rgba::hex(0xE5384B, 1.0),

            (ThemeId::LiquidGlass, AccentId::Silver) => Rgba::hex(0xFFFFFF, 1.0),
            (ThemeId::LiquidGlass, AccentId::Emerald) => Rgba::hex(0x38E8A4, 1.0),
            (ThemeId::LiquidGlass, AccentId::IceBlue) => Rgba::hex(0x60C2FF, 1.0),
            (ThemeId::LiquidGlass, AccentId::Amber) => Rgba::hex(0xFBC037, 1.0),
            (ThemeId::LiquidGlass, AccentId::Crimson) => Rgba::hex(0xF44960, 1.0),

            (ThemeId::GraphiteVelvet, AccentId::Silver) => Rgba::hex(0xEEF2F7, 1.0),
            (ThemeId::GraphiteVelvet, AccentId::Emerald) => Rgba::hex(0x2BD993, 1.0),
            (ThemeId::GraphiteVelvet, AccentId::IceBlue) => Rgba::hex(0x4DA8FF, 1.0),
            (ThemeId::GraphiteVelvet, AccentId::Amber) => Rgba::hex(0xF59E0B, 1.0),
            (ThemeId::GraphiteVelvet, AccentId::Crimson) => Rgba::hex(0xE63950, 1.0),
        }
    }

    pub fn from_config(cfg: &OnyxConfig) -> Self {
        let is_chromatic = !matches!(cfg.accent, AccentId::Silver);
        let is_crimson = matches!(cfg.accent, AccentId::Crimson);
        let bl = cfg.border_level.min(2);
        let effective_accent = Self::calibrated_accent(cfg.accent, cfg.theme);

        let text_on_accent = if effective_accent.luminance() > 0.46 {
            Rgba::hex(0x090A0E, 1.0)
        } else {
            Rgba::hex(0xFFFFFF, 1.0)
        };

        // Never turn Crimson into salmon-pink or cool Amber with pure blue-white!
        let accent_ink = match cfg.accent {
            AccentId::Silver => Rgba::hex(0xF8FAFC, 1.0),
            AccentId::Crimson => Rgba::hex(0xFFFFFF, 1.0),
            AccentId::Amber => effective_accent.mix(Rgba::hex(0xFFF2D6, 1.0), 0.28),
            _ => effective_accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.22),
        };

        // Keep danger alerts (Mic Mute / Error) unmistakable even when Crimson is selected!
        let danger_col = if is_crimson {
            Rgba::hex(0xFF5533, 1.0)
        } else {
            Rgba::hex(0xF43F5E, 1.0)
        };

        // Pixel-clean stroke widths at 96 DPI (Crisp cards use dual-layer 1.0px rim + inner catch-light,
        // eliminating fuzzy 1.45px fractional anti-aliasing!).
        let border_outer_w = match bl {
            0 => 0.0,
            1 => 1.0,
            _ => 2.0,
        };
        let border_card_w = match bl {
            0 => 0.0,
            _ => 1.0,
        };

        let mut p = match cfg.theme {
            // =========================================================================
            // 1. OBSIDIAN — Pure #000000 OLED Stealth + Neutral Elevated Carbon Bento
            // =========================================================================
            ThemeId::ObsidianOled => Self {
                material: ThemeMaterial::ObsidianBento,
                is_light: false,
                uses_gpu_glass: false,
                is_chromatic_accent: is_chromatic,
                border_level: bl,

                bg_shell: Rgba::hex(0x000000, 1.0),
                bg_shell_top: Rgba::hex(0x000000, 1.0),
                bg_shell_bot: Rgba::hex(0x000000, 1.0),

                // Neutral carbon cards (zero blue-purple cast so Silver & Amber read pure on #000000!)
                bg_card: Rgba::hex(0x0F1012, 1.0),
                bg_card_top: Rgba::hex(0x141517, 1.0),
                bg_card_bot: Rgba::hex(0x0C0D0F, 1.0),
                bg_card_hover: Rgba::hex(0x18191D, 1.0),
                bg_card_hover_top: Rgba::hex(0x1D1E22, 1.0),
                bg_card_hover_bot: Rgba::hex(0x141518, 1.0),

                bg_pill_inactive: Rgba::hex(0x15161A, 1.0),
                bg_pill_active: effective_accent,

                border_outer: match bl {
                    0 => Rgba::hex(0xFFFFFF, 0.0),
                    1 => Rgba::hex(0xFFFFFF, 0.22),
                    _ => Rgba::hex(0xE8ECF2, 0.62),
                },
                border_card: match bl {
                    0 => Rgba::hex(0xFFFFFF, 0.0),
                    1 => Rgba::hex(0xFFFFFF, 0.11),
                    _ => Rgba::hex(0xE0E5EE, 0.34),
                },
                border_outer_w,
                border_card_w,
                specular_top: match bl {
                    0 => Rgba::hex(0xFFFFFF, 0.0),
                    1 => Rgba::hex(0xFFFFFF, 0.14),
                    _ => Rgba::hex(0xFFFFFF, 0.40),
                },
                sheen_col: Rgba::hex(0xFFFFFF, 1.0),
                shadow_col: Rgba::hex(0x000000, 1.0),
                toast_bg: Rgba::hex(0x0B0C0E, 0.96),
                plate_bg: Rgba::hex(0xFFFFFF, 0.05),

                text_primary: Rgba::hex(0xF8F9FA, 1.0),
                text_secondary: Rgba::hex(0xA3AAB5, 1.0),
                text_muted: Rgba::hex(0x6F7682, 1.0),
                text_on_active_pill: text_on_accent,

                accent: effective_accent,
                accent_soft: if is_chromatic {
                    effective_accent.with_alpha(0.18)
                } else {
                    Rgba::hex(0xFFFFFF, 0.13)
                },
                accent_ink,
                accent_border: effective_accent.with_alpha(0.56),
                // Pure #000000 OLED canvas stays sacred (never muddy maroon/brown!)
                accent_wash: effective_accent.with_alpha(0.0),
                text_on_accent,

                emerald: Rgba::hex(0x34D399, 1.0),
                amber: Rgba::hex(0xF5A623, 1.0),
                danger: danger_col,
                track_bg: Rgba::hex(0x1C1D22, 1.0),
            },

            // =========================================================================
            // 2. LIQUID GLASS — Sapphire HUD Satin (macOS Dock Glass + MaterialChart Cards)
            // =========================================================================
            ThemeId::LiquidGlass => {
                let glass_accent = effective_accent;
                let glass_danger = if is_crimson {
                    Rgba::hex(0xFF6040, 1.0)
                } else {
                    Rgba::hex(0xFB7185, 1.0)
                };
                Self {
                    material: ThemeMaterial::LiquidGlass,
                    is_light: false,
                    uses_gpu_glass: true,
                    is_chromatic_accent: is_chromatic,
                    border_level: bl,

                    // Optical crystal satin glass (luminous sapphire depth even over solid dark app windows,
                    // while keeping live 2.15x HostBackdrop vibrancy crisp over colorful wallpapers!)
                    bg_shell: Rgba::hex(0x0E1524, 0.46),
                    bg_shell_top: Rgba::hex(0x131D30, 0.42),
                    bg_shell_bot: Rgba::hex(0x080D18, 0.54),

                    // Sapphire frosted cards
                    bg_card: Rgba::hex(0xFFFFFF, 0.068),
                    bg_card_top: Rgba::hex(0xFFFFFF, 0.095),
                    bg_card_bot: Rgba::hex(0xFFFFFF, 0.042),
                    bg_card_hover: Rgba::hex(0xFFFFFF, 0.125),
                    bg_card_hover_top: Rgba::hex(0xFFFFFF, 0.155),
                    bg_card_hover_bot: Rgba::hex(0xFFFFFF, 0.090),

                    bg_pill_inactive: Rgba::hex(0xFFFFFF, 0.10),
                    bg_pill_active: glass_accent,

                    border_outer: match bl {
                        0 => Rgba::hex(0xFFFFFF, 0.0),
                        1 => Rgba::hex(0xFFFFFF, 0.48),
                        _ => Rgba::hex(0xFFFFFF, 0.86),
                    },
                    border_card: match bl {
                        0 => Rgba::hex(0xFFFFFF, 0.0),
                        1 => Rgba::hex(0xFFFFFF, 0.175),
                        _ => Rgba::hex(0xFFFFFF, 0.44),
                    },
                    border_outer_w,
                    border_card_w,
                    specular_top: match bl {
                        0 => Rgba::hex(0xFFFFFF, 0.08),
                        1 => Rgba::hex(0xFFFFFF, 0.54),
                        _ => Rgba::hex(0xFFFFFF, 0.86),
                    },
                    sheen_col: Rgba::hex(0xFFFFFF, 1.0),
                    shadow_col: Rgba::hex(0x000000, 1.0),
                    toast_bg: Rgba::hex(0x0C1018, 0.86),
                    plate_bg: Rgba::hex(0xFFFFFF, 0.10),

                    text_primary: Rgba::hex(0xFFFFFF, 1.0),
                    text_secondary: Rgba::hex(0xEEF3FA, 0.89),
                    text_muted: Rgba::hex(0xCFD8E6, 0.78),
                    text_on_active_pill: Rgba::hex(0xFFFFFF, 1.0),

                    accent: glass_accent,
                    accent_soft: if is_chromatic {
                        glass_accent.with_alpha(0.22)
                    } else {
                        Rgba::hex(0xFFFFFF, 0.18)
                    },
                    accent_ink: Rgba::hex(0xFFFFFF, 1.0),
                    accent_border: glass_accent.with_alpha(0.72),
                    accent_wash: glass_accent.with_alpha(0.055),
                    text_on_accent,

                    emerald: Rgba::hex(0x38E8A4, 1.0),
                    amber: Rgba::hex(0xFBC037, 1.0),
                    danger: glass_danger,
                    track_bg: Rgba::hex(0xFFFFFF, 0.14),
                }
            }

            // =========================================================================
            // 3. GRAPHITE — Porsche / B&O Brushed Anodized Gunmetal Cockpit Blade
            // =========================================================================
            ThemeId::GraphiteVelvet => {
                let graphite_accent = effective_accent;
                let graphite_on_accent = if is_chromatic {
                    text_on_accent
                } else {
                    Rgba::hex(0x0B0D12, 1.0)
                };
                Self {
                    material: ThemeMaterial::GraphiteConsole,
                    is_light: false,
                    uses_gpu_glass: false,
                    is_chromatic_accent: is_chromatic,
                    border_level: bl,

                    // True brushed anodized gunmetal chassis (#252A33 -> #171A21) for unmistakable CNC depth!
                    bg_shell: Rgba::hex(0x1E222A, 1.0),
                    bg_shell_top: Rgba::hex(0x252A33, 1.0),
                    bg_shell_bot: Rgba::hex(0x171A21, 1.0),

                    // Sunken jet-black OLED cavities (#0A0C10 -> #101319) contrasting cleanly with the gunmetal chassis
                    bg_card: Rgba::hex(0x0D0F14, 1.0),
                    bg_card_top: Rgba::hex(0x0A0C10, 1.0),
                    bg_card_bot: Rgba::hex(0x101319, 1.0),
                    bg_card_hover: Rgba::hex(0x141820, 1.0),
                    bg_card_hover_top: Rgba::hex(0x11151C, 1.0),
                    bg_card_hover_bot: Rgba::hex(0x171B24, 1.0),

                    bg_pill_inactive: Rgba::hex(0x1E222B, 1.0),
                    bg_pill_active: graphite_accent,

                    border_outer: match bl {
                        0 => Rgba::hex(0xFFFFFF, 0.0),
                        1 => Rgba::hex(0xDDE5F2, 0.26),
                        _ => Rgba::hex(0xE8EEF8, 0.60),
                    },
                    border_card: match bl {
                        0 => Rgba::hex(0xFFFFFF, 0.0),
                        1 => Rgba::hex(0xFFFFFF, 0.105),
                        _ => Rgba::hex(0xDCE5F2, 0.36),
                    },
                    border_outer_w,
                    border_card_w,
                    specular_top: match bl {
                        0 => Rgba::hex(0xFFFFFF, 0.0),
                        1 => Rgba::hex(0xE8EEF8, 0.24),
                        _ => Rgba::hex(0xFFFFFF, 0.54),
                    },
                    sheen_col: Rgba::hex(0xE8EEF8, 1.0),
                    shadow_col: Rgba::hex(0x000000, 1.0),
                    toast_bg: Rgba::hex(0x0B0D12, 0.97),
                    plate_bg: Rgba::hex(0xFFFFFF, 0.06),

                    text_primary: Rgba::hex(0xF5F7FA, 1.0),
                    text_secondary: Rgba::hex(0xA8B1BF, 1.0),
                    text_muted: Rgba::hex(0x727B8B, 1.0),
                    text_on_active_pill: Rgba::hex(0xFFFFFF, 1.0),

                    accent: graphite_accent,
                    accent_soft: if is_chromatic {
                        graphite_accent.with_alpha(0.18)
                    } else {
                        Rgba::hex(0xEEF2F7, 0.15)
                    },
                    accent_ink: if is_chromatic {
                        accent_ink
                    } else {
                        Rgba::hex(0xEEF2F7, 1.0)
                    },
                    accent_border: graphite_accent.with_alpha(0.62),
                    accent_wash: graphite_accent.with_alpha(0.025),
                    text_on_accent: graphite_on_accent,

                    emerald: Rgba::hex(0x34D399, 1.0),
                    amber: Rgba::hex(0xF59E0B, 1.0),
                    danger: danger_col,
                    track_bg: Rgba::hex(0xFFFFFF, 0.11),
                }
            }
        };

        // Native chromatic accent choreography tailored per physical material!
        if is_chromatic {
            let rim_mix = match (p.material, bl) {
                (ThemeMaterial::ObsidianBento, 2) => 0.64,
                (ThemeMaterial::ObsidianBento, _) => 0.44,
                (ThemeMaterial::LiquidGlass, 2) => 0.30,
                (ThemeMaterial::LiquidGlass, _) => 0.24,
                (ThemeMaterial::GraphiteConsole, 2) => 0.52,
                (ThemeMaterial::GraphiteConsole, _) => 0.38,
            };
            if bl > 0 {
                p.border_outer = p
                    .border_outer
                    .mix(effective_accent.with_alpha(p.border_outer.a), rim_mix);
                p.specular_top = p
                    .specular_top
                    .mix(effective_accent.with_alpha(p.specular_top.a), 0.28);
            }

            if p.material == ThemeMaterial::LiquidGlass {
                // Keep optical crystal clear (<= 0.09 tint) instead of colored acrylic!
                p.bg_shell_top = p
                    .bg_shell_top
                    .mix(effective_accent.with_alpha(p.bg_shell_top.a), 0.09);
                p.bg_shell_bot = p
                    .bg_shell_bot
                    .mix(effective_accent.with_alpha(p.bg_shell_bot.a), 0.06);
                p.bg_shell = p
                    .bg_shell
                    .mix(effective_accent.with_alpha(p.bg_shell.a), 0.075);
            } else if p.material == ThemeMaterial::GraphiteConsole {
                p.bg_shell_top = p
                    .bg_shell_top
                    .mix(effective_accent.with_alpha(p.bg_shell_top.a), 0.04);
            }

            if bl > 0 {
                let card_mix = if bl == 2 { 0.42 } else { 0.18 };
                if p.material != ThemeMaterial::GraphiteConsole || bl == 2 {
                    p.border_card = p
                        .border_card
                        .mix(effective_accent.with_alpha(p.border_card.a), card_mix);
                }
            }
        }

        p
    }
}
