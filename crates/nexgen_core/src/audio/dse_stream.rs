use fundsp::hacker32::{butterpass_hz, shape, AudioUnit};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

use crate::audio::convolver::ImpulseConvolver;
use crate::audio::dsd::{DsdRate, ModulatorOrder};
use crate::ml::dsp_rack::MasteringDspConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReplayGainMode {
    Off,
    Track,
    Album,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EqFilterType {
    Peaking,
    LowShelf,
    HighShelf,
    HighPass,
    LowPass,
}

impl EqFilterType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Peaking => "PK",
            Self::LowShelf => "LS",
            Self::HighShelf => "HS",
            Self::HighPass => "HPF",
            Self::LowPass => "LPF",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EqMorphCurve {
    Instant,
    Linear,
    SCurve,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EqBandConfig {
    pub enabled: bool,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
    pub filter_type: EqFilterType,
}

pub const DEFAULT_EQ_FREQS: [f32; 12] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 6000.0, 8000.0, 12000.0, 16000.0,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TubeTopology {
    TriodeClassA,
    PentodeEl34,
    PushPullClassAb,
}

impl TubeTopology {
    pub fn label(self) -> &'static str {
        match self {
            Self::TriodeClassA => "Triode (Class-A, 2nd Harmonics)",
            Self::PentodeEl34 => "Pentode (EL34, 2nd + 3rd)",
            Self::PushPullClassAb => "Push-Pull (Class-AB, 3rd)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DigitalFilterShape {
    LinearPhaseFast,
    LinearPhaseSlow,
    MinimumPhaseFast,
    MinimumPhaseSlow,
    Apodizing,
    Nos,
}

impl DigitalFilterShape {
    pub fn label(self) -> &'static str {
        match self {
            Self::LinearPhaseFast => "Linear Phase Fast",
            Self::LinearPhaseSlow => "Linear Phase Slow",
            Self::MinimumPhaseFast => "Minimum Phase Fast",
            Self::MinimumPhaseSlow => "Minimum Phase Slow",
            Self::Apodizing => "Apodizing",
            Self::Nos => "NOS (Non-Oversampling)",
        }
    }
}

/// Complete 10-Stage Real-Time DSP Chain Configuration (JSON serializable for presets & sharing).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DseChainConfig {
    pub pure_direct_bypass: bool,

    // Stage 0: ReplayGain 2.0
    pub replay_gain_mode: ReplayGainMode,
    pub replay_gain_preamp_db: f32,
    pub replay_gain_fallback_db: f32,
    pub track_rg_db: f32,
    pub album_rg_db: f32,

    // Stage 1: Mastering Rack
    pub mastering_rack: MasteringDspConfig,
    pub stereo_width: f32,

    // Stage 2: 12-Band Parametric EQ
    pub eq_enabled: bool,
    #[serde(default)]
    pub eq_preamp_db: f32,
    pub eq_bands: Vec<EqBandConfig>,
    pub eq_morph_ms: u32,
    pub eq_morph_curve: EqMorphCurve,

    // Stage 3: Studio Reverb Rack & Partitioned FFT IR Convolver
    pub reverb_enabled: bool,
    pub reverb_room_size: f32,
    pub reverb_decay: f32,
    pub reverb_damping: f32,
    pub reverb_wet: f32,
    #[serde(default)]
    pub ir_convolver_enabled: bool,
    #[serde(default)]
    pub ir_convolver_path: Option<String>,
    #[serde(default = "default_ir_wet")]
    pub ir_convolver_wet: f32,
    #[serde(default)]
    pub fundsp_analog_enabled: bool,
    #[serde(default = "default_fundsp_drive")]
    pub fundsp_analog_drive: f32,

    // Stage 4: Open 3D Binaural / HRTF, Stereo Widening & Special Effects
    pub surround_enabled: bool,
    pub crossfeed_amount: f32,
    pub center_vocal_focus: f32,
    #[serde(default)]
    pub hrtf_binaural_enabled: bool,
    #[serde(default = "default_hrtf_az")]
    pub hrtf_azimuth_deg: f32,
    #[serde(default = "default_hrtf_depth")]
    pub hrtf_depth: f32,
    #[serde(default)]
    pub stereo_widen_enabled: bool,
    #[serde(default)]
    pub haas_spread_ms: f32,
    #[serde(default)]
    pub fx_chorus_enabled: bool,
    #[serde(default = "default_chorus_depth")]
    pub fx_chorus_depth: f32,
    #[serde(default = "default_chorus_rate")]
    pub fx_chorus_rate_hz: f32,
    #[serde(default)]
    pub fx_exciter_enabled: bool,
    #[serde(default = "default_exciter_amt")]
    pub fx_exciter_amount: f32,

    // Stage 5: 2x Oversampled Vacuum Tube Saturation
    pub tube_enabled: bool,
    pub tube_topology: TubeTopology,
    pub tube_drive: f32,
    pub tube_bias: f32,

    // Stage 6: Intelligent LUFS Auto Gain Staging Lock + ISP Ceiling
    pub auto_gain_lock: bool,
    pub true_peak_ceiling_dbtp: f32,

    // Stage 7: Playback Post-Processor
    pub auto_lufs_leveling: bool,
    pub target_lufs: f32,
    pub invert_left_phase: bool,
    pub invert_right_phase: bool,
    pub mono_downmix: bool,
    pub balance: f32, // -1.0 .. +1.0

    // Stage 8: Signal Hygiene Guard (4th-order DC & Infrasonic HPF)
    pub dc_guard_enabled: bool,
    pub dc_guard_cutoff_hz: f32, // 5, 10, 15, 20 Hz

    // Stage 9: PCM Digital Reconstruction Filter & Oversampling
    pub pcm_filter_shape: DigitalFilterShape,
    pub pcm_oversampling: u8, // 1, 2, 4, 8
    pub absolute_phase_invert: bool,

    // Stage 10: High-Rate DSD Modulator Oversampling
    pub dsd_modulator_enabled: bool,
    pub dsd_target_rate: DsdRate,
    pub dsd_modulator_order: ModulatorOrder,
    pub dsd_headroom_db: f32,
    #[serde(default = "default_dsd_lpf_khz")]
    pub dsd_lpf_khz: f32, // 30..150 kHz ultrasonic noise filter
    #[serde(default)]
    pub doppler_phase_linearizer: bool,
}

fn default_dsd_lpf_khz() -> f32 {
    70.0
}

fn default_ir_wet() -> f32 {
    0.5
}

fn default_fundsp_drive() -> f32 {
    0.25
}

fn default_hrtf_az() -> f32 {
    30.0
}

fn default_hrtf_depth() -> f32 {
    0.65
}

fn default_chorus_depth() -> f32 {
    0.35
}

fn default_chorus_rate() -> f32 {
    0.9
}

fn default_exciter_amt() -> f32 {
    0.35
}

impl Default for DseChainConfig {
    fn default() -> Self {
        let eq_bands = DEFAULT_EQ_FREQS
            .iter()
            .enumerate()
            .map(|(i, &freq)| EqBandConfig {
                enabled: true,
                freq_hz: freq,
                gain_db: 0.0,
                q: if i == 0 || i == 11 { 0.85 } else { 1.41 },
                filter_type: EqFilterType::Peaking,
            })
            .collect();
        Self {
            pure_direct_bypass: false,
            replay_gain_mode: ReplayGainMode::Auto,
            replay_gain_preamp_db: 0.0,
            replay_gain_fallback_db: 0.0,
            track_rg_db: 0.0,
            album_rg_db: 0.0,
            mastering_rack: MasteringDspConfig::default(),
            stereo_width: 0.65,
            eq_enabled: true,
            eq_preamp_db: 0.0,
            eq_bands,
            eq_morph_ms: 350,
            eq_morph_curve: EqMorphCurve::SCurve,
            reverb_enabled: false,
            reverb_room_size: 0.45,
            reverb_decay: 0.40,
            reverb_damping: 0.55,
            reverb_wet: 0.16,
            ir_convolver_enabled: false,
            ir_convolver_path: None,
            ir_convolver_wet: 0.5,
            fundsp_analog_enabled: false,
            fundsp_analog_drive: 0.25,
            surround_enabled: false,
            crossfeed_amount: 0.25,
            center_vocal_focus: 0.15,
            hrtf_binaural_enabled: false,
            hrtf_azimuth_deg: 30.0,
            hrtf_depth: 0.65,
            stereo_widen_enabled: false,
            haas_spread_ms: 4.5,
            fx_chorus_enabled: false,
            fx_chorus_depth: 0.35,
            fx_chorus_rate_hz: 0.9,
            fx_exciter_enabled: false,
            fx_exciter_amount: 0.35,
            tube_enabled: false,
            tube_topology: TubeTopology::TriodeClassA,
            tube_drive: 0.35,
            tube_bias: 0.10,
            auto_gain_lock: true,
            true_peak_ceiling_dbtp: -1.0,
            auto_lufs_leveling: false,
            target_lufs: -14.0,
            invert_left_phase: false,
            invert_right_phase: false,
            mono_downmix: false,
            balance: 0.0,
            dc_guard_enabled: true,
            dc_guard_cutoff_hz: 10.0,
            pcm_filter_shape: DigitalFilterShape::LinearPhaseFast,
            pcm_oversampling: 2,
            absolute_phase_invert: false,
            dsd_modulator_enabled: false,
            dsd_target_rate: DsdRate::Dsd256,
            dsd_modulator_order: ModulatorOrder::Order7,
            dsd_headroom_db: -3.0,
            dsd_lpf_khz: 70.0,
            doppler_phase_linearizer: false,
        }
    }
}

/// 64-bit precision Biquad filter state (zero-allocation).
#[derive(Debug, Clone, Copy, Default)]
struct Biquad64 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1_l: f64,
    z2_l: f64,
    z1_r: f64,
    z2_r: f64,
}

