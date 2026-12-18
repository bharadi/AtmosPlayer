use egui::{Color32, Pos2, Rect, Rounding, Stroke, Vec2};

pub const BG_DARK: Color32 = Color32::from_rgb(10, 10, 15);
pub const PANEL_BG: Color32 = Color32::from_rgb(20, 20, 34);
pub const CARD_BG: Color32 = Color32::from_rgb(26, 26, 46);
pub const BORDER_COLOR: Color32 = Color32::from_rgb(46, 46, 72);
pub const NEON_PURPLE: Color32 = Color32::from_rgb(139, 92, 246);
pub const NEON_CYAN: Color32 = Color32::from_rgb(6, 182, 212);
pub const SUCCESS_GREEN: Color32 = Color32::from_rgb(34, 197, 94);
pub const WARN_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
pub const ERROR_RED: Color32 = Color32::from_rgb(239, 68, 68);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(156, 163, 175);

pub fn apply_nexgen_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.spacing.slider_rail_height = 8.0;
    style.spacing.slider_width = 140.0;

    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_DARK;
    visuals.panel_fill = PANEL_BG;
    visuals.extreme_bg_color = Color32::from_rgb(48, 52, 84);
    visuals.faint_bg_color = CARD_BG;
    visuals.slider_trailing_fill = true;

    let rail_border = Color32::from_rgb(110, 118, 175);
    visuals.widgets.noninteractive.bg_fill = CARD_BG;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_COLOR);
    // Distinct slate-blue rail fill so slider bars stand out clearly against dark panels
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(66, 72, 114);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.2_f32, rail_border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(2.0_f32, Color32::WHITE);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(84, 92, 144);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, NEON_CYAN);
    visuals.widgets.hovered.fg_stroke = Stroke::new(2.0_f32, NEON_CYAN);
    visuals.widgets.active.bg_fill = NEON_PURPLE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
    visuals.widgets.active.fg_stroke = Stroke::new(2.0_f32, Color32::WHITE);
    visuals.selection.bg_fill = NEON_CYAN;
    visuals.selection.stroke = Stroke::new(1.5_f32, Color32::WHITE);

    style.visuals = visuals;
    ctx.set_style(style);
}

/// Draws an interactive waveform bar graph and returns `Some(normalized_seek)` if clicked.
pub fn draw_waveform(
    ui: &mut egui::Ui,
    peaks: &[f32],
    progress: f32,
    accent: Color32,
    height: f32,
    loop_range: Option<(f32, f32)>,
) -> Option<f32> {
    let desired_size = Vec2::new(ui.available_width(), height);
    let (rect, response) = ui.allocate_exact_size(desired_size, egui::Sense::click());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, Rounding::same(10.0), BG_DARK);
    painter.rect_stroke(
        rect,
        Rounding::same(10.0),
        Stroke::new(1.0, BORDER_COLOR),
    );

    if peaks.is_empty() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "No waveform loaded",
            egui::FontId::proportional(13.0),
            TEXT_MUTED,
        );
        return None;
    }

    let inner = rect.shrink2(Vec2::new(10.0, 8.0));
    let n = peaks.len();
    let step = inner.width() / n as f32;
    let bar_w = (step * 0.65).max(1.5);
    let mid_y = inner.center().y;
    let max_half_h = inner.height() * 0.46;

    for (i, &p) in peaks.iter().enumerate() {
        let frac = i as f32 / n as f32;
        let x = inner.left() + i as f32 * step + step * 0.5;
        let h = (p.clamp(0.02, 1.0) * max_half_h).max(2.0);
        let color = if frac <= progress {
            accent
        } else {
            accent.linear_multiply(0.35)
        };
        let bar_rect = Rect::from_center_size(Pos2::new(x, mid_y), Vec2::new(bar_w, h * 2.0));
        painter.rect_filled(bar_rect, Rounding::same(1.0), color);
    }

    // Loop region markers (A-B)
    if let Some((a, b)) = loop_range {
        let ax = inner.left() + a.clamp(0.0, 1.0) * inner.width();
        let bx = inner.left() + b.clamp(0.0, 1.0) * inner.width();
        let loop_rect = Rect::from_min_max(
            Pos2::new(ax.min(bx), inner.top()),
            Pos2::new(ax.max(bx), inner.bottom()),
        );
        painter.rect_filled(loop_rect, Rounding::ZERO, SUCCESS_GREEN.linear_multiply(0.12));
        painter.line_segment(
            [Pos2::new(ax, inner.top()), Pos2::new(ax, inner.bottom())],
            Stroke::new(1.5_f32, SUCCESS_GREEN),
        );
        painter.line_segment(
            [Pos2::new(bx, inner.top()), Pos2::new(bx, inner.bottom())],
            Stroke::new(1.5_f32, WARN_AMBER),
        );
    }

    // Playhead line
    let px = inner.left() + progress.clamp(0.0, 1.0) * inner.width();
    painter.line_segment(
        [Pos2::new(px, inner.top()), Pos2::new(px, inner.bottom())],
        Stroke::new(1.5, Color32::WHITE),
    );

    if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let norm = ((pos.x - inner.left()) / inner.width()).clamp(0.0, 1.0);
            return Some(norm);
        }
    }
    None
}

