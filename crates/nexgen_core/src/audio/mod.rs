pub mod analyzer;
pub mod convolver;
pub mod dsd;
pub mod dse_stream;
pub mod io;

pub use analyzer::{analyze_audio, AudioAnalysis, DetectedIssue, IssueSeverity};
pub use convolver::ImpulseConvolver;
pub use dsd::{
    detect_dop_stream, is_dsd_extension, pack_dop_frames, parse_dsd_header, DeltaSigmaModulator,
    DsdContainer, DsdOutputMode, DsdPcmDecoder, DsdRate, DsdStreamInfo, ModulatorOrder,
};
pub use dse_stream::{
    generate_reference_calibration_wav, DigitalFilterShape, DseChainConfig, EqBandConfig,
    EqFilterType, EqMorphCurve, ReplayGainMode, StreamingDseProcessor, TubeTopology,
    DEFAULT_EQ_FREQS,
};
pub use io::{decode_audio_file, export_audio_file, export_wav_file, resample_stereo, StereoAudioBuffer};