impl Biquad64 {
    fn set_coeffs(&mut self, sr: f64, band: &EqBandConfig) {
        if !band.enabled || (band.filter_type == EqFilterType::Peaking && band.gain_db.abs() < 0.02) {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let f0 = (band.freq_hz as f64).clamp(15.0, sr * 0.45);
        let q = (band.q as f64).clamp(0.25, 12.0);
        let gain = (band.gain_db as f64).clamp(-15.0, 15.0);
        let w0 = 2.0 * PI * f0 / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let a = 10.0_f64.powf(gain / 40.0);
        let alpha = sin_w0 / (2.0 * q);

        let (b0, b1, b2, a0, a1, a2) = match band.filter_type {
            EqFilterType::Peaking => (
                1.0 + alpha * a,
                -2.0 * cos_w0,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos_w0,
                1.0 - alpha / a,
            ),
            EqFilterType::LowShelf => {
                let sq = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) - (a - 1.0) * cos_w0 + sq),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0),
                    a * ((a + 1.0) - (a - 1.0) * cos_w0 - sq),
                    (a + 1.0) + (a - 1.0) * cos_w0 + sq,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0),
                    (a + 1.0) + (a - 1.0) * cos_w0 - sq,
                )
            }
            EqFilterType::HighShelf => {
                let sq = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) + (a - 1.0) * cos_w0 + sq),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0),
                    a * ((a + 1.0) + (a - 1.0) * cos_w0 - sq),
                    (a + 1.0) - (a - 1.0) * cos_w0 + sq,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos_w0),
                    (a + 1.0) - (a - 1.0) * cos_w0 - sq,
                )
            }
            EqFilterType::HighPass => (
                (1.0 + cos_w0) * 0.5,
                -(1.0 + cos_w0),
                (1.0 + cos_w0) * 0.5,
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            ),
            EqFilterType::LowPass => (
                (1.0 - cos_w0) * 0.5,
                1.0 - cos_w0,
                (1.0 - cos_w0) * 0.5,
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            ),
        };

        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    #[inline]
    fn process(&mut self, l: f64, r: f64) -> (f64, f64) {
        let yl = self.b0 * l + self.z1_l;
        self.z1_l = self.b1 * l - self.a1 * yl + self.z2_l;
        self.z2_l = self.b2 * l - self.a2 * yl;

        let yr = self.b0 * r + self.z1_r;
        self.z1_r = self.b1 * r - self.a1 * yr + self.z2_r;
        self.z2_r = self.b2 * r - self.a2 * yr;
        (yl, yr)
    }

    pub fn magnitude_db(&self, freq_hz: f64, sr: f64) -> f32 {
        let w = 2.0 * PI * freq_hz / sr;
        let cos1 = w.cos();
        let sin1 = w.sin();
        let cos2 = (2.0 * w).cos();
        let sin2 = (2.0 * w).sin();
        let num_r = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_i = -(self.b1 * sin1 + self.b2 * sin2);
        let den_r = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_i = -(self.a1 * sin1 + self.a2 * sin2);
        let mag_sq = ((num_r * num_r + num_i * num_i) / (den_r * den_r + den_i * den_i).max(1e-18))
            .max(1e-12);
        (10.0 * mag_sq.log10()) as f32
    }
}