/// Draws a time×frequency spectrogram heatmap.
pub fn draw_spectrogram(ui: &mut egui::Ui, spec: &[Vec<f32>], height: f32) {
    let desired_size = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(desired_size, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, Rounding::same(10.0), BG_DARK);
    painter.rect_stroke(
        rect,
        Rounding::same(10.0),
        Stroke::new(1.0, BORDER_COLOR),
    );

    if spec.is_empty() || spec[0].is_empty() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Spectrogram appears after audio analysis",
            egui::FontId::proportional(13.0),
            TEXT_MUTED,
        );
        return;
    }

    let inner = rect.shrink(6.0);
    let t_steps = spec.len();
    let f_bins = spec[0].len();
    let cell_w = inner.width() / t_steps as f32;
    let cell_h = inner.height() / f_bins as f32;

    for (t, col) in spec.iter().enumerate() {
        for (f, &e) in col.iter().enumerate() {
            let color = energy_to_color(e);
            let x = inner.left() + t as f32 * cell_w;
            let y = inner.bottom() - (f + 1) as f32 * cell_h;
            let cell = Rect::from_min_size(Pos2::new(x, y), Vec2::new(cell_w + 0.5, cell_h + 0.5));
            painter.rect_filled(cell, Rounding::ZERO, color);
        }
    }
}

fn energy_to_color(e: f32) -> Color32 {
    let e = e.clamp(0.0, 1.0);
    if e < 0.25 {
        let t = e / 0.25;
        lerp_color(Color32::from_rgb(10, 10, 15), Color32::from_rgb(65, 30, 130), t)
    } else if e < 0.55 {
        let t = (e - 0.25) / 0.30;
        lerp_color(Color32::from_rgb(65, 30, 130), NEON_CYAN, t)
    } else if e < 0.82 {
        let t = (e - 0.55) / 0.27;
        lerp_color(NEON_CYAN, Color32::from_rgb(251, 191, 36), t)
    } else {
        let t = (e - 0.82) / 0.18;
        lerp_color(Color32::from_rgb(251, 191, 36), Color32::WHITE, t)
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
    )
}

/// Draws a 32-band logarithmic spectrum analyzer (20 Hz - 20 kHz) with Before/After overlay,
/// live playhead animation from `spec`, kHz axis labels, and bandwidth cutoff markers.
pub fn draw_spectrum_and_bandwidth(
    ui: &mut egui::Ui,
    active_bands: &[f32],
    orig_bands: Option<&[f32]>,
    spec: &[Vec<f32>],
    progress: f32,
    active_bw_hz: f32,
    orig_bw_hz: Option<f32>,
    accent: Color32,
    height: f32,
) {
    let desired_size = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(desired_size, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, Rounding::same(10.0), BG_DARK);
    painter.rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.0_f32, BORDER_COLOR));

    if active_bands.is_empty() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Spectrum & Bandwidth bars appear after analysis",
            egui::FontId::proportional(13.0),
            TEXT_MUTED,
        );
        return;
    }

    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + 10.0, rect.top() + 18.0),
        Pos2::new(rect.right() - 10.0, rect.bottom() - 18.0),
    );
    let n = active_bands.len();
    let step = inner.width() / n as f32;
    let bar_w = (step * 0.70).max(2.0);

    // Sample live spectrogram slice at playhead for dynamic bar movement
    let live_slice: Option<&[f32]> = if !spec.is_empty() {
        let t_idx = ((progress.clamp(0.0, 0.999) * spec.len() as f32) as usize)
            .min(spec.len().saturating_sub(1));
        Some(&spec[t_idx])
    } else {
        None
    };

    // Header legend
    let header_text = if let Some(obw) = orig_bw_hz {
        format!(
            "SPECTRUM & BANDWIDTH  •  Orig: {:.1} kHz  ->  Restored: {:.1} kHz",
            obw / 1000.0,
            active_bw_hz / 1000.0
        )
    } else {
        format!(
            "SPECTRUM & BANDWIDTH  •  Effective Ceiling: {:.1} kHz",
            active_bw_hz / 1000.0
        )
    };
    painter.text(
        Pos2::new(rect.left() + 10.0, rect.top() + 4.0),
        egui::Align2::LEFT_TOP,
        header_text,
        egui::FontId::proportional(10.5),
        TEXT_MUTED,
    );

    let f_min = 20.0_f32;
    let f_max = 20_000.0_f32;
    let hz_to_x = |hz: f32| -> f32 {
        let norm = (hz.clamp(f_min, f_max) / f_min).ln() / (f_max / f_min).ln();
        inner.left() + norm * inner.width()
    };

    for i in 0..n {
        let x = inner.left() + i as f32 * step + (step - bar_w) * 0.5;

        // Optional Original ghost bar (Before vs After comparison)
        if let Some(orig) = orig_bands {
            if let Some(&ov) = orig.get(i) {
                let oh = (ov.clamp(0.02, 1.0) * inner.height()).max(2.0);
                let o_rect = Rect::from_min_max(
                    Pos2::new(x, inner.bottom() - oh),
                    Pos2::new(x + bar_w, inner.bottom()),
                );
                painter.rect_filled(o_rect, Rounding::same(1.5), NEON_CYAN.linear_multiply(0.22));
                painter.rect_stroke(
                    o_rect,
                    Rounding::same(1.5),
                    Stroke::new(0.8_f32, NEON_CYAN.linear_multiply(0.45)),
                );
            }
        }

        // Active bar (blended with live spectrogram bin if available)
        let base = active_bands[i];
        let val = if let Some(sl) = live_slice {
            if !sl.is_empty() {
                let s_idx = (i * sl.len() / n).min(sl.len() - 1);
                (base * 0.45 + sl[s_idx] * 0.55).clamp(0.03, 1.0)
            } else {
                base
            }
        } else {
            base
        };

        let h = (val * inner.height()).max(2.0);
        let bar_rect = Rect::from_min_max(
            Pos2::new(x, inner.bottom() - h),
            Pos2::new(x + bar_w, inner.bottom()),
        );
        let bar_color = if i as f32 / n as f32 > 0.72 && orig_bw_hz.is_some() {
            SUCCESS_GREEN
        } else {
            accent
        };
        painter.rect_filled(bar_rect, Rounding::same(2.0), bar_color.linear_multiply(0.85));

        // Peak cap
        let cap_rect = Rect::from_min_max(
            Pos2::new(x, (inner.bottom() - h - 2.0).max(inner.top())),
            Pos2::new(x + bar_w, inner.bottom() - h),
        );
        painter.rect_filled(cap_rect, Rounding::ZERO, Color32::WHITE.linear_multiply(0.8));
    }

    // Draw Original vs Active Bandwidth cutoff lines
    if let Some(obw) = orig_bw_hz {
        let ox = hz_to_x(obw);
        painter.line_segment(
            [Pos2::new(ox, inner.top()), Pos2::new(ox, inner.bottom())],
            Stroke::new(1.2_f32, WARN_AMBER),
        );
    }
    let ax = hz_to_x(active_bw_hz);
    painter.line_segment(
        [Pos2::new(ax, inner.top()), Pos2::new(ax, inner.bottom())],
        Stroke::new(1.5_f32, SUCCESS_GREEN),
    );

    // kHz axis labels
    for (hz, label) in [
        (100.0, "100Hz"),
        (1000.0, "1k"),
        (5000.0, "5k"),
        (10000.0, "10k"),
        (16000.0, "16k"),
        (20000.0, "20k"),
    ] {
        let lx = hz_to_x(hz);
        painter.text(
            Pos2::new(lx, rect.bottom() - 3.0),
            egui::Align2::CENTER_BOTTOM,
            label,
            egui::FontId::proportional(9.5),
            TEXT_MUTED,
        );
    }
}

