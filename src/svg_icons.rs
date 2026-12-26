//! Crisp 24x24 Lucide-style SVG icon library rendered natively via Direct2D `ID2D1DeviceContext5`.
//! Zero external crates, zero disk I/O (`SHCreateMemStream`), GPU-cached per `(icon, rgba)`.

#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum SvgIcon {
    // Primary Tabs & Chrome
    Music = 0,
    Controls = 1,
    Focus = 2,
    System = 3,
    Shelf = 4,
    Clips = 5,
    Todo = 6,
    Sport = 7,
    Settings = 8,
    Pin = 9,
    PinFilled = 10,

    // Quick Controls & Hardware
    Volume2 = 11,
    VolumeMute = 12,
    Sun = 13,
    Wifi = 14,
    WifiOff = 15,
    Bluetooth = 16,
    Coffee = 17,
    CoffeeFilled = 18,
    Mic = 19,
    MicOff = 20,
    Crop = 21,
    Moon = 22,
    Headphones = 23,
    Speaker = 24,
    Monitor = 25,
    Mixer = 26,
    ChevronRight = 27,
    ArrowLeft = 28,

    // Media & General UI
    SkipBack = 29,
    SkipForward = 30,
    Play = 31,
    Pause = 32,
    Swap = 33,
    Folder = 34,
    Terminal = 35,
    Plus = 36,
    Close = 37,
    Refresh = 38,
    Search = 39,
    Check = 40,
    Bell = 41,
    BellOff = 42,
    Lyrics = 43,
    Cpu = 44,
    Memory = 45,
    Drive = 46,
    Gpu = 47,
    Star = 48,
    Download = 49,
}

