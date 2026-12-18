pub mod player;
pub mod smtc;
pub mod wasapi_engine;

pub use nexgen_core::audio::{
    analyzer, decode_audio_file, export_audio_file, export_wav_file, io, resample_stereo,
    AudioAnalysis, DetectedIssue, IssueSeverity, StereoAudioBuffer,
};
pub use player::{AbPlayer, ActiveTrack};
pub use smtc::{SmtcCommand, WindowsSmtc};
pub use wasapi_engine::{
    enumerate_audio_devices, AudioDeviceInfo, BufferTier, LiveAudioTelemetry, OutputBackendMode,
    StreamingAudioEngine, TransitionMode,
};