/// Choice 4: Draws a Stereo Vectorscope (Goniometer) + Integrated LUFS & True Peak Meter.
pub fn draw_vectorscope_and_lufs(
    ui: &mut egui::Ui,
    vectorscope_frames: &[Vec<(f32, f32)>],
    progress: f32,
    lufs_integrated: f32,
    true_peak_db: f32,
    stereo_correlation: f32,
    accent: Color32,
    height: f32,
) {
    let desired_size = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(desired_size, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, Rounding::same(10.0), BG_DARK);
    painter.rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.0_f32, BORDER_COLOR));

    // Split into Vectorscope (left ~64%) and LUFS Meter (right ~36%)
    let split_x = rect.left() + rect.width() * 0.64;
    let scope_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 6.0, rect.top() + 18.0),
        Pos2::new(split_x - 4.0, rect.bottom() - 16.0),
    );
    let meter_rect = Rect::from_min_max(
        Pos2::new(split_x + 4.0, rect.top() + 18.0),
        Pos2::new(rect.right() - 8.0, rect.bottom() - 16.0),
    );

    painter.text(
        Pos2::new(rect.left() + 8.0, rect.top() + 4.0),
        egui::Align2::LEFT_TOP,
        "STEREO SCOPE",
        egui::FontId::proportional(9.5),
        TEXT_MUTED,
    );
    painter.text(
        Pos2::new(split_x + 4.0, rect.top() + 4.0),
        egui::Align2::LEFT_TOP,
        "LUFS",
        egui::FontId::proportional(9.5),
        TEXT_MUTED,
    );

    // ---- 1. Stereo Vectorscope (45-degree rotated M/S Goniometer) ----
    let center = scope_rect.center();
    let radius = (scope_rect.width().min(scope_rect.height()) * 0.46).max(10.0);
    let diamond = [
        Pos2::new(center.x, center.y - radius), // +M
        Pos2::new(center.x + radius, center.y), // +S (R-L)
        Pos2::new(center.x, center.y + radius), // -M
        Pos2::new(center.x - radius, center.y), // -S (L-R)
    ];
    for i in 0..4 {
        painter.line_segment(
            [diamond[i], diamond[(i + 1) % 4]],
            Stroke::new(1.0_f32, BORDER_COLOR),
        );
    }
    painter.line_segment(
        [diamond[0], diamond[2]],
        Stroke::new(0.8_f32, BORDER_COLOR.linear_multiply(0.7)),
    );
    painter.line_segment(
        [diamond[3], diamond[1]],
        Stroke::new(0.8_f32, BORDER_COLOR.linear_multiply(0.7)),
    );
    painter.text(
        Pos2::new(center.x - radius * 0.65, center.y - radius * 0.65),
        egui::Align2::CENTER_CENTER,
        "L",
        egui::FontId::proportional(9.0),
        TEXT_MUTED,
    );
    painter.text(
        Pos2::new(center.x + radius * 0.65, center.y - radius * 0.65),
        egui::Align2::CENTER_CENTER,
        "R",
        egui::FontId::proportional(9.0),
        TEXT_MUTED,
    );

    if !vectorscope_frames.is_empty() {
        let f_idx = ((progress.clamp(0.0, 0.999) * vectorscope_frames.len() as f32) as usize)
            .min(vectorscope_frames.len() - 1);
        for &(l, r) in &vectorscope_frames[f_idx] {
            let mid = (l + r) * 0.5;
            let side = (r - l) * 0.5;
            let px = center.x + side * radius * 1.4;
            let py = center.y - mid * radius * 1.4;
            painter.circle_filled(Pos2::new(px, py), 1.8, accent.linear_multiply(0.85));
        }
    }

    painter.text(
        Pos2::new(scope_rect.center().x, rect.bottom() - 3.0),
        egui::Align2::CENTER_BOTTOM,
        format!("Corr: {:.2}", stereo_correlation),
        egui::FontId::proportional(9.5),
        TEXT_MUTED,
    );

    // ---- 2. LUFS + True Peak Bar ----
    let bar_w = (meter_rect.width() * 0.42).clamp(8.0, 16.0);
    let bar_x = meter_rect.center().x - bar_w * 0.5;
    let bar_bg = Rect::from_min_max(
        Pos2::new(bar_x, meter_rect.top()),
        Pos2::new(bar_x + bar_w, meter_rect.bottom()),
    );
    painter.rect_filled(bar_bg, Rounding::same(3.0), CARD_BG);

    // Map -48 LUFS .. 0 LUFS -> 0.0 .. 1.0
    let norm_lufs = ((lufs_integrated + 48.0) / 48.0).clamp(0.02, 1.0);
    let fill_h = norm_lufs * bar_bg.height();
    let lufs_color = if lufs_integrated > -9.0 {
        WARN_AMBER
    } else if lufs_integrated >= -16.0 {
        SUCCESS_GREEN
    } else {
        NEON_CYAN
    };
    let fill_rect = Rect::from_min_max(
        Pos2::new(bar_x, bar_bg.bottom() - fill_h),
        Pos2::new(bar_x + bar_w, bar_bg.bottom()),
    );
    painter.rect_filled(fill_rect, Rounding::same(3.0), lufs_color);

    // -14 LUFS broadcast target tick
    let target_norm = (-14.0 + 48.0) / 48.0;
    let target_y = bar_bg.bottom() - target_norm * bar_bg.height();
    painter.line_segment(
        [
            Pos2::new(bar_x - 4.0, target_y),
            Pos2::new(bar_x + bar_w + 4.0, target_y),
        ],
        Stroke::new(1.5_f32, Color32::WHITE),
    );

    painter.text(
        Pos2::new(meter_rect.center().x, rect.bottom() - 3.0),
        egui::Align2::CENTER_BOTTOM,
        format!("{:.1} | {:.1}dB", lufs_integrated, true_peak_db),
        egui::FontId::proportional(9.0),
        TEXT_MUTED,
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrtPalette {
    P31Green,
    TelemetryCyan,
    VintageAmber,
    PlasmaViolet,
    LaserCrimson,
}

impl CrtPalette {
    pub fn all() -> &'static [Self] {
        &[
            Self::P31Green,
            Self::TelemetryCyan,
            Self::VintageAmber,
            Self::PlasmaViolet,
            Self::LaserCrimson,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::P31Green => "P31 Green",
            Self::TelemetryCyan => "Telemetry Cyan",
            Self::VintageAmber => "Vintage Amber",
            Self::PlasmaViolet => "Plasma Violet",
            Self::LaserCrimson => "Laser Crimson",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Self::P31Green => Color32::from_rgb(74, 222, 128),
            Self::TelemetryCyan => NEON_CYAN,
            Self::VintageAmber => Color32::from_rgb(251, 191, 36),
            Self::PlasmaViolet => NEON_PURPLE,
            Self::LaserCrimson => Color32::from_rgb(244, 63, 94),
        }
    }
}