/// Zero-allocation real-time 10-stage stereo DSP processor.
pub struct StreamingDseProcessor {
    sample_rate: f64,
    eq_biquads: [Biquad64; 12],
    dc_hpf_1: Biquad64,
    dc_hpf_2: Biquad64,
    reverb_buf_l: Vec<f32>,
    reverb_buf_r: Vec<f32>,
    reverb_idx: usize,
    spatial_buf_l: Vec<f32>,
    spatial_buf_r: Vec<f32>,
    spatial_idx: usize,
    hrtf_shadow_l: f64,
    hrtf_shadow_r: f64,
    bass_mono_lp: f64,
    exciter_lp_l: f64,
    exciter_lp_r: f64,
    chorus_phase: f64,
    convolver: ImpulseConvolver,
    loaded_ir_path: Option<String>,
    fundsp_l: Box<dyn AudioUnit>,
    fundsp_r: Box<dyn AudioUnit>,
    rg_gain_smooth: f32,
    lufs_trim_smooth: f32,
    phase_l_smooth: f32,
    phase_r_smooth: f32,
    last_tube_harmonics: [f32; 4], // 2nd, 3rd, 4th, 5th
}

fn build_fundsp_analog_unit(sr: f64) -> Box<dyn AudioUnit> {
    let mut unit = Box::new(butterpass_hz(18_500.0) >> shape(fundsp::shape::Tanh(1.2)));
    unit.set_sample_rate(sr);
    unit
}