impl SvgIcon {
    /// Returns an SVG document string sized to `24x24` using `hex` (`#RRGGBB`) and `opacity`.
    pub fn build_svg(self, hex_rgb: &str, opacity: f32) -> String {
        let op = format!("{:.3}", opacity.clamp(0.0, 1.0));
        let (is_fill, body) = match self {
            // Musical beamed eighth notes (clean Lucide style)
            SvgIcon::Music => (
                false,
                r#"<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>"#,
            ),
            // Sliders / Quick Controls
            SvgIcon::Controls => (
                false,
                r#"<line x1="4" y1="7" x2="20" y2="7"/><line x1="4" y1="17" x2="20" y2="17"/><circle cx="9" cy="7" r="2.5"/><circle cx="15" cy="17" r="2.5"/>"#,
            ),
            // Focus stopwatch / clock
            SvgIcon::Focus => (
                false,
                r#"<circle cx="12" cy="13" r="8"/><path d="M12 9v4l2.5 2"/><path d="M10 2h4"/><path d="M12 2v3"/>"#,
            ),
            // System pulse / activity monitor
            SvgIcon::System => (
                false,
                r#"<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M6.5 13h2.5l1.8-4.2 2.4 6.4 1.8-2.2h2.5"/>"#,
            ),
            // File shelf / inbox tray
            SvgIcon::Shelf => (
                false,
                r#"<path d="M4 13V6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v7"/><path d="M4 13h4.5l1.5 2.5h4l1.5-2.5H20v5a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-5z"/>"#,
            ),
            // Clipboard vault
            SvgIcon::Clips => (
                false,
                r#"<rect x="8" y="2.5" width="8" height="3.5" rx="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/><path d="M8.5 11.5h7"/><path d="M8.5 15.5h5"/>"#,
            ),
            // To-Do check square
            SvgIcon::Todo => (
                false,
                r#"<rect x="3.5" y="3.5" width="17" height="17" rx="3.5"/><path d="M8.2 12.2l2.6 2.6 5.2-5.4"/>"#,
            ),
            // Sport trophy
            SvgIcon::Sport => (
                false,
                r#"<path d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6"/><path d="M18 9h1.5a2.5 2.5 0 0 0 0-5H18"/><path d="M4 22h16"/><path d="M10 14.66V17c0 .55-.47.98-.97 1.21C7.85 18.75 7 20.24 7 22"/><path d="M14 14.66V17c0 .55.47.98.97 1.21C16.15 18.75 17 20.24 17 22"/><path d="M18 2H6v7a6 6 0 0 0 12 0V2Z"/>"#,
            ),
            // Settings cog
            SvgIcon::Settings => (
                false,
                r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"/>"#,
            ),
            // Pin (outline)
            SvgIcon::Pin => (
                false,
                r#"<path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16h14v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/>"#,
            ),
            // Pin (active filled head)
            SvgIcon::PinFilled => (
                true,
                r#"<path d="M16 2H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1v3.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V17h6v5h2v-5h6v-1.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4Z"/>"#,
            ),
            // Volume speaker with waves
            SvgIcon::Volume2 => (
                false,
                r#"<path d="M11 5L6 9H3v6h3l5 4V5z"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M18.8 5.2a9.5 9.5 0 0 1 0 13.6"/>"#,
            ),
            // Volume muted
            SvgIcon::VolumeMute => (
                false,
                r#"<path d="M11 5L6 9H3v6h3l5 4V5z"/><line x1="22" y1="9" x2="16" y2="15"/><line x1="16" y1="9" x2="22" y2="15"/>"#,
            ),
            // Brightness Sun
            SvgIcon::Sun => (
                false,
                r#"<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2"/><path d="M12 19.5v2"/><path d="M4.93 4.93l1.41 1.41"/><path d="M17.66 17.66l1.41 1.41"/><path d="M2.5 12h2"/><path d="M19.5 12h2"/><path d="M4.93 19.07l1.41-1.41"/><path d="M17.66 6.34l1.41-1.41"/>"#,
            ),
            // Wi-Fi arcs
            SvgIcon::Wifi => (
                false,
                r#"<path d="M2 8.82a15 15 0 0 1 20 0"/><path d="M5 12.86a10 10 0 0 1 14 0"/><path d="M8.5 16.43a5 5 0 0 1 7 0"/><circle cx="12" cy="19.5" r="0.9"/>"#,
            ),
            // Wi-Fi off
            SvgIcon::WifiOff => (
                false,
                r#"<line x1="3" y1="3" x2="21" y2="21"/><path d="M12 19.5h.01"/><path d="M8.5 16.43a5 5 0 0 1 7 0"/><path d="M5 12.86a10 10 0 0 1 5.17-2.69"/><path d="M16.72 11.06A10 10 0 0 1 19 12.86"/><path d="M2 8.82a15 15 0 0 1 4.17-2.65"/><path d="M10.66 5c4.01-.36 8.14.9 11.34 3.76"/>"#,
            ),
            // Bluetooth rune
            SvgIcon::Bluetooth => (
                false,
                r#"<path d="M6.5 6.5l11 11L12 22V2l5.5 4.5-11 11"/>"#,
            ),
            // Awake coffee cup (outline)
            SvgIcon::Coffee => (
                false,
                r#"<path d="M17 8h1.5a3.5 3.5 0 0 1 0 7H17"/><path d="M4 8h13v8a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4V8z"/><line x1="7.5" y1="2.5" x2="7.5" y2="5"/><line x1="12" y1="2.5" x2="12" y2="5"/>"#,
            ),
            // Awake coffee cup (filled)
            SvgIcon::CoffeeFilled => (
                true,
                r#"<path d="M4 8h13v7.5a4.5 4.5 0 0 1-4.5 4.5h-4A4.5 4.5 0 0 1 4 15.5V8zm13 1.5h1.5a3 3 0 0 1 0 6H17v-1.8h1.5a1.2 1.2 0 0 0 0-2.4H17V9.5zM7.2 2.5h1.6v3H7.2v-3zm4.2 0H13v3h-1.6v-3z"/>"#,
            ),
            // Microphone live
            SvgIcon::Mic => (
                false,
                r#"<rect x="9" y="2.5" width="6" height="11" rx="3"/><path d="M5 10.5a7 7 0 0 0 14 0"/><line x1="12" y1="17.5" x2="12" y2="21.5"/><line x1="8.5" y1="21.5" x2="15.5" y2="21.5"/>"#,
            ),
            // Microphone muted
            SvgIcon::MicOff => (
                false,
                r#"<line x1="3" y1="3" x2="21" y2="21"/><path d="M15 9.5v-4a3 3 0 0 0-5.6-1.5"/><path d="M9 9v1.5a3 3 0 0 0 5.12 2.12"/><path d="M18.8 10.5a7 7 0 0 1-1.3 4.1"/><path d="M5 10.5a7 7 0 0 0 9.6 6.5"/><line x1="12" y1="17.5" x2="12" y2="21.5"/><line x1="8.5" y1="21.5" x2="15.5" y2="21.5"/>"#,
            ),
            // Screen Snip crop
            SvgIcon::Crop => (
                false,
                r#"<path d="M6 2v14a2 2 0 0 0 2 2h14"/><path d="M18 22V8a2 2 0 0 0-2-2H2"/>"#,
            ),
            // Night Light crescent moon
            SvgIcon::Moon => (
                false,
                r#"<path d="M20.5 14.5A8.5 8.5 0 1 1 9.5 3.5a6.8 6.8 0 0 0 11 11z"/>"#,
            ),
            // Headphones
            SvgIcon::Headphones => (
                false,
                r#"<path d="M3 14v-2a9 9 0 0 1 18 0v2"/><rect x="2" y="13" width="4" height="7" rx="2"/><rect x="18" y="13" width="4" height="7" rx="2"/>"#,
            ),
            // Speaker box
            SvgIcon::Speaker => (
                false,
                r#"<rect x="5" y="2.5" width="14" height="19" rx="2.5"/><circle cx="12" cy="14" r="3.5"/><circle cx="12" cy="6.8" r="1"/>"#,
            ),
            // Monitor display
            SvgIcon::Monitor => (
                false,
                r#"<rect x="2.5" y="3.5" width="19" height="13" rx="2"/><line x1="8" y1="20.5" x2="16" y2="20.5"/><line x1="12" y1="16.5" x2="12" y2="20.5"/>"#,
            ),
            // Per-app Mixer bars
            SvgIcon::Mixer => (
                false,
                r#"<line x1="4" y1="6" x2="20" y2="6"/><line x1="4" y1="12" x2="20" y2="12"/><line x1="4" y1="18" x2="20" y2="18"/><circle cx="8" cy="6" r="2"/><circle cx="16" cy="12" r="2"/><circle cx="10" cy="18" r="2"/>"#,
            ),
            // Chevron Right
            SvgIcon::ChevronRight => (false, r#"<path d="M9 6l6 6-6 6"/>"#),
            // Arrow Left
            SvgIcon::ArrowLeft => (false, r#"<path d="M19 12H5"/><path d="M11 6l-6 6 6 6"/>"#),
            // Media Skip Back (filled crisp double triangle)
            SvgIcon::SkipBack => (
                true,
                r#"<path d="M11 12l8.5 5.8a1 1 0 0 0 1.5-.85V7.05a1 1 0 0 0-1.5-.85L11 12zm-8 0l8.5 5.8a1 1 0 0 0 1.5-.85V7.05a1 1 0 0 0-1.5-.85L3 12z"/>"#,
            ),
            // Media Skip Forward (filled crisp double triangle)
            SvgIcon::SkipForward => (
                true,
                r#"<path d="M13 12L4.5 6.2A1 1 0 0 0 3 7.05v9.9a1 1 0 0 0 1.5.85L13 12zm8 0l-8.5-5.8a1 1 0 0 0-1.5.85v9.9a1 1 0 0 0 1.5.85L21 12z"/>"#,
            ),
            // Play (filled rounded triangle)
            SvgIcon::Play => (
                true,
                r#"<path d="M6.5 4.8a1.2 1.2 0 0 1 1.85-1l11.4 7.2a1.2 1.2 0 0 1 0 2l-11.4 7.2a1.2 1.2 0 0 1-1.85-1V4.8z"/>"#,
            ),
            // Pause (filled crisp rounded pillars)
            SvgIcon::Pause => (
                true,
                r#"<rect x="5.5" y="4" width="4.5" height="16" rx="1.6"/><rect x="14" y="4" width="4.5" height="16" rx="1.6"/>"#,
            ),
            // Swap source
            SvgIcon::Swap => (
                false,
                r#"<path d="M16 3l4 4-4 4"/><path d="M20 7H4"/><path d="M8 21l-4-4 4-4"/><path d="M4 17h16"/>"#,
            ),
            // Folder
            SvgIcon::Folder => (
                false,
                r#"<path d="M3 7a2 2 0 0 1 2-2h4.2l2 2.2H19a2 2 0 0 1 2 2V18a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z"/>"#,
            ),
            // Terminal
            SvgIcon::Terminal => (
                false,
                r#"<rect x="2.5" y="4" width="19" height="16" rx="2.5"/><path d="M7 9.5l3 2.5-3 2.5"/><line x1="12.5" y1="14.5" x2="17" y2="14.5"/>"#,
            ),
            // Plus
            SvgIcon::Plus => (false, r#"<line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/>"#),
            // Close X
            SvgIcon::Close => (false, r#"<line x1="6" y1="6" x2="18" y2="18"/><line x1="18" y1="6" x2="6" y2="18"/>"#),
            // Refresh
            SvgIcon::Refresh => (
                false,
                r#"<path d="M20 11a8 8 0 1 0-2.3 5.6"/><path d="M20 4v7h-7"/>"#,
            ),
            // Search magnifier
            SvgIcon::Search => (
                false,
                r#"<circle cx="11" cy="11" r="7"/><line x1="20.5" y1="20.5" x2="16" y2="16"/>"#,
            ),
            // Checkmark
            SvgIcon::Check => (false, r#"<path d="M5 12.5l4.8 4.8L19.5 7.5"/>"#),
            // Bell
            SvgIcon::Bell => (
                false,
                r#"<path d="M18 8a6 6 0 0 0-12 0c0 7-3 9-3 9h18s-3-2-3-9"/><path d="M13.73 21a2 2 0 0 1-3.46 0"/>"#,
            ),
            // Bell Off
            SvgIcon::BellOff => (
                false,
                r#"<line x1="3" y1="3" x2="21" y2="21"/><path d="M18 8a6 6 0 0 0-9.33-5"/><path d="M6.26 6.26A6 6 0 0 0 6 8c0 7-3 9-3 9h14"/><path d="M13.73 21a2 2 0 0 1-3.46 0"/>"#,
            ),
            // Lyrics quote lines
            SvgIcon::Lyrics => (
                false,
                r#"<line x1="4" y1="7" x2="16" y2="7"/><line x1="4" y1="12" x2="20" y2="12"/><line x1="4" y1="17" x2="13" y2="17"/>"#,
            ),
            // CPU chip
            SvgIcon::Cpu => (
                false,
                r#"<rect x="6" y="6" width="12" height="12" rx="2"/><rect x="9.5" y="9.5" width="5" height="5" rx="0.8"/><path d="M9 2.5v3.5M15 2.5v3.5M9 18v3.5M15 18v3.5M2.5 9H6M2.5 15H6M18 9h3.5M18 15h3.5"/>"#,
            ),
            // Memory RAM
            SvgIcon::Memory => (
                false,
                r#"<rect x="2.5" y="7" width="19" height="10" rx="2"/><path d="M7 17v3M12 17v3M17 17v3M7 10.5v3M12 10.5v3M17 10.5v3"/>"#,
            ),
            // Storage Drive
            SvgIcon::Drive => (
                false,
                r#"<rect x="3" y="5" width="18" height="14" rx="2.5"/><line x1="3" y1="14" x2="21" y2="14"/><circle cx="7.5" cy="16.5" r="0.8"/>"#,
            ),
            // GPU card
            SvgIcon::Gpu => (
                false,
                r#"<rect x="3" y="6" width="18" height="12" rx="2"/><circle cx="9.5" cy="12" r="2.6"/><circle cx="16.2" cy="12" r="1.8"/>"#,
            ),
            // GitHub Star (crisp filled 5-point star)
            SvgIcon::Star => (
                true,
                r#"<path d="M12 2.4l2.92 5.92 6.53.95-4.73 4.61 1.12 6.51L12 17.32 6.16 20.39l1.12-6.51L2.55 9.27l6.53-.95L12 2.4z"/>"#,
            ),
            // Update Download arrow
            SvgIcon::Download => (
                false,
                r#"<path d="M12 3v12"/><path d="M7.5 10.5L12 15l4.5-4.5"/><path d="M4 18.5v1a1.5 1.5 0 0 0 1.5 1.5h13a1.5 1.5 0 0 0 1.5-1.5v-1"/>"#,
            ),
        };

        if is_fill {
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="{hex_rgb}" fill-opacity="{op}">{body}</svg>"#
            )
        } else {
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="{hex_rgb}" stroke-opacity="{op}" stroke-width="1.95" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#
            )
        }
    }
}