/// Ballistic Spring Analog VU Meter (L/R dual needles + peak LED + calibration reference).
pub fn draw_analog_vu_meter(
    ui: &mut egui::Ui,
    vu_l: f32,
    vu_r: f32,
    peak_l: f32,
    peak_r: f32,
    ref_dbfs: f32,
    height: f32,
) {
    let desired_size = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(desired_size, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, Rounding::same(10.0), Color32::from_rgb(26, 22, 16));
    painter.rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.2_f32, Color32::from_rgb(120, 96, 56)));

    let half_w = rect.width() * 0.5;
    for (idx, (label, level, peak)) in [("CH L", vu_l, peak_l), ("CH R", vu_r, peak_r)]
        .into_iter()
        .enumerate()
    {
        let sub = Rect::from_min_max(
            Pos2::new(rect.left() + idx as f32 * half_w + 6.0, rect.top() + 6.0),
            Pos2::new(rect.left() + (idx + 1) as f32 * half_w - 6.0, rect.bottom() - 6.0),
        );
        painter.rect_filled(sub, Rounding::same(6.0), Color32::from_rgb(245, 232, 198));

        let pivot = Pos2::new(sub.center().x, sub.bottom() - 6.0);
        let radius = (sub.height() * 0.85).min(sub.width() * 0.45);

        // Scale arc (-20 .. +3 VU)
        let steps = 24;
        for s in 0..steps {
            let t0 = s as f32 / steps as f32;
            let t1 = (s + 1) as f32 / steps as f32;
            let a0 = -std::f32::consts::FRAC_PI_4 * 1.3 + t0 * std::f32::consts::FRAC_PI_2 * 1.3;
            let a1 = -std::f32::consts::FRAC_PI_4 * 1.3 + t1 * std::f32::consts::FRAC_PI_2 * 1.3;
            let p0 = Pos2::new(pivot.x + a0.sin() * radius, pivot.y - a0.cos() * radius);
            let p1 = Pos2::new(pivot.x + a1.sin() * radius, pivot.y - a1.cos() * radius);
            let col = if t0 > 0.72 { ERROR_RED } else { Color32::from_rgb(40, 35, 25) };
            painter.line_segment([p0, p1], Stroke::new(2.0_f32, col));
        }

        // Convert RMS level to VU angle relative to ref_dbfs (-18 / -14 / -12)
        let db = 20.0 * level.max(1e-5).log10();
        let vu_norm = ((db - (ref_dbfs - 20.0)) / 23.0).clamp(0.0, 1.0);
        let angle = -std::f32::consts::FRAC_PI_4 * 1.3 + vu_norm * std::f32::consts::FRAC_PI_2 * 1.3;
        let tip = Pos2::new(pivot.x + angle.sin() * (radius * 0.96), pivot.y - angle.cos() * (radius * 0.96));
        painter.line_segment([pivot, tip], Stroke::new(2.0_f32, Color32::from_rgb(20, 20, 20)));
        painter.circle_filled(pivot, 4.0, Color32::from_rgb(60, 50, 35));

        // Peak LED
        let led_pos = Pos2::new(sub.right() - 12.0, sub.top() + 12.0);
        let led_col = if peak > 0.95 { ERROR_RED } else { Color32::from_rgb(80, 30, 30) };
        painter.circle_filled(led_pos, 4.5, led_col);

        painter.text(
            Pos2::new(sub.left() + 8.0, sub.top() + 6.0),
            egui::Align2::LEFT_TOP,
            format!("{} ({:.0}dB)", label, ref_dbfs),
            egui::FontId::proportional(9.5),
            Color32::from_rgb(60, 50, 35),
        );
    }
}