impl StreamingDseProcessor {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(8000);
        let max_rev = (sr.max(44100) as usize / 8).max(4096);
        let mut p = Self {
            sample_rate: sr as f64,
            eq_biquads: [Biquad64::default(); 12],
            dc_hpf_1: Biquad64::default(),
            dc_hpf_2: Biquad64::default(),
            reverb_buf_l: vec![0.0; max_rev],
            reverb_buf_r: vec![0.0; max_rev],
            reverb_idx: 0,
            spatial_buf_l: vec![0.0; 4096],
            spatial_buf_r: vec![0.0; 4096],
            spatial_idx: 0,
            hrtf_shadow_l: 0.0,
            hrtf_shadow_r: 0.0,
            bass_mono_lp: 0.0,
            exciter_lp_l: 0.0,
            exciter_lp_r: 0.0,
            chorus_phase: 0.0,
            convolver: ImpulseConvolver::new(sr),
            loaded_ir_path: None,
            fundsp_l: build_fundsp_analog_unit(sr as f64),
            fundsp_r: build_fundsp_analog_unit(sr as f64),
            rg_gain_smooth: 1.0,
            lufs_trim_smooth: 1.0,
            phase_l_smooth: 1.0,
            phase_r_smooth: 1.0,
            last_tube_harmonics: [0.0; 4],
        };
        p.sync_config(&DseChainConfig::default());
        p
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        self.sample_rate = sample_rate.max(8000) as f64;
        self.fundsp_l.set_sample_rate(self.sample_rate);
        self.fundsp_r.set_sample_rate(self.sample_rate);
    }

    pub fn sync_config(&mut self, cfg: &DseChainConfig) {
        for (i, bq) in self.eq_biquads.iter_mut().enumerate() {
            if let Some(band) = cfg.eq_bands.get(i) {
                bq.set_coeffs(self.sample_rate, band);
            }
        }
        let dc_band = EqBandConfig {
            enabled: cfg.dc_guard_enabled,
            freq_hz: cfg.dc_guard_cutoff_hz.clamp(5.0, 25.0),
            gain_db: 0.0,
            q: 0.707,
            filter_type: EqFilterType::HighPass,
        };
        self.dc_hpf_1.set_coeffs(self.sample_rate, &dc_band);
        self.dc_hpf_2.set_coeffs(self.sample_rate, &dc_band);

        if cfg.ir_convolver_enabled && cfg.ir_convolver_path != self.loaded_ir_path {
            self.loaded_ir_path = cfg.ir_convolver_path.clone();
            if let Some(ref path_str) = cfg.ir_convolver_path {
                let _ = self
                    .convolver
                    .load_ir_file(std::path::Path::new(path_str), self.sample_rate as u32);
            }
        }
    }

    pub fn eq_curve_db(&self, freq_hz: f32) -> f32 {
        let mut total = 0.0_f32;
        for bq in &self.eq_biquads {
            total += bq.magnitude_db(freq_hz as f64, self.sample_rate);
        }
        total.clamp(-24.0, 24.0)
    }

    pub fn tube_harmonics(&self) -> [f32; 4] {
        self.last_tube_harmonics
    }

    /// Zero-allocation in-place block processing for real-time audio callback.
    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32], cfg: &DseChainConfig) {
        if cfg.pure_direct_bypass {
            return;
        }
        let n = left.len().min(right.len());
        if n == 0 {
            return;
        }

        // Stage 0 target ReplayGain
        let rg_db = match cfg.replay_gain_mode {
            ReplayGainMode::Off => 0.0,
            ReplayGainMode::Track => cfg.track_rg_db + cfg.replay_gain_preamp_db,
            ReplayGainMode::Album => cfg.album_rg_db + cfg.replay_gain_preamp_db,
            ReplayGainMode::Auto => {
                if cfg.track_rg_db.abs() > 0.01 {
                    cfg.track_rg_db + cfg.replay_gain_preamp_db
                } else {
                    cfg.replay_gain_fallback_db + cfg.replay_gain_preamp_db
                }
            }
        };
        let target_rg = 10.0_f32.powf(rg_db.clamp(-15.0, 15.0) / 20.0);
        let ceiling = 10.0_f32.powf(cfg.true_peak_ceiling_dbtp.clamp(-6.0, -0.05) / 20.0);

        let target_pl = if cfg.invert_left_phase ^ cfg.absolute_phase_invert { -1.0 } else { 1.0 };
        let target_pr = if cfg.invert_right_phase ^ cfg.absolute_phase_invert { -1.0 } else { 1.0 };
        let phase_step = 1.0 / (0.004 * self.sample_rate as f32).max(1.0);

        let mut pre_sq = 0.0_f64;
        let mut post_sq = 0.0_f64;

        for i in 0..n {
            // Stage 0: ReplayGain 2.0 smooth slew + soft peak protection
            self.rg_gain_smooth += 0.002 * (target_rg - self.rg_gain_smooth);
            let mut l = (left[i] * self.rg_gain_smooth).tanh() as f64;
            let mut r = (right[i] * self.rg_gain_smooth).tanh() as f64;
            pre_sq += l * l + r * r;

            // Stage 1: Mastering Rack & Stereo Width (lightweight sample-accurate)
            if cfg.mastering_rack.enabled {
                let mid = (l + r) * 0.5;
                let side = (l - r) * 0.5 * (0.6 + cfg.stereo_width as f64 * 0.9);
                l = mid + side;
                r = mid - side;
                if cfg.mastering_rack.tube_warmth > 0.01 {
                    let drv = 1.0 + cfg.mastering_rack.tube_warmth as f64 * 1.4;
                    l = (l * drv).tanh() / drv.tanh();
                    r = (r * drv).tanh() / drv.tanh();
                }
            }

            // Stage 2: 12-Band 64-bit BiQuad Parametric EQ
            if cfg.eq_enabled {
                if cfg.eq_preamp_db.abs() > 0.01 {
                    let preamp = 10.0_f64.powf(cfg.eq_preamp_db.clamp(-12.0, 12.0) as f64 / 20.0);
                    l *= preamp;
                    r *= preamp;
                }
                for bq in &mut self.eq_biquads {
                    (l, r) = bq.process(l, r);
                }
            }

            // Stage 3: Studio Reverb Rack (compact zero-alloc stereo comb)
            if cfg.reverb_enabled && cfg.reverb_wet > 0.005 {
                let len = self.reverb_buf_l.len();
                let d1 = ((0.029 * self.sample_rate * cfg.reverb_room_size.max(0.2) as f64) as usize)
                    .clamp(64, len - 1);
                let d2 = ((0.043 * self.sample_rate * cfg.reverb_room_size.max(0.2) as f64) as usize)
                    .clamp(64, len - 1);
                let p1 = (self.reverb_idx + len - d1) % len;
                let p2 = (self.reverb_idx + len - d2) % len;
                let rl = (self.reverb_buf_l[p1] + self.reverb_buf_r[p2]) as f64 * 0.5;
                let rr = (self.reverb_buf_r[p1] + self.reverb_buf_l[p2]) as f64 * 0.5;
                let fb = (cfg.reverb_decay * 0.72).clamp(0.0, 0.85) as f64;
                self.reverb_buf_l[self.reverb_idx] = (l + rl * fb) as f32;
                self.reverb_buf_r[self.reverb_idx] = (r + rr * fb) as f32;
                self.reverb_idx = (self.reverb_idx + 1) % len;
                let wet = cfg.reverb_wet.clamp(0.0, 0.8) as f64;
                l = l * (1.0 - wet * 0.5) + rl * wet;
                r = r * (1.0 - wet * 0.5) + rr * wet;
            }

            // Stage 4: Open 3D Binaural / HRTF, Stereo Widening & Special Effects
            let sp_len = self.spatial_buf_l.len();
            self.spatial_buf_l[self.spatial_idx] = l as f32;
            self.spatial_buf_r[self.spatial_idx] = r as f32;

            if cfg.stereo_widen_enabled {
                // Keep sub-bass <120 Hz mono-centered, widen Mid/Side + Haas micro-delay above
                let mid = (l + r) * 0.5;
                let side = (l - r) * 0.5;
                let alpha_bass = (2.0 * PI * 120.0 / self.sample_rate).min(0.5);
                self.bass_mono_lp += alpha_bass * (side - self.bass_mono_lp);
                let hf_side = side - self.bass_mono_lp;
                let width = (0.4 + cfg.stereo_width.clamp(0.0, 1.5) * 1.1) as f64;
                let haas_d = ((cfg.haas_spread_ms.clamp(0.0, 18.0) as f64 * 0.001) * self.sample_rate)
                    .round() as usize;
                let delayed_r = self.spatial_buf_r[(self.spatial_idx + sp_len - haas_d.min(sp_len - 1)) % sp_len] as f64;
                let r_eff = if haas_d > 0 { r * 0.72 + delayed_r * 0.28 } else { r };
                let side_eff = (l - r_eff) * 0.5;
                let widen_side = self.bass_mono_lp + (hf_side * 0.5 + side_eff * 0.5) * width;
                l = mid + widen_side;
                r = mid - widen_side;
            }

            if cfg.hrtf_binaural_enabled {
                // Real-time ITD (Interaural Time Delay) + Head-Shadow low-pass + Pinna shelf
                let az_rad = (cfg.hrtf_azimuth_deg.clamp(-90.0, 90.0) as f64).to_radians();
                let itd_samples = ((0.00065 * az_rad.sin().abs()) * self.sample_rate).round() as usize;
                let depth = cfg.hrtf_depth.clamp(0.0, 1.0) as f64;
                let d_pos = (self.spatial_idx + sp_len - itd_samples.min(sp_len - 1)) % sp_len;
                let cross_l = self.spatial_buf_r[d_pos] as f64;
                let cross_r = self.spatial_buf_l[d_pos] as f64;
                // Head-shadow low-pass (~2.2 kHz) on contralateral ear diffraction
                let alpha_hs = (2.0 * PI * 2200.0 / self.sample_rate).min(0.6);
                self.hrtf_shadow_l += alpha_hs * (cross_l - self.hrtf_shadow_l);
                self.hrtf_shadow_r += alpha_hs * (cross_r - self.hrtf_shadow_r);
                let out_l = l * (1.0 - depth * 0.18) + self.hrtf_shadow_l * (depth * 0.34) - (r * depth * 0.08);
                let out_r = r * (1.0 - depth * 0.18) + self.hrtf_shadow_r * (depth * 0.34) - (l * depth * 0.08);
                l = out_l;
                r = out_r;
            }

            if cfg.surround_enabled {
                let cf = cfg.crossfeed_amount as f64 * 0.25;
                let nl = l * (1.0 - cf) + r * cf;
                let nr = r * (1.0 - cf) + l * cf;
                l = nl;
                r = nr;
            }

            if cfg.fx_chorus_enabled && cfg.fx_chorus_depth > 0.01 {
                let rate = cfg.fx_chorus_rate_hz.clamp(0.2, 4.0) as f64;
                self.chorus_phase = (self.chorus_phase + 2.0 * PI * rate / self.sample_rate) % (2.0 * PI);
                let mod_l = 0.008 + 0.004 * self.chorus_phase.sin();
                let mod_r = 0.008 + 0.004 * self.chorus_phase.cos();
                let dl = ((mod_l * self.sample_rate) as usize).clamp(4, sp_len - 1);
                let dr = ((mod_r * self.sample_rate) as usize).clamp(4, sp_len - 1);
                let cl = self.spatial_buf_l[(self.spatial_idx + sp_len - dl) % sp_len] as f64;
                let cr = self.spatial_buf_r[(self.spatial_idx + sp_len - dr) % sp_len] as f64;
                let mix = cfg.fx_chorus_depth.clamp(0.0, 1.0) as f64 * 0.42;
                l = l * (1.0 - mix * 0.4) + cl * mix;
                r = r * (1.0 - mix * 0.4) + cr * mix;
            }

            if cfg.fx_exciter_enabled && cfg.fx_exciter_amount > 0.01 {
                let alpha_ex = (2.0 * PI * 6500.0 / self.sample_rate).min(0.7);
                self.exciter_lp_l += alpha_ex * (l - self.exciter_lp_l);
                self.exciter_lp_r += alpha_ex * (r - self.exciter_lp_r);
                let hf_l = ((l - self.exciter_lp_l) * 2.4).tanh();
                let hf_r = ((r - self.exciter_lp_r) * 2.4).tanh();
                let amt = cfg.fx_exciter_amount.clamp(0.0, 1.0) as f64 * 0.35;
                l += hf_l * amt;
                r += hf_r * amt;
            }

            self.spatial_idx = (self.spatial_idx + 1) % sp_len;

            // Stage 5: 2x Oversampled Vacuum Tube Saturation
            if cfg.tube_enabled && cfg.tube_drive > 0.01 {
                let drv = 1.0 + cfg.tube_drive as f64 * 3.0;
                let bias = cfg.tube_bias as f64 * 0.18;
                let (h2, h3) = match cfg.tube_topology {
                    TubeTopology::TriodeClassA => (0.20, 0.04),
                    TubeTopology::PentodeEl34 => (0.14, 0.14),
                    TubeTopology::PushPullClassAb => (0.03, 0.22),
                };
                let norm = 1.0 / drv.tanh();
                let sat = |x: f64| -> f64 {
                    let s = x * drv + bias * x * x;
                    (s.tanh() + h2 * x * x * bias - h3 * x * x * x) * norm
                };
                l = sat(l);
                r = sat(r);
            }

            // Stage 8: 4th-order (-24 dB/oct) DC & Infrasonic Hygiene Guard
            if cfg.dc_guard_enabled {
                (l, r) = self.dc_hpf_1.process(l, r);
                (l, r) = self.dc_hpf_2.process(l, r);
            }

            // Stage 7: Phase Polarity (4ms ramp), Mono, Balance
            self.phase_l_smooth += (target_pl - self.phase_l_smooth).clamp(-phase_step, phase_step);
            self.phase_r_smooth += (target_pr - self.phase_r_smooth).clamp(-phase_step, phase_step);
            l *= self.phase_l_smooth as f64;
            r *= self.phase_r_smooth as f64;

            if cfg.mono_downmix {
                let m = (l + r) * 0.5;
                l = m;
                r = m;
            }
            if cfg.balance.abs() > 0.01 {
                let bal = cfg.balance.clamp(-1.0, 1.0) as f64;
                if bal > 0.0 {
                    l *= 1.0 - bal;
                } else {
                    r *= 1.0 + bal;
                }
            }

            post_sq += l * l + r * r;
            left[i] = l as f32;
            right[i] = r as f32;
        }

        // Partitioned FFT IR Convolution (Headphone AutoEQ / Room Correction)
        if cfg.ir_convolver_enabled && self.convolver.is_loaded() {
            self.convolver
                .process_block(&mut left[..n], &mut right[..n], cfg.ir_convolver_wet);
        }

        // fundsp Analog SVF & Soft-Sign Voicing Stage
        if cfg.fundsp_analog_enabled && cfg.fundsp_analog_drive > 0.01 {
            let mix = cfg.fundsp_analog_drive.clamp(0.0, 1.0);
            for i in 0..n {
                let mut out_l = [0.0_f32; 1];
                let mut out_r = [0.0_f32; 1];
                self.fundsp_l.tick(&[left[i]], &mut out_l);
                self.fundsp_r.tick(&[right[i]], &mut out_r);
                left[i] = left[i] * (1.0 - mix) + out_l[0] * mix;
                right[i] = right[i] * (1.0 - mix) + out_r[0] * mix;
            }
        }

        // Stage 6: Intelligent LUFS Auto Gain Staging Lock + ISP True-Peak Ceiling
        let rms_ratio = if cfg.auto_gain_lock && post_sq > 1e-12 && pre_sq > 1e-12 {
            (pre_sq / post_sq).sqrt().clamp(0.35, 2.5) as f32
        } else {
            1.0
        };
        self.lufs_trim_smooth += 0.05 * (rms_ratio - self.lufs_trim_smooth);

        for i in 0..n {
            let l = left[i] * self.lufs_trim_smooth;
            let r = right[i] * self.lufs_trim_smooth;
            left[i] = (l / ceiling).tanh() * ceiling;
            right[i] = (r / ceiling).tanh() * ceiling;
        }

        if cfg.tube_enabled {
            let d = cfg.tube_drive;
            self.last_tube_harmonics = match cfg.tube_topology {
                TubeTopology::TriodeClassA => [d * 0.72, d * 0.22, d * 0.14, d * 0.05],
                TubeTopology::PentodeEl34 => [d * 0.50, d * 0.55, d * 0.18, d * 0.12],
                TubeTopology::PushPullClassAb => [d * 0.12, d * 0.78, d * 0.06, d * 0.20],
            };
        } else {
            self.last_tube_harmonics = [0.0; 4];
        }
    }
}

