use egui::{Color32, Stroke};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppTheme {
    StudioDark,
    AmoledBlack,
    PastelLavender,
    PastelSky,
    PastelSage,
    PastelPeach,
    PastelRose,
}

impl AppTheme {
    pub fn all() -> &'static [Self] {
        &[
            Self::StudioDark,
            Self::AmoledBlack,
            Self::PastelLavender,
            Self::PastelSky,
            Self::PastelSage,
            Self::PastelPeach,
            Self::PastelRose,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::StudioDark => "Studio Dark (Obsidian)",
            Self::AmoledBlack => "AMOLED Black (Google Pastel)",
            Self::PastelLavender => "Pastel Lavender (Light)",
            Self::PastelSky => "Pastel Sky (Light)",
            Self::PastelSage => "Pastel Sage (Light)",
            Self::PastelPeach => "Pastel Peach (Light)",
            Self::PastelRose => "Pastel Rose (Light)",
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::StudioDark | Self::AmoledBlack)
    }

    pub fn palette(self) -> (Color32, Color32, Color32, Color32) {
        // (bg_dark, panel_bg, card_bg, default_accent)
        match self {
            Self::StudioDark => (
                Color32::from_rgb(10, 10, 15),
                Color32::from_rgb(20, 20, 34),
                Color32::from_rgb(26, 26, 46),
                Color32::from_rgb(139, 92, 246),
            ),
            Self::AmoledBlack => (
                Color32::BLACK,
                Color32::from_rgb(6, 6, 10),
                Color32::from_rgb(14, 16, 24),
                Color32::from_rgb(138, 180, 248), // Google Pastel Blue
            ),
            Self::PastelLavender => (
                Color32::from_rgb(245, 243, 255),
                Color32::from_rgb(237, 233, 254),
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(124, 58, 237),
            ),
            Self::PastelSky => (
                Color32::from_rgb(240, 249, 255),
                Color32::from_rgb(224, 242, 254),
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(2, 132, 199),
            ),
            Self::PastelSage => (
                Color32::from_rgb(240, 253, 244),
                Color32::from_rgb(220, 252, 231),
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(22, 163, 74),
            ),
            Self::PastelPeach => (
                Color32::from_rgb(255, 247, 237),
                Color32::from_rgb(255, 237, 213),
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(234, 88, 12),
            ),
            Self::PastelRose => (
                Color32::from_rgb(255, 241, 242),
                Color32::from_rgb(255, 228, 230),
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(225, 29, 72),
            ),
        }
    }
}

/// Detects Windows Light/Dark mode from registry (`AppsUseLightTheme`).
pub fn detect_system_theme() -> AppTheme {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) =
            hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
        {
            if let Ok(val) = key.get_value::<u32, _>("AppsUseLightTheme") {
                return if val == 1 {
                    AppTheme::PastelLavender
                } else {
                    AppTheme::StudioDark
                };
            }
        }
    }
    AppTheme::StudioDark
}

pub fn parse_hex_color(hex: &str) -> Option<Color32> {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
    let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
    let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

pub fn apply_theme_with_accent(ctx: &egui::Context, theme: AppTheme, custom_hex: Option<&str>) {
    let (bg, panel, card, default_accent) = theme.palette();
    let accent = custom_hex.and_then(parse_hex_color).unwrap_or(default_accent);

    let mut style = (*ctx.style()).clone();
    style.spacing.slider_rail_height = 8.0;
    style.spacing.slider_width = 140.0;

    let mut visuals = if theme.is_dark() {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.window_fill = bg;
    visuals.panel_fill = panel;
    visuals.faint_bg_color = card;
    visuals.slider_trailing_fill = true;
    visuals.selection.bg_fill = accent;
    visuals.widgets.active.bg_fill = accent;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, accent);

    if theme.is_dark() {
        visuals.extreme_bg_color = Color32::from_rgb(48, 52, 84);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(66, 72, 114);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.2_f32, Color32::from_rgb(110, 118, 175));
    }

    style.visuals = visuals;
    ctx.set_style(style);
}