/// Interactive 12-Band Parametric EQ curve canvas with draggable band nodes.
pub fn draw_parametric_eq_curve(
    ui: &mut egui::Ui,
    bands: &mut [nexgen_core::audio::EqBandConfig],
    proc: &nexgen_core::audio::StreamingDseProcessor,
    height: f32,
) -> bool {
    let desired_size = Vec2::new(ui.available_width(), height);
    let (rect, response) = ui.allocate_exact_size(desired_size, egui::Sense::click_and_drag());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, Rounding::same(10.0), BG_DARK);
    painter.rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.0_f32, BORDER_COLOR));

    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + 36.0, rect.top() + 10.0),
        Pos2::new(rect.right() - 12.0, rect.bottom() - 18.0),
    );
    let f_min = 20.0_f32;
    let f_max = 20_000.0_f32;

    let hz_to_x = |hz: f32| -> f32 {
        let t = (hz.clamp(f_min, f_max) / f_min).ln() / (f_max / f_min).ln();
        inner.left() + t * inner.width()
    };
    let db_to_y = |db: f32| -> f32 {
        let t = (12.0 - db.clamp(-12.0, 12.0)) / 24.0;
        inner.top() + t * inner.height()
    };

    // Horizontal dB grid lines & scale (+12, +6, 0, -6, -12 dB)
    for db in [-12.0_f32, -6.0, 0.0, 6.0, 12.0] {
        let y = db_to_y(db);
        let col = if db == 0.0 {
            TEXT_MUTED.linear_multiply(0.65)
        } else {
            BORDER_COLOR.linear_multiply(0.8)
        };
        painter.line_segment([Pos2::new(inner.left(), y), Pos2::new(inner.right(), y)], Stroke::new(1.0_f32, col));
        painter.text(
            Pos2::new(inner.left() - 4.0, y),
            egui::Align2::RIGHT_CENTER,
            format!("{:+.0}", db),
            egui::FontId::proportional(9.0),
            TEXT_MUTED,
        );
    }

    // Vertical frequency grid lines & scale
    for (hz, lbl) in [
        (32.0_f32, "32"),
        (64.0, "64"),
        (125.0, "125"),
        (250.0, "250"),
        (500.0, "500"),
        (1000.0, "1k"),
        (2000.0, "2k"),
        (4000.0, "4k"),
        (8000.0, "8k"),
        (16000.0, "16k"),
    ] {
        let x = hz_to_x(hz);
        painter.line_segment(
            [Pos2::new(x, inner.top()), Pos2::new(x, inner.bottom())],
            Stroke::new(0.7_f32, BORDER_COLOR.linear_multiply(0.55)),
        );
        painter.text(
            Pos2::new(x, rect.bottom() - 3.0),
            egui::Align2::CENTER_BOTTOM,
            lbl,
            egui::FontId::proportional(8.5),
            TEXT_MUTED,
        );
    }

    // Response curve
    let samples = 96_usize;
    let mut pts = Vec::with_capacity(samples);
    for i in 0..samples {
        let t = i as f32 / (samples - 1) as f32;
        let hz = f_min * (f_max / f_min).powf(t);
        let db = proc.eq_curve_db(hz).clamp(-12.0, 12.0);
        pts.push(Pos2::new(hz_to_x(hz), db_to_y(db)));
    }
    painter.add(egui::Shape::line(pts, Stroke::new(2.2_f32, NEON_CYAN)));

    // Band nodes (draggable)
    let mut changed = false;
    let pointer_pos = response.interact_pointer_pos();
    for (idx, band) in bands.iter_mut().enumerate() {
        let bx = hz_to_x(band.freq_hz);
        let by = db_to_y(band.gain_db);
        let node = Pos2::new(bx, by);
        if (response.dragged() || response.clicked()) && pointer_pos.is_some() {
            if let Some(p) = pointer_pos {
                if p.distance(node) < 16.0 {
                    let new_db = (12.0 - ((p.y - inner.top()) / inner.height()) * 24.0).clamp(-12.0, 12.0);
                    band.gain_db = (new_db * 10.0).round() / 10.0;
                    changed = true;
                }
            }
        }
        let col = if band.enabled { NEON_PURPLE } else { TEXT_MUTED };
        painter.circle_filled(node, 6.0, col);
        painter.circle_stroke(node, 6.0, Stroke::new(1.2_f32, Color32::WHITE));
    }
    changed
}