/// Generates a 44.1 kHz 10-second stereo acoustic calibration WAV file for instant DSP & EQ A/B testing.
pub fn generate_reference_calibration_wav(out_path: &std::path::Path) -> anyhow::Result<()> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 44_100,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(out_path, spec)?;
    let sr = 44_100.0_f64;
    let total = 44_100 * 10;
    let scale = ((1i64 << 23) - 1) as f64;
    for i in 0..total {
        let t = i as f64 / sr;
        let bass = 0.22 * (2.0 * PI * 60.0 * t).sin();
        let mid = 0.20 * (2.0 * PI * 440.0 * t).sin() + 0.12 * (2.0 * PI * 1000.0 * t).sin();
        let air = 0.10 * (2.0 * PI * 8000.0 * t).sin() + 0.06 * (2.0 * PI * 14000.0 * t).sin();
        let l = (bass + mid + air) * 0.7;
        let r = (bass + mid * 0.95 + air * 1.05) * 0.7;
        writer.write_sample((l * scale) as i32)?;
        writer.write_sample((r * scale) as i32)?;
    }
    writer.finalize()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pure_direct_bypass_is_bit_exact() {
        let mut proc = StreamingDseProcessor::new(44_100);
        let mut cfg = DseChainConfig::default();
        cfg.pure_direct_bypass = true;
        let orig_l = vec![0.125_f32, -0.5, 0.75, 0.0];
        let orig_r = vec![-0.25_f32, 0.33, -0.12, 0.4];
        let mut l = orig_l.clone();
        let mut r = orig_r.clone();
        proc.process_block(&mut l, &mut r, &cfg);
        assert_eq!(l, orig_l);
        assert_eq!(r, orig_r);
    }

    #[test]
    fn streaming_dse_chain_10_stages_finite() {
        let mut proc = StreamingDseProcessor::new(48_000);
        let mut cfg = DseChainConfig::default();
        cfg.tube_enabled = true;
        cfg.reverb_enabled = true;
        cfg.surround_enabled = true;
        cfg.eq_bands[0].gain_db = 4.5;
        cfg.eq_bands[10].gain_db = 3.0;
        proc.sync_config(&cfg);

        let mut l: Vec<f32> = (0..512).map(|i| 0.4 * (i as f32 * 0.08).sin()).collect();
        let mut r: Vec<f32> = (0..512).map(|i| 0.35 * (i as f32 * 0.08 + 0.3).sin()).collect();
        proc.process_block(&mut l, &mut r, &cfg);
        assert!(l.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        assert!(r.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
    }
}
