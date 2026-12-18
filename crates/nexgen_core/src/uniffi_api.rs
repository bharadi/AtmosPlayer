use crossbeam_channel::unbounded;
use std::path::Path;
use std::sync::{atomic::AtomicBool, Arc};

use crate::audio::analyzer::analyze_audio;
use crate::audio::io::{decode_audio_file, export_audio_file, StereoAudioBuffer};
use crate::config::{EnhancementPreset, OutputFormat, RestorationConfig, SpatialMode};
use crate::ml::dsp_rack::{apply_mastering_dsp_rack, MasteringDspConfig, MasteringDspPreset};
use crate::ml::onnx_engine::ModelInventory;
use crate::ml::pipeline::{PipelineProgress, RestorationPipeline};

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum NexGenFfiError {
    #[error("Audio decode failed: {msg}")]
    DecodeError { msg: String },
    #[error("Restoration pipeline failed: {msg}")]
    PipelineError { msg: String },
    #[error("Audio export failed: {msg}")]
    ExportError { msg: String },
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct AndroidAudioAnalysis {
    pub duration_secs: f32,
    pub sample_rate: u32,
    pub noise_floor_db: f32,
    pub effective_bandwidth_hz: f32,
    pub stereo_correlation: f32,
    pub side_energy_pct: f32,
    pub quality_score: f32,
    pub lufs_integrated: f32,
    pub true_peak_db: f32,
    pub waveform_peaks: Vec<f32>,
    pub spectrum_bands: Vec<f32>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct AndroidMasteringConfig {
    /// "clean", "studio", "surround", or "vocal"
    pub preset_name: String,
    pub enable_denoise: bool,
    pub enable_bandwidth_recon: bool,
    pub enable_spatial: bool,
    pub stereo_width: f32,
    pub enable_loudness_mastering: bool,
    /// 5-band EQ in dB: [60Hz, 250Hz, 1kHz, 4kHz, 12kHz]
    pub eq_gains_db: Vec<f32>,
    pub dsp_enabled: bool,
    /// "bypass", "studio", "vinyl", "vocal", "concert", "bass"
    pub dsp_preset: String,
    pub tube_warmth: f32,
    pub sub_bass_harmonics: f32,
    pub multiband_punch: f32,
    pub room_ambience: f32,
    pub air_brilliance: f32,
    /// "mp3_v0", "mp3_320", "flac", "wav24", "wav16"
    pub output_format: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct AndroidConversionResult {
    pub output_path: String,
    pub elapsed_secs: f32,
    pub original_score: f32,
    pub restored_score: f32,
    pub original_bandwidth_hz: f32,
    pub restored_bandwidth_hz: f32,
    pub lufs_integrated: f32,
    pub used_stages: Vec<String>,
}

fn to_restoration_config(cfg: &AndroidMasteringConfig) -> RestorationConfig {
    let mut out = RestorationConfig::default();
    let preset = match cfg.preset_name.to_lowercase().as_str() {
        "clean" => EnhancementPreset::CleanNatural,
        "surround" => EnhancementPreset::Surround3D,
        "vocal" => EnhancementPreset::VocalFocus,
        _ => EnhancementPreset::StudioRemaster,
    };
    out.apply_preset(preset);
    out.enable_stem_denoise = cfg.enable_denoise;
    out.enable_bandwidth_recon = cfg.enable_bandwidth_recon;
    out.enable_spatial_upmix = cfg.enable_spatial;
    out.stereo_width = cfg.stereo_width.clamp(0.0, 1.0);
    out.spatial_mode = if cfg.enable_spatial {
        SpatialMode::BinauralSurround
    } else {
        SpatialMode::WideStereo
    };
    out.enable_loudness_mastering = cfg.enable_loudness_mastering;
    for (i, g) in cfg.eq_gains_db.iter().take(5).enumerate() {
        out.eq_gains_db[i] = g.clamp(-6.0, 6.0);
    }

    let dsp_preset = match cfg.dsp_preset.to_lowercase().as_str() {
        "bypass" => MasteringDspPreset::Bypass,
        "vinyl" => MasteringDspPreset::WarmVinyl,
        "vocal" => MasteringDspPreset::VocalClarity,
        "concert" => MasteringDspPreset::ConcertHall,
        "bass" => MasteringDspPreset::DeepBass,
        _ => MasteringDspPreset::StudioMaster,
    };
    out.mastering_dsp = MasteringDspConfig {
        enabled: cfg.dsp_enabled,
        preset: dsp_preset,
        tube_warmth: cfg.tube_warmth.clamp(0.0, 1.0),
        sub_bass_harmonics: cfg.sub_bass_harmonics.clamp(0.0, 1.0),
        multiband_punch: cfg.multiband_punch.clamp(0.0, 1.0),
        room_ambience: cfg.room_ambience.clamp(0.0, 1.0),
        air_brilliance: cfg.air_brilliance.clamp(0.0, 1.0),
    };

    out.output_format = match cfg.output_format.to_lowercase().as_str() {
        "mp3_320" => OutputFormat::Mp3Cbr320,
        "flac" => OutputFormat::Flac24Bit,
        "wav24" => OutputFormat::Wav24Bit,
        "wav16" => OutputFormat::Wav16Bit,
        _ => OutputFormat::Mp3VbrV0,
    };
    out
}

/// Decodes an audio file (MP3/WAV/FLAC/AAC/M4A/OGG) and returns spectral, LUFS, and waveform metrics.
#[uniffi::export]
pub fn analyze_audio_file(input_path: String) -> Result<AndroidAudioAnalysis, NexGenFfiError> {
    let buf = decode_audio_file(Path::new(&input_path)).map_err(|e| NexGenFfiError::DecodeError {
        msg: e.to_string(),
    })?;
    let a = analyze_audio(&buf);
    Ok(AndroidAudioAnalysis {
        duration_secs: a.duration_secs,
        sample_rate: a.sample_rate,
        noise_floor_db: a.noise_floor_db,
        effective_bandwidth_hz: a.effective_bandwidth_hz,
        stereo_correlation: a.stereo_correlation,
        side_energy_pct: a.side_energy_pct,
        quality_score: a.quality_score,
        lufs_integrated: a.lufs_integrated,
        true_peak_db: a.true_peak_db,
        waveform_peaks: a.waveform_peaks,
        spectrum_bands: a.spectrum_bands,
    })
}

/// Runs the full restoration + mastering + format conversion pipeline on `input_path` -> `output_path`.
#[uniffi::export]
pub fn convert_and_restore_file(
    input_path: String,
    output_path: String,
    models_dir: String,
    cfg: AndroidMasteringConfig,
) -> Result<AndroidConversionResult, NexGenFfiError> {
    let in_path = Path::new(&input_path);
    let out_path = Path::new(&output_path);
    let buf = decode_audio_file(in_path).map_err(|e| NexGenFfiError::DecodeError {
        msg: e.to_string(),
    })?;
    let orig_analysis = analyze_audio(&buf);
    let rest_cfg = to_restoration_config(&cfg);
    let inventory = ModelInventory::scan(Path::new(&models_dir));

    let (tx, rx) = unbounded();
    let cancel = Arc::new(AtomicBool::new(false));
    RestorationPipeline::run(buf, rest_cfg.clone(), inventory, cancel, tx);

    let mut final_res = None;
    for msg in rx {
        match msg {
            PipelineProgress::Completed(r) => {
                final_res = Some(r);
                break;
            }
            PipelineProgress::Failed(err) => {
                return Err(NexGenFfiError::PipelineError { msg: err });
            }
            PipelineProgress::Cancelled => {
                return Err(NexGenFfiError::PipelineError {
                    msg: "Cancelled".to_string(),
                });
            }
            PipelineProgress::Update { .. } => {}
        }
    }

    let res = final_res.ok_or_else(|| NexGenFfiError::PipelineError {
        msg: "Pipeline exited without result".to_string(),
    })?;

    let source_for_tags = if rest_cfg.preserve_metadata {
        Some(in_path)
    } else {
        None
    };
    export_audio_file(
        &res.restored_audio,
        out_path,
        rest_cfg.output_format,
        source_for_tags,
        rest_cfg.preserve_metadata,
    )
    .map_err(|e| NexGenFfiError::ExportError {
        msg: e.to_string(),
    })?;

    Ok(AndroidConversionResult {
        output_path,
        elapsed_secs: res.elapsed_secs,
        original_score: orig_analysis.quality_score,
        restored_score: res.restored_analysis.quality_score,
        original_bandwidth_hz: orig_analysis.effective_bandwidth_hz,
        restored_bandwidth_hz: res.restored_analysis.effective_bandwidth_hz,
        lufs_integrated: res.restored_analysis.lufs_integrated,
        used_stages: res.used_onnx_models,
    })
}

/// Real-time Virtual Mastering DSP processor for Android Media3 / AudioTrack playback chunks.
#[uniffi::export]
pub fn process_realtime_dsp_pcm(
    interleaved_stereo: Vec<f32>,
    sample_rate: u32,
    cfg: AndroidMasteringConfig,
) -> Vec<f32> {
    let frames = interleaved_stereo.len() / 2;
    if frames == 0 || !cfg.dsp_enabled {
        return interleaved_stereo;
    }

    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for chunk in interleaved_stereo.chunks_exact(2) {
        left.push(chunk[0]);
        right.push(chunk[1]);
    }

    let mut buf = StereoAudioBuffer {
        left,
        right,
        sample_rate: sample_rate.max(8000),
        original_channels: 2,
        original_sample_rate: sample_rate.max(8000),
    };
    let rest_cfg = to_restoration_config(&cfg);
    apply_mastering_dsp_rack(&mut buf, &rest_cfg.mastering_dsp);

    let mut out = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        out.push(buf.left[i]);
        out.push(buf.right[i]);
    }
    out
}