/// CRT Phosphor Stereo Goniometer (DAC Studio scope with 5 phosphor palettes).
pub fn draw_crt_goniometer(
    ui: &mut egui::Ui,
    vectorscope_frames: &[Vec<(f32, f32)>],
    progress: f32,
    palette: CrtPalette,
    height: f32,
) {
    let desired_size = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(desired_size, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, Rounding::same(10.0), Color32::from_rgb(6, 10, 8));
    let phos = palette.color();
    painter.rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.2_f32, phos.linear_multiply(0.5)));

    let c = rect.center();
    let r = (rect.width().min(rect.height()) * 0.42).max(16.0);
    painter.circle_stroke(c, r, Stroke::new(0.8_f32, phos.linear_multiply(0.25)));
    painter.line_segment([Pos2::new(c.x - r, c.y), Pos2::new(c.x + r, c.y)], Stroke::new(0.8_f32, phos.linear_multiply(0.25)));
    painter.line_segment([Pos2::new(c.x, c.y - r), Pos2::new(c.x, c.y + r)], Stroke::new(0.8_f32, phos.linear_multiply(0.25)));

    if !vectorscope_frames.is_empty() {
        let f_idx = ((progress.clamp(0.0, 0.999) * vectorscope_frames.len() as f32) as usize)
            .min(vectorscope_frames.len() - 1);
        for &(l, rd) in &vectorscope_frames[f_idx] {
            let m = (l + rd) * 0.5;
            let s = (rd - l) * 0.5;
            let pt = Pos2::new(c.x + s * r * 1.4, c.y - m * r * 1.4);
            painter.circle_filled(pt, 2.2, phos.linear_multiply(0.9));
        }
    }

    painter.text(
        Pos2::new(rect.left() + 8.0, rect.top() + 6.0),
        egui::Align2::LEFT_TOP,
        format!("CRT GONIOMETER • {}", palette.label()),
        egui::FontId::proportional(9.5),
        phos,
    );
}

/// Tube Transfer Curve & 2nd/3rd/4th/5th Harmonic Distortion Spectrum Overlay.
pub fn draw_tube_transfer_and_harmonics(
    ui: &mut egui::Ui,
    drive: f32,
    bias: f32,
    harmonics: [f32; 4],
    height: f32,
) {
    let desired_size = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(desired_size, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, Rounding::same(8.0), BG_DARK);
    painter.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, BORDER_COLOR));

    let split = rect.left() + rect.width() * 0.55;
    let curve_rect = Rect::from_min_max(Pos2::new(rect.left() + 8.0, rect.top() + 18.0), Pos2::new(split - 6.0, rect.bottom() - 8.0));
    let harm_rect = Rect::from_min_max(Pos2::new(split + 6.0, rect.top() + 18.0), Pos2::new(rect.right() - 8.0, rect.bottom() - 16.0));

    painter.text(Pos2::new(rect.left() + 8.0, rect.top() + 4.0), egui::Align2::LEFT_TOP, "TUBE TRANSFER", egui::FontId::proportional(9.0), WARN_AMBER);
    painter.text(Pos2::new(split + 6.0, rect.top() + 4.0), egui::Align2::LEFT_TOP, "HARMONICS (2nd-5th)", egui::FontId::proportional(9.0), WARN_AMBER);

    let drv = 1.0 + drive * 3.0;
    let b = bias * 0.18;
    let norm = 1.0 / drv.tanh();
    let mut pts = Vec::with_capacity(48);
    for i in 0..48 {
        let x = -1.0 + 2.0 * (i as f32 / 47.0);
        let y = ((x * drv + b * x * x).tanh() * norm).clamp(-1.0, 1.0);
        let px = curve_rect.left() + ((x + 1.0) * 0.5) * curve_rect.width();
        let py = curve_rect.bottom() - ((y + 1.0) * 0.5) * curve_rect.height();
        pts.push(Pos2::new(px, py));
    }
    painter.add(egui::Shape::line(pts, Stroke::new(2.0_f32, WARN_AMBER)));

    let bw = (harm_rect.width() / 4.0) * 0.65;
    let step = harm_rect.width() / 4.0;
    for (i, (&val, lbl)) in harmonics.iter().zip(["2nd", "3rd", "4th", "5th"]).enumerate() {
        let x = harm_rect.left() + i as f32 * step + (step - bw) * 0.5;
        let h = (val.clamp(0.03, 1.0) * harm_rect.height()).max(2.0);
        let r = Rect::from_min_max(Pos2::new(x, harm_rect.bottom() - h), Pos2::new(x + bw, harm_rect.bottom()));
        painter.rect_filled(r, Rounding::same(2.0), WARN_AMBER);
        painter.text(Pos2::new(x + bw * 0.5, rect.bottom() - 3.0), egui::Align2::CENTER_BOTTOM, lbl, egui::FontId::proportional(8.5), TEXT_MUTED);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WaterfallPalette {
    #[default]
    CyanTelemetry,
    ThermalMagma,
    EmeraldStudio,
    AmberCrt,
}

impl WaterfallPalette {
    pub fn all() -> &'static [Self] {
        &[Self::CyanTelemetry, Self::ThermalMagma, Self::EmeraldStudio, Self::AmberCrt]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::CyanTelemetry => "Cyan Telemetry",
            Self::ThermalMagma => "Thermal Magma",
            Self::EmeraldStudio => "Emerald Studio",
            Self::AmberCrt => "Amber CRT",
        }
    }

    pub fn map_color(self, t: f32) -> Color32 {
        let v = t.clamp(0.0, 1.0);
        match self {
            Self::CyanTelemetry => Color32::from_rgb(
                (v * 60.0) as u8,
                (20.0 + v * 210.0) as u8,
                (40.0 + v * 215.0) as u8,
            ),
            Self::ThermalMagma => Color32::from_rgb(
                (30.0 + v * 225.0) as u8,
                (v * v * 190.0) as u8,
                (40.0 + (1.0 - v) * 140.0 * v) as u8,
            ),
            Self::EmeraldStudio => Color32::from_rgb(
                (v * 90.0) as u8,
                (30.0 + v * 215.0) as u8,
                (25.0 + v * 115.0) as u8,
            ),
            Self::AmberCrt => Color32::from_rgb(
                (40.0 + v * 215.0) as u8,
                (24.0 + v * 165.0) as u8,
                (v * 40.0) as u8,
            ),
        }
    }
}

/// 5-Node Signal-Path Flow + ENOB / 4x ISP / THD+N (f0-5f0) Verifier (zero-stutter).
pub fn draw_signal_path_verifier(
    ui: &mut egui::Ui,
    enob_bits: f32,
    isp_db: f32,
    harmonics: [f32; 4],
    nodes: [&str; 5],
    height: f32,
) {
    let desired_size = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(desired_size, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, Rounding::same(8.0), Color32::from_rgb(6, 10, 16));
    painter.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, BORDER_COLOR));

    // Top 5-node signal flow strip
    let flow_h = 30.0;
    let node_w = (rect.width() - 40.0) / 5.0;
    for (i, label) in nodes.iter().enumerate() {
        let nx = rect.left() + 8.0 + i as f32 * (node_w + 6.0);
        let nr = Rect::from_min_size(Pos2::new(nx, rect.top() + 6.0), Vec2::new(node_w, 22.0));
        painter.rect_filled(nr, Rounding::same(4.0), Color32::from_rgb(18, 28, 42));
        painter.rect_stroke(nr, Rounding::same(4.0), Stroke::new(0.8_f32, NEON_CYAN.linear_multiply(0.55)));
        painter.text(nr.center(), egui::Align2::CENTER_CENTER, *label, egui::FontId::proportional(10.0), Color32::WHITE);
        if i < 4 {
            let ax0 = Pos2::new(nr.right() + 1.0, nr.center().y);
            let ax1 = Pos2::new(nr.right() + 5.0, nr.center().y);
            painter.line_segment([ax0, ax1], Stroke::new(1.2_f32, NEON_CYAN));
        }
    }

    // Bottom verifier strip: ENOB, 4x ISP >0 dBTP, THD+N f0-5f0
    let bot_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 8.0, rect.top() + flow_h + 6.0),
        Pos2::new(rect.right() - 8.0, rect.bottom() - 8.0),
    );
    painter.rect_filled(bot_rect, Rounding::same(4.0), Color32::from_rgb(12, 18, 28));

    let isp_col = if isp_db > 0.0 { ERROR_RED } else { SUCCESS_GREEN };
    painter.text(
        Pos2::new(bot_rect.left() + 10.0, bot_rect.top() + 10.0),
        egui::Align2::LEFT_TOP,
        format!("ENOB Retention: {:.1} bits", enob_bits),
        egui::FontId::proportional(11.0),
        NEON_CYAN,
    );
    painter.text(
        Pos2::new(bot_rect.left() + 10.0, bot_rect.top() + 28.0),
        egui::Align2::LEFT_TOP,
        format!("4x Oversampled ISP: {:+.2} dBTP {}", isp_db, if isp_db > 0.0 { "[>0 dBTP!]" } else { "[SAFE]" }),
        egui::FontId::proportional(11.0),
        isp_col,
    );

    // Right side THD+N f0-5f0 harmonic bars
    let bar_area = Rect::from_min_max(
        Pos2::new(bot_rect.center().x + 20.0, bot_rect.top() + 18.0),
        Pos2::new(bot_rect.right() - 12.0, bot_rect.bottom() - 14.0),
    );
    painter.text(
        Pos2::new(bar_area.left(), bot_rect.top() + 4.0),
        egui::Align2::LEFT_TOP,
        "THD+N Harmonics (f0 - 5f0)",
        egui::FontId::proportional(9.5),
        WARN_AMBER,
    );
    let vals = [0.85_f32, harmonics[0], harmonics[1], harmonics[2], harmonics[3]];
    let labels = ["f0", "2f0", "3f0", "4f0", "5f0"];
    let bw = (bar_area.width() / 5.0) * 0.55;
    let step = bar_area.width() / 5.0;
    for (i, (&v, lbl)) in vals.iter().zip(labels.iter()).enumerate() {
        let bx = bar_area.left() + i as f32 * step + (step - bw) * 0.5;
        let bh = (v.clamp(0.05, 1.0) * bar_area.height()).max(2.0);
        let br = Rect::from_min_max(Pos2::new(bx, bar_area.bottom() - bh), Pos2::new(bx + bw, bar_area.bottom()));
        let col = if i == 0 { NEON_CYAN } else { WARN_AMBER };
        painter.rect_filled(br, Rounding::same(2.0), col);
        painter.text(Pos2::new(bx + bw * 0.5, bot_rect.bottom() - 2.0), egui::Align2::CENTER_BOTTOM, lbl, egui::FontId::proportional(8.5), TEXT_MUTED);
    }
}

/// Pro Stereo Goniometer + Phase Correlation Bar + Mid/Side RMS Readout.
pub fn draw_pro_goniometer_and_phase(
    ui: &mut egui::Ui,
    frames: &[Vec<(f32, f32)>],
    progress: f32,
    palette: CrtPalette,
    decay_ms: f32,
    mono_sum_check: bool,
    height: f32,
) {
    let desired_size = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(desired_size, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, Rounding::same(8.0), Color32::from_rgb(5, 8, 12));
    painter.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, BORDER_COLOR));

    let scope_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 8.0, rect.top() + 8.0),
        Pos2::new(rect.left() + height.min(rect.width() * 0.45), rect.bottom() - 8.0),
    );
    let center = scope_rect.center();
    let rad = (scope_rect.width().min(scope_rect.height()) * 0.44).max(16.0);
    let col = palette.color();

    painter.circle_stroke(center, rad, Stroke::new(0.8_f32, col.linear_multiply(0.25)));
    painter.line_segment([Pos2::new(center.x - rad, center.y), Pos2::new(center.x + rad, center.y)], Stroke::new(0.6_f32, col.linear_multiply(0.20)));
    painter.line_segment([Pos2::new(center.x, center.y - rad), Pos2::new(center.x, center.y + rad)], Stroke::new(0.6_f32, col.linear_multiply(0.20)));

    let mut corr_num = 0.0_f32;
    let mut l_sq = 0.0_f32;
    let mut r_sq = 0.0_f32;
    let mut mid_sq = 0.0_f32;
    let mut side_sq = 0.0_f32;
    let mut count = 0usize;

    if !frames.is_empty() {
        let idx = ((progress.clamp(0.0, 0.999) * frames.len() as f32) as usize).min(frames.len() - 1);
        let trails = ((decay_ms / 400.0).round() as usize).clamp(1, 5);
        let start = idx.saturating_sub(trails - 1);
        for ti in start..=idx {
            let age = (idx - ti) as f32;
            let alpha = (1.0 - age / (trails as f32 + 0.5)).clamp(0.18, 1.0);
            let pts = &frames[ti];
            for &(l, r_raw) in pts {
                let r = if mono_sum_check { l } else { r_raw };
                let mid = (l + r) * 0.7071;
                let side = (l - r) * 0.7071;
                let px = center.x + side * rad * 0.92;
                let py = center.y - mid * rad * 0.92;
                painter.circle_filled(Pos2::new(px, py), 1.4, col.linear_multiply(alpha));
                corr_num += l * r;
                l_sq += l * l;
                r_sq += r * r;
                mid_sq += mid * mid;
                side_sq += side * side;
                count += 1;
            }
        }
    }

    let corr = if l_sq > 1e-9 && r_sq > 1e-9 {
        (corr_num / (l_sq * r_sq).sqrt()).clamp(-1.0, 1.0)
    } else {
        1.0
    };
    let mid_rms = if count > 0 { (mid_sq / count as f32).sqrt() } else { 0.0 };
    let side_rms = if count > 0 { (side_sq / count as f32).sqrt() } else { 0.0 };
    let width_pct = ((side_rms / (mid_rms + side_rms + 1e-6)) * 200.0).clamp(0.0, 200.0);

    let (badge, badge_col) = if mono_sum_check {
        ("MONO CHECK", WARN_AMBER)
    } else if corr < 0.0 {
        ("PHASE RISK", ERROR_RED)
    } else if corr < 0.35 {
        ("WIDE FIELD", NEON_CYAN)
    } else {
        ("MONO SAFE", SUCCESS_GREEN)
    };

    let info_x = scope_rect.right() + 14.0;
    let info_w = (rect.right() - info_x - 10.0).max(80.0);
    painter.text(
        Pos2::new(info_x, rect.top() + 12.0),
        egui::Align2::LEFT_TOP,
        format!("PHASE CORRELATION: {:+.2}   [{}]", corr, badge),
        egui::FontId::proportional(11.0),
        badge_col,
    );

    // -1.0 to +1.0 bar
    let bar_rect = Rect::from_min_size(Pos2::new(info_x, rect.top() + 34.0), Vec2::new(info_w, 12.0));
    painter.rect_filled(bar_rect, Rounding::same(4.0), Color32::from_rgb(20, 24, 34));
    let norm = (corr + 1.0) * 0.5;
    let marker_x = bar_rect.left() + norm * bar_rect.width();
    painter.line_segment([Pos2::new(bar_rect.center().x, bar_rect.top()), Pos2::new(bar_rect.center().x, bar_rect.bottom())], Stroke::new(1.0_f32, TEXT_MUTED));
    painter.circle_filled(Pos2::new(marker_x, bar_rect.center().y), 5.0, badge_col);

    painter.text(
        Pos2::new(info_x, rect.top() + 56.0),
        egui::Align2::LEFT_TOP,
        format!("Mid RMS: {:.3}   |   Side RMS: {:.3}", mid_rms, side_rms),
        egui::FontId::proportional(10.5),
        Color32::WHITE,
    );
    painter.text(
        Pos2::new(info_x, rect.top() + 74.0),
        egui::Align2::LEFT_TOP,
        format!("Stereo Width: {:.0}%   |   Decay: {:.0} ms", width_pct, decay_ms),
        egui::FontId::proportional(10.5),
        TEXT_MUTED,
    );
}

/// Live 30 s Multi-Threading Worker Concurrency Sparkline.
pub fn draw_concurrency_sparkline(ui: &mut egui::Ui, samples: &[f32], max_threads: usize, height: f32) {
    let desired_size = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(desired_size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, Rounding::same(6.0), BG_DARK);
    painter.rect_stroke(rect, Rounding::same(6.0), Stroke::new(1.0_f32, BORDER_COLOR));
    if samples.len() < 2 {
        return;
    }
    let denom = (max_threads.max(1)) as f32;
    let mut pts = Vec::with_capacity(samples.len());
    for (i, &v) in samples.iter().enumerate() {
        let x = rect.left() + 4.0 + (i as f32 / (samples.len() - 1) as f32) * (rect.width() - 8.0);
        let y = rect.bottom() - 4.0 - (v / denom).clamp(0.0, 1.0) * (rect.height() - 8.0);
        pts.push(Pos2::new(x, y));
    }
    painter.add(egui::Shape::line(pts, Stroke::new(1.6_f32, NEON_CYAN)));
}
